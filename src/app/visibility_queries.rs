//! Visibility queries.
use super::{
    bwm_lod_visibility_counts, game_pose_from_view_transform,
    game_settings, view_distance_scale, reference_fov_from_projection, tome, view_to_game,
    Instant, MaterialHandle, MeshTag, ViewSettings,
    PlacedModelQueries, Projection, RenderSuppressionGroup, SceneRenderQueue, StreamingDiagnostics,
    TomeWorld, VisibilityElapsedTiming, DEFAULT_FAR, DEFAULT_NEAR,
};
use bevy::prelude::*;

fn use_legacy_texture_demand_scratch() -> bool {
    static LEGACY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *LEGACY.get_or_init(|| std::env::var("DH2_LEGACY_TEXTURE_DEMAND_SCRATCH").as_deref() == Ok("1"))
}

// FUN_14037d8d0 dispatches the query jobs and waits before consuming their
// outputs. Reuse Bevy's persistent worker pool, not per-frame OS threads.
pub(super) fn run_tome_render_jobs(
    world: &TomeWorld,
    input: &tome::OrdinaryDirectQueryInput<'_>,
) -> Vec<tome::RenderQueryJob> {
    run_tome_jobs(
        &world.tree,
        &world.bytes,
        &world.query_data,
        world.query_pool.as_deref(),
        world.query_job_count,
        input,
    )
}

fn run_tome_jobs(
    tree: &tome::SpatialTree,
    bytes: &[u8],
    query_data: &tome::DirectTomeQueryData,
    query_pool: Option<&bevy::tasks::TaskPool>,
    query_job_count: u32,
    input: &tome::OrdinaryDirectQueryInput<'_>,
) -> Vec<tome::RenderQueryJob> {
    let dispatch = |count| {
        let run = |job| {
            tome::ordinary_direct_tome_render_job(tree, bytes, query_data, input, job, count)
        };
        if count == 1 {
            return vec![run(0)];
        }
        let pool: &bevy::tasks::TaskPool = match query_pool {
            Some(pool) => pool,
            None => bevy::tasks::ComputeTaskPool::get(),
        };
        pool.scope_with_executor(crate::platform::worker_topology::scope_ticks_pool(), None, |scope| {
            for job in 0..count {
                let run = &run;
                scope.spawn(async move { run(job) });
            }
        })
    };
    let actual = dispatch(query_job_count);
    if query_job_count != tome::DEFAULT_QUERY_JOB_COUNT
        && std::env::var("DH2_VERIFY_TOME_QUERY_JOBS").as_deref() == Ok("1")
    {
        let expected = dispatch(tome::DEFAULT_QUERY_JOB_COUNT);
        verify_tome_job_outputs(&actual, &expected);
    }
    actual
}

// Worker lists intentionally retain duplicates and their dispatch order.
// Compare downstream object metrics/cell membership and the merged descriptor,
// rather than requiring different native tile partitions to emit equal lists.
fn verify_tome_job_outputs(actual: &[tome::RenderQueryJob], expected: &[tome::RenderQueryJob]) {
    assert!(
        actual.iter().chain(expected).all(|job| job.result.is_ok()),
        "query-job comparison requires successful workers"
    );
    let actual = tome::merge_render_query_outputs(actual).unwrap();
    let expected = tome::merge_render_query_outputs(expected).unwrap();
    assert_eq!(
        actual.is_some(),
        expected.is_some(),
        "query-job root membership changed"
    );
    let (Some(actual), Some(expected)) = (actual, expected) else {
        return;
    };
    let metrics = |output: &tome::RenderQueryObjectOutput| {
        let mut objects = std::collections::BTreeMap::<u32, Option<f32>>::new();
        for (&index, &area) in output.indices().iter().zip(output.area_metrics()) {
            let entry = objects.entry(index).or_insert(area);
            if let Some(area) = area {
                if entry.is_none_or(|previous| area > previous) {
                    *entry = Some(area);
                }
            }
        }
        objects
    };
    let actual_objects = metrics(&actual);
    let expected_objects = metrics(&expected);
    assert!(actual_objects == expected_objects,
        "query-job object/area mismatch: actual={} expected={} first_actual_difference={:?} first_expected_difference={:?}",
        actual_objects.len(), expected_objects.len(),
        actual_objects.iter().find(|(id, area)| expected_objects.get(*id) != Some(*area)),
        expected_objects.iter().find(|(id, area)| actual_objects.get(*id) != Some(*area)));
    let cells = |output: &tome::RenderQueryObjectOutput| {
        output
            .cell_indices()
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert!(
        cells(&actual) == cells(&expected),
        "query-job visible cell membership changed"
    );
    assert!(
        actual.state == expected.state,
        "query-job merged depth/descriptor changed"
    );
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TomeRenderQueryKey {
    pub(super) camera_point: [u32; 3],
    pub(super) render_rows: [[u32; 4]; 4],
    pub(super) cropped_rows: [[u32; 4]; 4],
    pub(super) initial_tile_rect: [u8; 4],
    pub(super) camera_imprecision: [u32; 3],
    pub(super) object_imprecision: u32,
    pub(super) minimum_area_metric: u32,
    pub(super) global_distance_threshold: u32,
    pub(super) object_distance_scale: u32,
    pub(super) winding_flip: bool,
    pub(super) gate_states: Option<Vec<u32>>,
    pub(super) output_capacity: usize,
    pub(super) job_count: u32,
}

impl TomeRenderQueryKey {
    pub(super) fn new(input: &tome::OrdinaryDirectQueryInput<'_>, job_count: u32) -> Self {
        // Exhaustive destructuring makes added query inputs a compile error.
        let tome::OrdinaryDirectQueryInput {
            camera_point,
            render_rows,
            cropped_rows,
            initial_tile_rect,
            camera_imprecision,
            object_imprecision,
            minimum_area_metric,
            global_distance_threshold,
            object_distance_scale,
            winding_flip,
            gate_states,
            output_capacity,
        } = *input;
        Self {
            camera_point: camera_point.map(f32::to_bits),
            render_rows: render_rows.map(|row| row.map(f32::to_bits)),
            cropped_rows: cropped_rows.map(|row| row.map(f32::to_bits)),
            initial_tile_rect,
            camera_imprecision: camera_imprecision.map(f32::to_bits),
            object_imprecision: object_imprecision.to_bits(),
            minimum_area_metric: minimum_area_metric.to_bits(),
            global_distance_threshold: global_distance_threshold.to_bits(),
            object_distance_scale: object_distance_scale.to_bits(),
            winding_flip,
            gate_states: gate_states.map(<[u32]>::to_vec),
            output_capacity,
            job_count,
        }
    }
}

/// The ordinary query's camera-derived inputs; gate states come from the
/// TomeWorld at the time the query runs.
#[derive(Clone, Copy)]
pub(super) struct TomeQueryParts {
    rows: [[f32; 4]; 4],
    camera_point: [f32; 3],
    distance_imprecision: f32,
    accurate_threshold: f32,
    object_distance_scale: f32,
    minimum_area_metric: f32,
}

fn tome_query_rows(
    transform: &Transform,
    projection: &Projection,
    viewport: UVec2,
) -> Result<[[f32; 4]; 4], String> {
    reference_fov_from_projection(projection).and_then(|reference_fov| {
        tome::world_visibility_query_matrix(
            reference_fov,
            viewport.x,
            viewport.y,
            1.0,
            game_pose_from_view_transform(transform),
            DEFAULT_NEAR,
            DEFAULT_FAR,
        )
    })
}

impl TomeQueryParts {
    fn new(
        rows: [[f32; 4]; 4],
        transform: &Transform,
        projection: &Projection,
        viewport: UVec2,
        view_settings: Option<&ViewSettings>,
    ) -> Result<Self, String> {
        let query_settings = match view_settings {
            Some(settings) => settings.0.clone()?,
            None => game_settings::view_settings("")?,
        };
        Ok(Self {
            rows,
            camera_point: view_to_game(transform.translation),
            distance_imprecision: query_settings.umbra_distance_imprecision,
            accurate_threshold: query_settings.umbra_accurate_threshold,
            object_distance_scale: view_distance_scale(projection, viewport, view_settings)?,
            minimum_area_metric: 25.0 / (viewport.x as f32 * viewport.y as f32),
        })
    }

    fn input<'a>(&self, gate_states: &'a [u32]) -> tome::OrdinaryDirectQueryInput<'a> {
        tome::OrdinaryDirectQueryInput {
            camera_point: self.camera_point,
            render_rows: self.rows,
            cropped_rows: self.rows,
            initial_tile_rect: [0, 0, 8, 16],
            camera_imprecision: [self.distance_imprecision; 3],
            global_distance_threshold: self.accurate_threshold,
            object_distance_scale: self.object_distance_scale,
            object_imprecision: self.distance_imprecision,
            minimum_area_metric: self.minimum_area_metric,
            winding_flip: tome::query_matrix_winding_flip(self.rows),
            gate_states: Some(gate_states),
            output_capacity: tome::WORLD_QUERY_OUTPUT_CAPACITY,
        }
    }
}

/// bevy_backend scheduling: the camera is final once Update ends, but the
/// visibility system runs after transform propagation and frustum updates.
/// The query starts at the beginning of PostUpdate from the inputs then
/// current; stream_visible_models uses its jobs only when the key it builds
/// from its own inputs is identical, and otherwise runs the query itself.
///
/// Each query job is its own compute-pool task, and stream_visible_models
/// waits on them from the main thread, which never runs other pool tasks
/// meanwhile. No pool thread waits on the jobs: one running unrelated
/// compute tasks while waiting could enter one that waits on later frame
/// stages during loading, which wait on this query (it deadlocked). A
/// waiting task on the async pool queued behind pipeline compiles there
/// and froze every frame for 0.5-1.5 s while new materials came into view.
#[derive(Resource, Default)]
pub(super) struct EarlyTomeQuery {
    pending: Option<(TomeRenderQueryKey, Vec<bevy::tasks::Task<tome::RenderQueryJob>>)>,
    /// Key of the query cached by stream_visible_models: no early start.
    cached_key: Option<TomeRenderQueryKey>,
}

pub(super) fn begin_tome_query(
    cameras: Query<(&Camera, &Transform, &Projection), With<Camera3d>>,
    tome_world: Option<Res<TomeWorld>>,
    view_settings: Option<Res<ViewSettings>>,
    mut early: ResMut<EarlyTomeQuery>,
    mut enabled: Local<Option<bool>>,
) {
    early.pending = None;
    // DH2_EARLY_TOME_QUERY=0 measures the query started by stream_visible_models.
    if !*enabled.get_or_insert_with(|| std::env::var("DH2_EARLY_TOME_QUERY").as_deref() != Ok("0")) {
        return;
    }
    let (Some(world), Ok((camera, transform, projection))) = (tome_world, cameras.single()) else {
        return;
    };
    let Some(viewport) = camera.physical_viewport_size() else {
        return;
    };
    let Ok(parts) = tome_query_rows(transform, projection, viewport).and_then(|rows| {
        TomeQueryParts::new(rows, transform, projection, viewport, view_settings.as_deref())
    }) else {
        return;
    };
    let key = TomeRenderQueryKey::new(&parts.input(&world.gate_states), world.query_job_count);
    if !world.is_changed() && early.cached_key.as_ref() == Some(&key) {
        return;
    }
    // Job-count verification compares against a second dispatch; it runs in
    // stream_visible_models' own query.
    if std::env::var("DH2_VERIFY_TOME_QUERY_JOBS").as_deref() == Ok("1") {
        return;
    }
    let gate_states: std::sync::Arc<[u32]> = world.gate_states.as_slice().into();
    let count = world.query_job_count;
    let pool = world.query_pool.as_deref().unwrap_or_else(|| bevy::tasks::ComputeTaskPool::get());
    let tasks = (0..count.max(1)).map(|job| {
        let (tree, bytes, query_data, gate_states) =
            (world.tree.clone(), world.bytes.clone(), world.query_data.clone(), gate_states.clone());
        pool.spawn(async move {
            tome::ordinary_direct_tome_render_job(&tree, &bytes, &query_data, &parts.input(&gate_states), job, count)
        })
    }).collect();
    early.pending = Some((key, tasks));
}

#[derive(Debug, Default)]
pub(super) struct TomeRenderQueryCache {
    pub(super) key: Option<TomeRenderQueryKey>,
    pub(super) output: Option<tome::RenderQueryObjectOutput>,
    pub(super) diagnostics: Vec<tome::RenderQueryJobDiagnostics>,
}

impl TomeRenderQueryCache {
    pub(super) fn matches(&self, key: &TomeRenderQueryKey, world_changed: bool) -> bool {
        !world_changed && self.key.as_ref() == Some(key)
    }

    pub(super) fn store(
        &mut self,
        key: TomeRenderQueryKey,
        result: &Result<Option<tome::RenderQueryObjectOutput>, String>,
        diagnostics: &[tome::RenderQueryJobDiagnostics],
    ) {
        let Ok(output) = result else {
            *self = Self::default();
            return;
        };
        if diagnostics.iter().any(|job| job.error.is_some()) {
            *self = Self::default();
            return;
        }
        self.output = output.clone();
        self.diagnostics = diagnostics.to_vec();
        self.key = Some(key);
    }
}

/// Mirror only visibility membership, keeping the per-frame update scan off
/// large mesh/material records. Pickup removal may leave an extra true bit;
/// the next touched instance corrects it. Only this system makes bits true.
#[derive(Debug, Default)]
pub(super) struct VisibilityUpdateScratch {
    instance_buffer: usize,
    visible: Vec<bool>,
    query_visible: Vec<bool>,
}

/// Run the installed map's visibility query without rendering a camera.
pub(super) fn observe_query_scratch(world: &mut World) -> Result<(), String> {
    use bevy::camera::RenderTargetInfo;
    use crate::rendering::bevy_backend::fog::FogCamera;

    let camera = world.query_filtered::<Entity, (With<Camera3d>, With<FogCamera>)>()
        .single(world).map_err(|error| error.to_string())?;
    let other_cameras: Vec<_> = world.query_filtered::<Entity, (With<Camera3d>, Without<FogCamera>)>()
        .iter(world).collect();
    let other_cameras: Vec<_> = other_cameras.into_iter().filter_map(|entity| {
        world.entity_mut(entity).take::<Camera3d>().map(|component| (entity, component))
    }).collect();
    let initial_pose = *world.get::<Transform>(camera).ok_or("visibility camera has no pose")?;
    let target = RenderTargetInfo { physical_size: UVec2::new(1366, 768), ..Default::default() };
    let previous_target = world.get_mut::<Camera>(camera).ok_or("visibility camera is absent")?
        .computed.target_info.replace(target);
    let mut schedule = Schedule::default();
    schedule.add_systems(stream_visible_models);
    let mut reference = Vec::new();
    let mut allocation = None;
    let mut count = 0;
    let mut visible_total = 0;
    for reuse in [false, true] {
        for (step, heading) in [-0.8f32, -0.4, 0.0, 0.4, 0.8].into_iter().enumerate() {
            if !reuse {
                world.resource_mut::<SceneRenderQueue>().tome_render_instances.updates.query_visible = Vec::new();
            }
            let mut pose = world.get_mut::<Transform>(camera).ok_or("visibility camera lost its pose")?;
            *pose = initial_pose;
            pose.rotation = Quat::from_rotation_y(heading) * pose.rotation;
            schedule.run(world);
            let scene = world.resource::<SceneRenderQueue>();
            let scratch = &scene.tome_render_instances.updates.query_visible;
            if scratch.len() != scene.instances.len() || scratch.is_empty() {
                return Err("visibility sweep did not map the installed scene".into());
            }
            let selected: Vec<_> = scene.instances.iter().enumerate()
                .filter_map(|(index, instance)| instance.visible.then_some(index)).collect();
            if reuse {
                if selected != reference[step] {
                    return Err(format!("visibility changed at sweep step {step}"));
                }
                let current = (scratch.as_ptr(), scratch.capacity());
                if *allocation.get_or_insert(current) != current {
                    return Err("visibility scratch moved within one scene".into());
                }
                visible_total += selected.len();
                count += 1;
            } else {
                reference.push(selected);
            }
        }
    }
    world.get_mut::<Camera>(camera).unwrap().computed.target_info = None;
    schedule.run(world);
    let scene = world.resource::<SceneRenderQueue>();
    let scratch = &scene.tome_render_instances.updates.query_visible;
    if allocation != Some((scratch.as_ptr(), scratch.capacity())) || scene.active != 0 || visible_total == 0 {
        return Err("visibility withdrawal changed scratch ownership or left visible instances".into());
    }
    eprintln!("VISIBILITY_SCRATCH frames={count} capacity={} selected_total={visible_total} withdrawn={}",
        scratch.capacity(), scene.active);
    world.get_mut::<Camera>(camera).unwrap().computed.target_info = previous_target;
    *world.get_mut::<Transform>(camera).unwrap() = initial_pose;
    for (entity, component) in other_cameras {
        world.entity_mut(entity).insert(component);
    }
    Ok(())
}

// The ordinary direct-Tome query selects mapped static BWM instances and
// forwards their projected image demand. The installed worker clears only
// its own output on error, then returns; merge the successful siblings, log
// every failed job, and never retain a failed job's old or partial results.
pub(super) fn stream_visible_models(
    mut commands: Commands,
    cameras: Query<(Option<&Camera>, Option<&Transform>, Option<&Projection>), With<Camera3d>>,
    mut scene: ResMut<SceneRenderQueue>,
    tome_world: Option<Res<TomeWorld>>,
    placed_model_queries: Option<Res<PlacedModelQueries>>,
    retired: Option<Res<super::interaction_focus::RetiredPlacements>>,
    mut timing: Option<ResMut<VisibilityElapsedTiming>>,
    mut diagnostics: Option<ResMut<StreamingDiagnostics>>,
    mut last_tome_error: Local<Option<String>>,
    view_settings: Option<Res<ViewSettings>>,
    mut visible_instances: Option<ResMut<super::scene_queue::VisibleSceneInstances>>,
    profile: Option<Res<super::frame_profile::CpuFrameProfile>>,
    texture_consumers: (
        Option<Res<super::player_arms::PlayerArms>>,
        Option<Res<crate::rendering::bevy_backend::particle_images::SceneParticleImages>>,
    ),
    mut early: Option<ResMut<EarlyTomeQuery>>,
) {
    let (arms, particle_images) = texture_consumers;
    if scene.is_added() {
        scene.tome_render_instances.query_cache = Default::default();
        scene.tome_render_instances.updates = Default::default();
    }
    let scene = &mut *scene;
    let started = Instant::now();
    // Host render-to-main feedback. The persistent scene owner still performs
    // the original conditional consumption, scheduling and pressure policy.
    if let Some(particles) = particle_images.as_deref() {
        for (slot, image) in particles.slots.iter() {
            if let Some(area) = image.demand.take_submission() {
                if let Some(demand) = scene.diffuse_image_demands.get(*slot) {
                    demand.submit_dynamic(area);
                }
            }
        }
    }

    let mut early_jobs = early.as_deref_mut().and_then(|early| early.pending.take());
    if let Some(profile) = profile.as_deref() {
        profile.record_duration(crate::frame_profile::MAIN_TOME_JOBS, std::time::Duration::ZERO);
    }
    if tome_world.as_ref().is_none_or(|world| world.is_changed()) {
        scene.tome_render_instances.query_cache = TomeRenderQueryCache::default();
    }
    // Every frame replaces these outputs, including frames without a usable
    // camera. Do not expose a previous view's cells or IDs to light selection.
    scene.visible_authored_ids.clear();
    scene.visible_cell_indices.clear();
    scene.visible_cell_mask.clear();
    scene.light_query_state = None;
    scene.shadow_ordinary_query = None;
    // An unavailable view must still replace model visibility below.
    let view = cameras.single().ok();
    let (camera, transform, projection) = view.unwrap_or_default();
    let mut query_ns = 0;
    let mut query_cached = false;
    let mut mapping_ns = 0;
    let mut status = if view.is_none() {
        "camera_unavailable".to_owned()
    } else if tome_world.is_some() {
        "camera_not_ready".to_owned()
    } else {
        "no_tome".to_owned()
    };
    let mut query_diagnostics = Vec::new();
    let mut job_errors = Vec::new();
    let mut query_rows = None;
    let mut query_viewport = None;
    let mut merged_query_tile = None;
    let mut requested = 0;
    let mut mapped_count = 0;
    let mut spatial_accepted = 0;
    let mut suppressed = 0;
    let mut accepted_sample = Vec::new();
    let mut shown = 0;
    let mut spawned = 0;
    let mut hidden = 0;
    let mut query_visible = std::mem::take(&mut scene.tome_render_instances.updates.query_visible);
    let mut query_mapped = false;
    if let (Some(tome_world), Some(camera), Some(transform), Some(projection)) =
        (tome_world.as_ref(), camera, transform, projection)
    {
        if let Some(viewport) = camera.physical_viewport_size() {
            query_viewport = Some([viewport.x, viewport.y]);
            scene.texture_viewport_pixels = viewport.x.saturating_mul(viewport.y);
            let query_started = Instant::now();
            let query_cache = &mut scene.tome_render_instances.query_cache;
            let query = tome_query_rows(transform, projection, viewport)
                .and_then(|rows| {
                    query_rows = Some(rows);
                    let parts = TomeQueryParts::new(
                        rows,
                        transform,
                        projection,
                        viewport,
                        view_settings.as_deref(),
                    )?;
                    let input = parts.input(&tome_world.gate_states);
                    let key = TomeRenderQueryKey::new(&input, tome_world.query_job_count);
                    if query_cache.matches(&key, tome_world.is_changed()) {
                        query_cached = true;
                        query_diagnostics = query_cache.diagnostics.clone();
                        for job in &mut query_diagnostics {
                            job.elapsed_ns = 0;
                        }
                        return Ok(query_cache.output.clone());
                    }
                    query_cache.key = None;
                    let jobs = {
                        let _span = profile.as_deref().map(|profile| profile.measure(crate::frame_profile::MAIN_TOME_JOBS));
                        match early_jobs.take() {
                            Some((early_key, tasks)) if early_key == key => {
                                tasks.into_iter().map(bevy::tasks::block_on).collect()
                            }
                            _ => run_tome_render_jobs(tome_world, &input),
                        }
                    };
                    let result = tome::merge_render_query_outputs(&jobs);
                    job_errors = jobs
                        .iter()
                        .filter_map(|job| {
                            job.result.as_ref().err().map(|error| {
                                format!("{error} (jobId {})", job.diagnostics.job_index)
                            })
                        })
                        .collect::<Vec<_>>();
                    query_diagnostics = jobs
                        .into_iter()
                        .map(|job| job.diagnostics)
                        .collect::<Vec<_>>();
                    // Only the immutable Tome query is reused. Mapping, moving
                    // models/pickups, light gathering and texture demand still run.
                    // Failed/partial jobs are always retried, never cached.
                    query_cache.store(key, &result, &query_diagnostics);
                    if let Some(early) = early.as_deref_mut() {
                        early.cached_key.clone_from(&query_cache.key);
                    }
                    result
                });
            query_ns = query_started.elapsed().as_nanos();
            let mapping_started = Instant::now();
            let mut arm_query_state = None;
            match query {
                Ok(Some(output)) => {
                    arm_query_state = output.state.clone();
                    // Native shadow preparation consumes the merged ordinary
                    // descriptor, not color-visible BWM IDs or a prior frame.
                    // Forward mapping errors do not invalidate this query.
                    {
                        let _span = profile.as_deref().map(|p| p.measure(44));
                        scene.publish_shadow_ordinary_query(&output);
                    }
                    merged_query_tile = output.state.as_ref().map(|state| state.viewport);
                    requested = output.indices().len();
                    accepted_sample.extend(output.indices().iter().take(16).copied());
                    query_visible.clear();
                    query_visible.resize(scene.instances.len(), false);
                    let visible = query_visible.as_mut_slice();
                    let mapping = &mut scene.tome_render_instances;
                    let marked = {
                        let _span = profile.as_deref().map(|p| p.measure(45));
                        mapping.mark_visible_instances(output.indices(), visible)
                    };
                    // Placed-model area queries (pure) run on a worker beside the
                    // texture-demand fold; their acceptances are applied after the
                    // fold and light outputs, in the original order.
                    let mut placed_result: Option<Result<Vec<(std::ops::Range<usize>, f32)>, String>> = None;
                    let instance_count = visible.len();
                    let placed_camera = view_to_game(transform.translation);
                    let placed_viewport = [viewport.x, viewport.y];
                    let placed_groups = placed_model_queries.as_deref().map(|groups| groups.0.as_slice());
                    let mapped = marked
                        .and_then(|()| {
                            let _span = profile.as_deref().map(|p| p.measure(46));
                            spatial_accepted = mapping
                                .apply_spatial_queries(output.state.as_ref(), visible)?;
                            Ok(())
                        })
                        .and_then(|()| {
                            let _span = profile.as_deref().map(|p| p.measure(47));
                            let placed_state = output.state.as_ref();
                            let mut fold_result = None;
                            let placed = bevy::tasks::ComputeTaskPool::get().scope_with_executor(false, None, |scope| {
                                if let (Some(groups), Some(state)) = (placed_groups, placed_state) {
                                    scope.spawn(async move {
                                        let mut accepted = Vec::new();
                                        super::view_geometry::query_placed_models(
                                            instance_count, groups, state, placed_camera, placed_viewport,
                                            |indices, area| { accepted.push((indices, area)); Ok(()) },
                                        ).map(|_| accepted)
                                    });
                                }
                                fold_result = Some((|| -> Result<(), String> {
                            if let Some(prepared) = mapping.image_demands.as_ref() {
                                if std::env::var("DH2_VERIFY_VISIBILITY_UPDATES").as_deref()
                                    == Ok("1")
                                {
                                    prepared.verify(
                                        mapping,
                                        output.indices(),
                                        output.area_metrics(),
                                        &scene.instances,
                                        &scene.material_images,
                                        scene.diffuse_image_demands.len(),
                                    );
                                }
                                let result = if use_legacy_texture_demand_scratch() {
                                    prepared.submit(
                                        output.indices(),
                                        output.area_metrics(),
                                        &scene.diffuse_image_demands,
                                    )
                                } else {
                                    prepared.submit_with_scratch(
                                        output.indices(),
                                        output.area_metrics(),
                                        &scene.diffuse_image_demands,
                                        &mut mapping.texture_demand_scratch,
                                    )
                                };
                                return result.map(|_| ());
                            }
                            if use_legacy_texture_demand_scratch() {
                                mapping
                                    .submit_material_texture_demands(
                                        output.indices(),
                                        output.area_metrics(),
                                        &scene.instances,
                                        &scene.diffuse_image_demands,
                                        &scene.material_images,
                                    )
                                    .map(|_| ())
                            } else {
                                mapping
                                    .submit_material_texture_demands_reusing_scratch(
                                        output.indices(),
                                        output.area_metrics(),
                                        &scene.instances,
                                        &scene.diffuse_image_demands,
                                        &scene.material_images,
                                    )
                                    .map(|_| ())
                            }
                                })());
                            });
                            placed_result = placed.into_iter().next();
                            fold_result.expect("texture demand fold ran")
                        })
                        .and_then(|()| {
                            let _span = profile.as_deref().map(|p| p.measure(48));
                            scene.publish_light_query_outputs(&tome_world, &output)
                        })
                        .and_then(|()| {
                            let _span = profile.as_deref().map(|p| p.measure(49));
                            if let Some(accepted) = placed_result.take() {
                                for (indices, area) in accepted? {
                                    (|| -> Result<(), String> {
                                        visible[indices.clone()].fill(true);
                                        for instance in &scene.instances[indices] {
                                            let slots = scene.material_images.get(&instance.material)
                                                .map(Vec::as_slice)
                                                .unwrap_or_else(|| instance.diffuse_image_slot.as_slice());
                                            for &slot in slots {
                                                scene.diffuse_image_demands.get(slot)
                                                    .ok_or("placed model material references an unknown image")?
                                                    .submit_dynamic(area);
                                            }
                                        }
                                        Ok(())
                                    })()?;
                                }
                            }
                            Ok(())
                        });
                    match mapped {
                        Ok(()) => {
                            mapped_count = count_true(visible);
                            let bwm_lod_before_suppression = scene.trace_bwm_lod.then(|| {
                                bwm_lod_visibility_counts(
                                    &scene.world_lods_by_render_instance,
                                    visible,
                                )
                            });
                            RenderSuppressionGroup::apply_all(
                                &scene.visibility_suppression_groups,
                                visible,
                            );
                            suppressed =
                                mapped_count - count_true(visible);
                            let bwm_lod_report = bwm_lod_before_suppression.map(|before| {
                                let after = bwm_lod_visibility_counts(
                                    &scene.world_lods_by_render_instance,
                                    visible,
                                );
                                (before, after)
                            });
                            query_mapped = true;
                            if job_errors.is_empty() {
                                status = "ok".to_owned();
                                *last_tome_error = None;
                            } else {
                                let error = job_errors.join("; ");
                                status = if job_errors.len() == query_diagnostics.len() {
                                    // Native workers clear their lists on error;
                                    // the main query still publishes the fresh
                                    // (empty) merged result to light gathering.
                                    format!("all_jobs_failed: {}", job_errors.len())
                                } else {
                                    format!("ok_with_job_errors: {}", job_errors.len())
                                };
                                if last_tome_error.as_deref() != Some(&error) {
                                    eprintln!("Tome visibility jobs: {error}");
                                    *last_tome_error = Some(error);
                                }
                            }
                            if let Some(report) = bwm_lod_report {
                                if scene.last_bwm_lod_visibility_report.as_ref() != Some(&report) {
                                    eprintln!(
                                        "BWM LOD visibility changed: before_parent_suppression={:?} after_parent_suppression={:?} requested_tome={} query_cached={} camera={:?}",
                                        report.0,
                                        report.1,
                                        requested,
                                        query_cached,
                                        game_pose_from_view_transform(transform),
                                    );
                                    scene.last_bwm_lod_visibility_report = Some(report);
                                }
                            }
                        }
                        Err(error) => {
                            status = format!("mapping_error: {error}");
                            if last_tome_error.as_deref() != Some(&error) {
                                eprintln!("Tome visibility mapping: {error}");
                                *last_tome_error = Some(error);
                            }
                        }
                    }
                }
                Ok(None) => {
                    status = "outside_tome_root".to_owned();
                    *last_tome_error = None;
                }
                Err(error) => {
                    status = format!("query_error: {error}");
                    if last_tome_error.as_deref() != Some(&error) {
                        eprintln!("Tome visibility query: {error}");
                        *last_tome_error = Some(error);
                    }
                }
            }
            // Player models are addAlways: their material images are gathered
            // even without an ordinary Tome root, independently of BWM results.
            if let Some(arms) = arms.as_deref() {
                if let Err(error) = arms.submit_texture_demands(
                    arm_query_state.as_ref(),
                    &scene.material_images,
                    &scene.diffuse_image_demands,
                ) {
                    status = format!("mapping_error: {error}");
                    if last_tome_error.as_deref() != Some(&error) {
                        eprintln!("Player texture demand: {error}");
                        *last_tome_error = Some(error);
                    }
                }
            }
            // approximate_: the original gathers a particle system's surface
            // images as a dynamic model at its projected area (14031ad30); its
            // bounds live in the render-world FX update, so request them whole.
            for &slot in &scene.particle_surface_images {
                if let Some(demand) = scene.diffuse_image_demands.get(slot) {
                    demand.submit_dynamic(1.0);
                }
            }
            mapping_ns = mapping_started.elapsed().as_nanos();
        }
    }
    let update_started = Instant::now();
    let mut active = scene.active;
    if let Some(selection) = visible_instances.as_deref_mut() {
        selection.begin(scene);
    }
    let updates = &mut scene.tome_render_instances.updates;
    let instance_buffer = scene.instances.as_ptr() as usize;
    if updates.instance_buffer != instance_buffer || updates.visible.len() != scene.instances.len()
    {
        updates.instance_buffer = instance_buffer;
        updates.visible = scene
            .instances
            .iter()
            .map(|instance| instance.visible)
            .collect();
    }
    let verify_updates = std::env::var("DH2_VERIFY_VISIBILITY_UPDATES").as_deref() == Ok("1");
    if verify_updates {
        assert!(
            scene
                .instances
                .iter()
                .zip(&updates.visible)
                .all(|(instance, &recorded)| !instance.visible || recorded),
            "visibility membership missed a previously visible instance"
        );
    }
    // Most instances are neither visible now nor last frame: skip
    // 64-instance blocks where both lists are all false.
    let tome_visibility = query_mapped.then_some(query_visible.as_slice());
    let instance_count = scene.instances.len();
    for block in (0..instance_count).step_by(64) {
        let block_end = (block + 64).min(instance_count);
        if !any_true(&updates.visible[block..block_end])
            && tome_visibility
                .as_ref()
                .is_none_or(|result| !any_true(&result[block..block_end]))
        {
            continue;
        }
        for index in block..block_end {
            // FUN_14037e1d0 handles BWM indices; FUN_14031ad30 handles the
            // supported initial BML groups independently of serialized Tome IDs.
            let visible = tome_visibility.as_ref().is_some_and(|result| result[index])
                && retired.as_ref().is_none_or(|retired| {
                    if retired.0.is_empty() { return true; }
                    match scene.instances[index].source.map(|source| source.surface) {
                        Some(super::RenderModelSurface::Bmodel { placement, .. } | super::RenderModelSurface::Bmd6 { placement, .. }) => !retired.0.contains(&placement),
                        _ => true,
                    }
                });
            if !visible && !updates.visible[index] {
                continue;
            }
            // Visible last frame and now: the mirror equals
            // the instance and nothing below would change it, so keep its
            // large record out of the cache.
            if visible && updates.visible[index] {
                if let Some(selection) = visible_instances.as_deref_mut() {
                    selection.indices.push(index);
                }
                continue;
            }
            let instance = &mut scene.instances[index];
            if visible {
                if let Some(entity) = instance.entity {
                    if !instance.visible {
                        commands.entity(entity).insert(Visibility::Visible);
                        instance.visible = true;
                        active += 1;
                        shown += 1;
                    }
                } else {
                    let mut entity = match &instance.material {
                        MaterialHandle::Water(material) => commands.spawn((
                            Mesh3d(instance.mesh.clone()),
                            crate::rendering::bevy_backend::water_scene::WaterMesh {
                                material: material.clone(), order: index,
                                geometry: instance.source.map(|source| match source.surface {
                                    super::RenderModelSurface::World { object, matrix } => crate::rendering::bevy_backend::water_scene::WaterGeometry::World { object, matrix },
                                    super::RenderModelSurface::Bmd6 {skin_influences,..} if skin_influences>0 => crate::rendering::bevy_backend::water_scene::WaterGeometry::SkinnedModel,
                                    _ => crate::rendering::bevy_backend::water_scene::WaterGeometry::Model,
                                }),
                            },
                            instance.transform,
                            Visibility::Visible,
                        )),
                        MaterialHandle::BoatVolume(material) => commands.spawn((
                            Mesh3d(instance.mesh.clone()),
                            crate::rendering::bevy_backend::boat_scene::BoatMesh {
                                material:material.clone(),order:index,
                                geometry:match instance.source.map(|s|s.surface) {
                                    Some(super::RenderModelSurface::World{object,matrix})=>crate::rendering::bevy_backend::boat_scene::BoatGeometry::World{object,matrix},
                                    Some(super::RenderModelSurface::Bmodel{..})=>crate::rendering::bevy_backend::boat_scene::BoatGeometry::RigidModel,
                                    _=>crate::rendering::bevy_backend::boat_scene::BoatGeometry::Unsupported,
                                },
                            },
                            instance.transform,
                            Visibility::Visible,
                        )),
                        MaterialHandle::Interior(_) => commands.spawn((
                            Mesh3d(instance.mesh.clone()),
                            crate::rendering::bevy_backend::fog::InteriorVolume,
                            instance.transform,
                            Visibility::Visible,
                        )),
                        MaterialHandle::Sky(material) => commands.spawn((
                            Mesh3d(instance.mesh.clone()),
                            crate::rendering::bevy_backend::sky_mask::SkyMesh {material:material.clone(),order:index},
                            instance.transform,
                            Visibility::Visible,
                        )),
                        MaterialHandle::Probe(material) => commands.spawn((
                            Mesh3d(instance.mesh.clone()),
                            MeshMaterial3d(material.clone()),
                            instance.transform,
                            Visibility::Visible,
                        )),
                        MaterialHandle::Decal(material) => commands.spawn((
                            Mesh3d(instance.mesh.clone()),
                            MeshMaterial3d(material.clone()),
                            instance.transform,
                            Visibility::Visible,
                        )),
                    };
                    // Streaming runs after transform propagation. These are
                    // root entities: publish the authored world transform now,
                    // rather than culling at the default identity for one frame.
                    entity.insert((
                        MeshTag(instance.probe_index),
                        GlobalTransform::from(instance.transform),
                    ));
                    // Same immutable source and actual asset/entity IDs as
                    // this newly published draw. Only opt-in source tracing;
                    // settled visibility frames allocate/format nothing.
                    static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
                    if *TRACE.get_or_init(|| std::env::var_os("DH2_TRACE_WORLD_FX").is_some()) {
                        let material = match &instance.material {
                            MaterialHandle::Probe(value) => Some(("Probe", value.id().untyped())),
                            MaterialHandle::Decal(value) => Some(("Decal", value.id().untyped())),
                            _ => None,
                        };
                        if let Some((family, material)) = material {
                            eprintln!("FX_MATERIAL_SOURCE owner=placed family={family} instance={index} entity={:?} mesh={:?} material={material:?} source={:?} probe_index={}",
                                entity.id(), instance.mesh.id(), instance.source, instance.probe_index);
                        }
                    }
                    instance.entity = Some(entity.id());
                    instance.visible = true;
                    active += 1;
                    spawned += 1;
                }
            } else if instance.visible {
                if let Some(entity) = instance.entity {
                    commands.entity(entity).insert(Visibility::Hidden);
                    instance.visible = false;
                    active -= 1;
                    hidden += 1;
                }
            }
            updates.visible[index] = instance.visible;
            if instance.visible {
                if let Some(selection) = visible_instances.as_deref_mut() {
                    selection.indices.push(index);
                }
            }
        }
    }
    if verify_updates {
        assert!(
            scene
                .instances
                .iter()
                .zip(&updates.visible)
                .all(|(instance, &recorded)| instance.visible == recorded),
            "visibility update mirror differs from actual instance state"
        );
    }
    if verify_updates {
        if let Some(selection) = visible_instances.as_deref() {
            let actual: Vec<_> = scene
                .instances
                .iter()
                .enumerate()
                .filter_map(|(index, instance)| instance.visible.then_some(index))
                .collect();
            assert_eq!(
                selection.indices, actual,
                "forward visible indices differ from actual instance visibility"
            );
        }
    }
    updates.query_visible = query_visible;
    scene.active = active;
    if let Some(diagnostics) = diagnostics.as_deref_mut() {
        diagnostics.frame += 1;
        if diagnostics.frame % 120 == 0
            && !query_cached
            && std::env::var_os("DH2_PROFILE_TOME_QUERY").is_some()
        {
            let mut costs = [0u128; 5];
            for job in &query_diagnostics {
                for (total, cost) in costs.iter_mut().zip(job.progress.cost_ns) {
                    *total += cost;
                }
            }
            if let Some(maximum) = query_diagnostics.iter().max_by_key(|job| job.elapsed_ns) {
                eprintln!("Tome query CPU cost sum_ms={:?} max_job={} max_wall_ms={:.3} max_cost_ms={:?} cells={} object_passes={} objects={}",
                    costs.map(|cost| cost as f64 / 1e6), maximum.job_index,
                    maximum.elapsed_ns as f64 / 1e6, maximum.progress.cost_ns.map(|cost| cost as f64 / 1e6),
                    maximum.progress.cells_processed, maximum.progress.object_passes, maximum.progress.accepted_objects);
            }
        }
        diagnostics.status = status;
        let pose = transform.map(game_pose_from_view_transform);
        let authored_id_sample =
            &scene.visible_authored_ids[..scene.visible_authored_ids.len().min(16)];
        let visible_cell_entries = scene.visible_cell_indices.len();
        let visible_cell_unique: u32 = scene
            .visible_cell_mask
            .iter()
            .map(|word| word.count_ones())
            .sum();
        let visible_cell_mask_words = scene.visible_cell_mask.len();
        let visible_cell_sample =
            &scene.visible_cell_indices[..scene.visible_cell_indices.len().min(16)];
        let distance_rejected_job_candidates: usize = query_diagnostics
            .iter()
            .map(|job| job.progress.distance_rejected_objects)
            .sum();
        let depth_grid_bound = scene
            .light_query_state
            .as_ref()
            .is_some_and(|state| state.depth_grid.is_some());
        diagnostics.pending = format!(
            "frame={} status={:?} jobs={} distance_rejected_job_candidates={distance_rejected_job_candidates} authored_ids={} authored_id_consumer=static_light_id_gate visible_cell_entries={visible_cell_entries} visible_cell_unique={visible_cell_unique} cell_mask_words={visible_cell_mask_words} light_binding=authored_ids_and_cells light_consumer=see_light_stage query_cached={query_cached} viewport={query_viewport:?} merged_query_tile={merged_query_tile:?} depth_grid_bound={depth_grid_bound} requested={requested} mapped={mapped_count} spatial_tested={} spatial_accepted_bwm={spatial_accepted} suppressed={suppressed} active={active}/{} spawned={spawned} shown={shown} hidden={hidden} query_ms={:.3} mapping_ms={:.3} elapsed_ms={:.3}\npose={pose:?}\nrender_rows={query_rows:?} winding_flip={:?}\naccepted_sample={accepted_sample:?}\nauthored_id_sample={authored_id_sample:?}\nvisible_cell_sample={visible_cell_sample:?}\n{query_diagnostics:?}",
            diagnostics.frame,
            diagnostics.status,
            query_diagnostics.len(),
            scene.visible_authored_ids.len(),
            scene.tome_render_instances.spatial_query_instances.len(),
            scene.instances.len(),
            query_ns as f64 / 1_000_000.0,
            mapping_ns as f64 / 1_000_000.0,
            started.elapsed().as_secs_f64() * 1000.0,
            query_rows.map(tome::query_matrix_winding_flip),
        );
    }
    if let Some(timing) = timing.as_deref_mut() {
        let elapsed_ns = started.elapsed().as_nanos();
        timing.samples += 1;
        timing.total_ns += elapsed_ns;
        timing.max_ns = timing.max_ns.max(elapsed_ns);
        timing.query_ns += query_ns;
        timing.mapping_ns += mapping_ns;
        timing.update_ns += update_started.elapsed().as_nanos();
    }
}

/// The bytes of a bool slice: each is 0 or 1.
fn bool_bytes(values: &[bool]) -> &[u8] {
    // SAFETY: bool has the size and alignment of u8, and only 0/1 patterns.
    unsafe { std::slice::from_raw_parts(values.as_ptr().cast::<u8>(), values.len()) }
}

/// Number of true values, eight at a time.
fn count_true(values: &[bool]) -> usize {
    let bytes = bool_bytes(values);
    let mut words = bytes.chunks_exact(8);
    let mut count = 0;
    for word in &mut words {
        count += u64::from_ne_bytes(word.try_into().unwrap()).count_ones() as usize;
    }
    count + words.remainder().iter().map(|&byte| usize::from(byte)).sum::<usize>()
}

/// Whether any value is true, eight at a time.
fn any_true(values: &[bool]) -> bool {
    let bytes = bool_bytes(values);
    let mut words = bytes.chunks_exact(8);
    (&mut words).any(|word| u64::from_ne_bytes(word.try_into().unwrap()) != 0)
        || words.remainder().iter().any(|&byte| byte != 0)
}
