//! Native local-light CPU ownership. Projection/request publication is separate
//! from GPU validity: this module never labels an undrawn atlas ready.
use bevy::prelude::*;

use super::{
    authored_light_cosines, build_world_layer, camera_projection, coarse_depth, entities,
    frame_profile, game_clock, game_clock_runtime, game_pose_from_view_transform, game_settings,
    light_preset, local_caster_query, local_shadow_cache, render_light, render_model,
    render_shadow, shadow_pass, shadow_pipeline, shadow_updates, tiled_lighting, tome,
    view_to_game, worker_topology, HashMap, ProgramCacheSource, Projection, RenderSourcePlacements,
    SceneData, SceneRenderQueue, ShaderBuffer, ShadowMaterials, TomeWorld, VegetationMeshInputs,
    ViewSettings, WorldShadowDrawSettings, WorldShadowMeshSources,
};

#[derive(Component, Clone, Copy)]
pub(super) enum LocalLightSource {
    Placed(usize),
    Fx(u16),
}
impl LocalLightSource {
    pub(super) fn key(self, placed_count: usize) -> Result<usize, String> {
        let key = match self {
            Self::Placed(index) => index,
            Self::Fx(slot) => placed_count
                .checked_add(usize::from(slot))
                .ok_or("local light registry overflow")?,
        };
        u16::try_from(key).map_err(|_| "local light registry exceeds16-bit identities")?;
        Ok(key)
    }
}

#[derive(Resource, Default)]
pub(super) struct LocalShadowViewControls(pub(super) local_shadow_cache::LocalShadowCacheControls);

#[derive(Resource)]
pub(super) struct LocalShadowOwner {
    pub settings: game_settings::LocalShadowSettings,
    pub atlas_image: Handle<Image>,
    pub cache_image: Handle<Image>,
    pub atlas: render_shadow::ShadowAtlasAllocator,
    pub cache: local_shadow_cache::LocalShadowCache,
    pub world_query: std::sync::Arc<local_caster_query::LocalWorldQuery>,
    pub precomputed_world_casters: HashMap<usize, Vec<Vec<u32>>>,
    pub query_job_count: u32,
    pub hardware_bias_point: [f32; 3],
    pub hardware_bias_spot: [f32; 3],
    pub copy_state: [u32; 9],
    /// 043800 clears source view-definition WORD+64;374e40 copies it to
    /// prepared view+3a34. This is the rewrite's ordinary main view owner.
    pub view_flags: u16,
}

pub(super) struct LocalProjectedLight {
    pub entity: Entity,
    pub source_orientation: [[f32; 3]; 2],
    pub request: render_shadow::LocalShadowRequest,
    pub clips: Vec<render_shadow::ShadowMatrix>,
    pub sides: Vec<Option<LocalShadowSide>>,
    pub receiver_sides: Vec<(render_shadow::AtlasAllocation, render_shadow::ShadowMatrix)>,
    pub world_casters: Vec<Vec<u32>>,
    ///3285a0/328900 whole-light surface lists, static then dynamic. Each
    ///entry retains its model source and independently owned draw instance.
    pub model_casters: [Vec<(usize, usize)>; 2],
    pub refresh_dynamic: bool,
}

pub(super) struct LocalShadowSide {
    pub allocation: render_shadow::AtlasAllocation,
    pub geometry: render_shadow::LocalShadowSideGeometry,
    pub cache: Option<local_shadow_cache::LocalShadowCacheEntry>,
}

#[derive(Resource, Default)]
pub(super) struct LocalShadowCpu {
    pub current: Option<(u32, Vec<LocalProjectedLight>)>,
    /// The particle systems the current lights' caster lists address.
    pub runtime_surfaces: Option<std::sync::Arc<Vec<shadow_updates::RuntimeSurfaceCaster>>>,
    error: Option<String>,
    reported: bool,
}

type LocalProjection = (Vec<render_shadow::ShadowMatrix>, Vec<[f32; 4]>);
type LocalModelBuckets = [Vec<(usize, usize)>; 2];
type LocalModelInputs = [(
    Vec<render_model::LocalModelCasterRecord>,
    Vec<(usize, usize)>,
); 2];

fn collect_local_light_models(
    request: &render_shadow::LocalShadowRequest,
    light: &entities::PlacedLight,
    view_flags: u16,
    camera_clip: &render_shadow::ShadowMatrix,
    inputs: &LocalModelInputs,
) -> Result<LocalModelBuckets, String> {
    let (volume_clip, _) = render_shadow::local_light_volume_projection(
        light.position,
        light.rotation,
        request.candidate.kind as u32,
        request.candidate.range,
        authored_light_cosines(light.angular_cutoff, light.angular_falloff).0,
    )?;
    let mut selected = Vec::new();
    let mut sort_keys = Vec::new();
    Ok(std::array::from_fn(|bucket| {
        let (records, keys) = &inputs[bucket];
        //32d4b0 initializes definition+20 to zero for both model passes;
        //3285a0/328900 therefore retain their original radial sorting.
        render_model::collect_local_model_casters_into(
            records,
            &volume_clip,
            camera_clip,
            light.position,
            bucket != 0,
            view_flags,
            false,
            &mut selected,
            &mut sort_keys,
        );
        selected.iter().map(|&index| keys[index]).collect()
    }))
}

fn project_local_shadow(
    request: &render_shadow::LocalShadowRequest,
    light: &entities::PlacedLight,
    view_flags: u16,
    camera: &render_shadow::SpotFitCamera<'_>,
    scratch: &mut render_shadow::ProjectionFitScratch,
) -> Result<LocalProjection, String> {
    let near = light.shadow_near_plane.unwrap_or(0.1);
    let mode = render_shadow::local_shadow_fit_mode(
        request.priority,
        request.candidate.flags[0],
        view_flags,
        2,
    );
    let mut crops = vec![[-1.0, -1.0, 1.0, 1.0]; request.side_count];
    let clips = if request.candidate.kind == 2 {
        render_shadow::prepare_spot_projections(
            &render_shadow::SpotProjectionInput {
                position: light.position,
                basis: light.rotation,
                cutoff_cosine: authored_light_cosines(light.angular_cutoff, light.angular_falloff)
                    .0,
                near,
                far: request.candidate.range,
                side_count: request.side_count,
                fit_mode: mode,
            },
            Some(camera),
            &mut crops,
            scratch,
        )?
    } else {
        let mut bank: [[_; 4]; 6] = crops.as_slice().try_into().unwrap();
        let clips = render_shadow::prepare_omni_projections(
            light.position,
            near,
            request.candidate.range,
            mode,
            Some(camera),
            &mut bank,
            scratch,
        )?;
        crops.copy_from_slice(&bank);
        clips.to_vec()
    };
    Ok((clips, crops))
}

struct LocalStaticInputs {
    clip: render_shadow::ShadowMatrix,
    world: Vec<u32>,
    models: Vec<(usize, usize)>,
    /// Exact published rigid transform plus weak palette generation; no second palette owner.
    model_poses: Vec<(
        Option<std::sync::Weak<shadow_updates::RestSkinning>>,
        [[f32; 4]; 4],
    )>,
    /// Particle system surfaces as of the cache entry's first source
    /// generation: like any static-bucket model they stay in the cached
    /// layer until it is rebuilt (the cache key is the light pose, 2cd500).
    runtime_surfaces: Vec<shadow_updates::RuntimeShadowSurface>,
    clocks: game_clock::GameplayViewClocks,
    dimensions: [u32; 2],
    prepared: Option<(Vec<shadow_pass::ShadowInstance>, bool)>,
}

impl LocalStaticInputs {
    fn certify_model_poses(
        &mut self,
        sources: &shadow_updates::ModelShadowSources,
        placements: &RenderSourcePlacements,
    ) {
        self.model_poses = self
            .models
            .iter()
            .map(|&(source, _)| {
                let source = &sources.0[source];
                let placement = &placements.0[source.placement];
                (
                    source
                        .skinning
                        .as_ref()
                        .and_then(|skin| skin.as_ref().ok())
                        .map(std::sync::Arc::downgrade),
                    render_model::affine_rows(
                        placement.position,
                        placement.rotation,
                        placement.scale,
                    ),
                )
            })
            .collect();
    }

    fn matches_models(
        &self,
        records: &[(usize, usize)],
        clip: render_shadow::ShadowMatrix,
        sources: &shadow_updates::ModelShadowSources,
        placements: &RenderSourcePlacements,
        runtime: Option<&std::sync::Arc<Vec<shadow_updates::RuntimeSurfaceCaster>>>,
    ) -> bool {
        self.model_poses.len() == self.models.len()
            && self
                .models
                .iter()
                .copied()
                .eq(local_side_model_iter(records, clip, sources))
            && self
                .models
                .iter()
                .zip(&self.model_poses)
                .all(|(&(source, _), (previous, model))| {
                    let source = &sources.0[source];
                    let Some(placement) = placements.0.get(source.placement) else {
                        return false;
                    };
                    *model
                        == render_model::affine_rows(
                            placement.position,
                            placement.rotation,
                            placement.scale,
                        )
                        && match (previous, source.skinning.as_ref()) {
                            (None, None) => true,
                            (Some(previous), Some(Ok(current))) => {
                                previous.as_ptr() == std::sync::Arc::as_ptr(current)
                            }
                            _ => false,
                        }
                })
            && self
                .runtime_surfaces
                .iter()
                .eq(local_side_runtime_surface_iter(records, clip, runtime))
    }
}

#[derive(Resource, Default)]
pub(super) struct LocalShadowDraws {
    static_inputs: HashMap<u32, LocalStaticInputs>,
    matrices: Option<Handle<ShaderBuffer>>,
    error: Option<String>,
    reported: bool,
    pub(super) buffer_writes:
        Option<crate::rendering::bevy_backend::asset_preparation::AssetWrites<ShaderBuffer>>,
}

fn local_side_models(
    records: &[(usize, usize)],
    clip: render_shadow::ShadowMatrix,
    sources: &shadow_updates::ModelShadowSources,
) -> Vec<(usize, usize)> {
    local_side_model_iter(records, clip, sources).collect()
}

fn local_side_model_iter<'a>(
    records: &'a [(usize, usize)],
    clip: render_shadow::ShadowMatrix,
    sources: &'a shadow_updates::ModelShadowSources,
) -> impl Iterator<Item = (usize, usize)> + 'a {
    let clip = std::array::from_fn(|i| clip[i / 4][i % 4]);
    //329120 repeats side-frustum admission after the whole-light collector.
    records
        .iter()
        .copied()
        .filter(move |&(source, _)| source < sources.0.len())
        .filter(move |&(source, _)| sources.0[source].flags_18bc & 8 != 0)
        .filter(move |&(source, _)| {
            let bounds = sources.0[source].bounds;
            !render_model::transformed_aabb_clip_cull(&clip, bounds[0], bounds[1]).culled
        })
}

/// The particle system surfaces of a whole-light caster list inside one
/// side, culled by system bounds as 329120 culls models.
fn local_side_runtime_surfaces(
    records: &[(usize, usize)],
    clip: render_shadow::ShadowMatrix,
    runtime_surfaces: Option<&std::sync::Arc<Vec<shadow_updates::RuntimeSurfaceCaster>>>,
) -> Vec<shadow_updates::RuntimeShadowSurface> {
    local_side_runtime_surface_iter(records, clip, runtime_surfaces)
        .cloned()
        .collect()
}

fn local_side_runtime_surface_iter<'a>(
    records: &'a [(usize, usize)],
    clip: render_shadow::ShadowMatrix,
    runtime_surfaces: Option<&'a std::sync::Arc<Vec<shadow_updates::RuntimeSurfaceCaster>>>,
) -> impl Iterator<Item = &'a shadow_updates::RuntimeShadowSurface> + 'a {
    let clip = std::array::from_fn(|i| clip[i / 4][i % 4]);
    records
        .iter()
        .filter_map(move |&(source, _)| {
            let runtime = runtime_surfaces?;
            shadow_updates::runtime_surface_caster_index(source, runtime.len())
                .map(|index| &runtime[index])
        })
        .filter(move |caster| {
            !render_model::transformed_aabb_clip_cull(&clip, caster.bounds[0], caster.bounds[1])
                .culled
        })
        .flat_map(|caster| caster.surfaces.iter())
}

pub(super) fn publish_local_shadow_draws(
    owner: Option<Res<LocalShadowOwner>>,
    cpu: Res<LocalShadowCpu>,
    scene: Res<SceneData>,
    sources: Res<WorldShadowMeshSources>,
    model_sources: Res<shadow_updates::ModelShadowSources>,
    placements: Res<RenderSourcePlacements>,
    materials: Res<ShadowMaterials>,
    meshes: Res<Assets<Mesh>>,
    images: Res<Assets<Image>>,
    vegetation: Res<VegetationMeshInputs>,
    clocks: Res<game_clock_runtime::GameplayViewClock>,
    queue: Res<SceneRenderQueue>,
    live_buffers: Res<Assets<ShaderBuffer>>,
    mut draws: ResMut<LocalShadowDraws>,
    mut output: ResMut<shadow_pass::LocalShadowSceneFrame>,
    (completion, profile, mut commands, matrix_bank, (vegetation_wind, world_wind), model_data): (
        Res<shadow_pass::LocalShadowCompletion>,
        Option<Res<frame_profile::CpuFrameProfile>>,
        Commands,
        Res<super::world_instances::WorldMatrices>,
        (
            Option<Res<super::vegetation_wind::VegetationWind>>,
            Option<Res<super::fog_scene::WorldWind>>,
        ),
        Option<Res<super::model_motion::ModelProbeLighting>>,
    ),
) {
    let _span = profile.as_deref().map(|p| p.measure(25));
    output.0 = None;
    let (Some(owner), Some((frame, lights))) = (owner, cpu.current.as_ref()) else {
        return;
    };
    let mut shadow_textures = super::scene_queue::ShadowTextureRequests::new(&queue);
    // bevy_backend: staged buffer writes, committed by commit_shadow_buffer_writes.
    let mut buffers =
        crate::rendering::bevy_backend::asset_preparation::DeferredAssets::new(&live_buffers);
    let result = (|| -> Result<shadow_pass::LocalShadowSubmission, String> {
        let clocks = *clocks.clocks().map_err(str::to_owned)?;
        let quality = scene
            .shadow_quality
            .as_ref()
            .ok_or("local shadow quality is unavailable")?;
        let sort_shadows_ccw = scene
            .shadow_sort_ccw
            .ok_or("WORLD shadow sorting setting is unavailable")?;
        let completed = completion
            .0
            .lock()
            .map_err(|_| "local completion lock poisoned")?
            .as_ref()
            .filter(|(_, atlas, cache, _)| {
                *atlas == owner.atlas_image.id() && *cache == owner.cache_image.id()
            })
            .map(|(_, _, _, entries)| entries.clone())
            .unwrap_or_default();
        // Retain the first source generation before resolving streaming assets.
        // A delayed GPU upload must not replace its pose, clock or caster list.
        for light in lights {
            for (side_index, side) in light.sides.iter().enumerate() {
                let Some(side) = side else {
                    continue;
                };
                let Some(cache) = &side.cache else {
                    continue;
                };
                let allocation = cache.allocation;
                draws
                    .static_inputs
                    .entry(allocation.id)
                    .or_insert_with(|| LocalStaticInputs {
                        clip: light.clips[side_index],
                        world: light.world_casters[side_index].clone(),
                        models: local_side_models(
                            &light.model_casters[0],
                            light.clips[side_index],
                            &model_sources,
                        ),
                        model_poses: Vec::new(),
                        runtime_surfaces: local_side_runtime_surfaces(
                            &light.model_casters[0],
                            light.clips[side_index],
                            cpu.runtime_surfaces.as_ref(),
                        ),
                        clocks,
                        dimensions: [
                            (allocation.rect[2] - allocation.rect[0] + 1) as u32,
                            (allocation.rect[3] - allocation.rect[1] + 1) as u32,
                        ],
                        prepared: None,
                    });
                let retained = draws.static_inputs.get_mut(&allocation.id).unwrap();
                if retained.model_poses.len() != retained.models.len() {
                    retained.certify_model_poses(&model_sources, &placements);
                }
            }
        }
        draws.static_inputs.retain(|id, _| {
            lights.iter().any(|l| {
                l.sides
                    .iter()
                    .flatten()
                    .any(|s| s.cache.as_ref().is_some_and(|c| c.allocation.id == *id))
            })
        });
        if draws.matrices.is_none() {
            draws.matrices = matrix_bank.handle();
        }
        let matrices = draws.matrices.clone();
        let side_count = lights
            .iter()
            .map(|light| light.sides.iter().flatten().count())
            .sum();
        let mut layers = Vec::with_capacity(side_count);
        let mut regions = Vec::with_capacity(side_count);
        let winds = vegetation_wind
            .as_deref()
            .map(|wind| super::vegetation_wind::ShadowWinds {
                wind,
                world: world_wind.as_deref().and_then(|world| world.0.as_ref()),
            });
        let mut admission = super::shadow_preparation::WorldShadowAdmission::new(
            &scene.world,
            &sources,
            &materials,
        );
        if let Some(winds) = &winds {
            admission = admission.with_winds(winds);
        }
        let bias_of = |light: &LocalProjectedLight| {
            if light.request.candidate.kind == 2 {
                owner.hardware_bias_spot
            } else {
                owner.hardware_bias_point
            }
        };
        // Uncached sides build fresh inputs; cached sides read their stored ones.
        // Index: the side's ordinal over every present side, in light order.
        let mut fresh: Vec<Option<LocalStaticInputs>> = Vec::new();
        for light in lights {
            for (side_index, side) in light.sides.iter().enumerate() {
                let Some(side) = side else { continue };
                let clip = light.clips[side_index];
                let allocation = side.allocation;
                fresh.push(side.cache.is_none().then(|| LocalStaticInputs {
                    clip,
                    world: light.world_casters[side_index].clone(),
                    models: local_side_models(&light.model_casters[0], clip, &model_sources),
                    model_poses: Vec::new(),
                    runtime_surfaces: local_side_runtime_surfaces(
                        &light.model_casters[0],
                        clip,
                        cpu.runtime_surfaces.as_ref(),
                    ),
                    clocks,
                    dimensions: [
                        (allocation.rect[2] - allocation.rect[0] + 1) as u32,
                        (allocation.rect[3] - allocation.rect[1] + 1) as u32,
                    ],
                    prepared: None,
                }));
            }
        }
        // bevy_backend: each unprepared side's plans and caster instances
        // depend only on that side, so they are prepared on the compute pool.
        // Texture requests, errors and buffer staging are then applied in
        // side order, exactly as the serial walk interleaved them.
        type SidePreparation = (
            Vec<super::shadow_preparation::WorldShadowMaskPlan>,
            Vec<shadow_pass::ShadowInstance>,
            Vec<shadow_pass::ShadowInstance>,
            shadow_pass::ParallelShadowTargetDimensions,
        );
        let mut jobs: Vec<(usize, &LocalStaticInputs, [f32; 3])> = Vec::new();
        {
            let mut ordinal = 0;
            for light in lights {
                for side in light.sides.iter().flatten() {
                    let input = match side.cache.as_ref() {
                        Some(cache) => draws.static_inputs.get(&cache.allocation.id).unwrap(),
                        None => fresh[ordinal].as_ref().unwrap(),
                    };
                    if input.prepared.is_none() {
                        jobs.push((ordinal, input, bias_of(light)));
                    }
                    ordinal += 1;
                }
            }
        }
        let prepare_side = |input: &LocalStaticInputs,
                            bias: [f32; 3]|
         -> (Result<SidePreparation, String>, Vec<usize>) {
            let mut requests = super::scene_queue::ShadowTextureRequests::new(&queue);
            let result = (|| {
                let target = shadow_pass::ParallelShadowTargetDimensions {
                    width: input.dimensions[0],
                    height: input.dimensions[1],
                    layers: 1,
                    depth_32_bits: quality.depth_32_bits,
                };
                let settings = WorldShadowDrawSettings {
                    dimensions: target,
                    hardware_bias: bias,
                    sort_shadows_ccw,
                    source_flag_04: game_clock::RESET_VIEW_LOCAL_TIME_FLAG,
                    exclude_lod: true,
                    depth_clip: 1,
                };
                let plans = super::shadow_preparation::prepare_world_shadow_masks_with_admission(
                    &settings,
                    &admission,
                    &meshes,
                    &images,
                    &mut requests,
                    &[super::shadow_preparation::WorldShadowSelection::Ids(
                        &input.world,
                    )],
                    &input.clip,
                    Some(
                        input
                            .clocks
                            .view_shader_times(settings.source_flag_04)
                            .local_time,
                    ),
                    None,
                )?;
                let models = shadow_updates::prepare_model_shadow_instances(
                    &input.models,
                    input.clip,
                    bias,
                    0.0,
                    input.dimensions,
                    &input.clocks,
                    &model_sources,
                    &placements,
                    &materials,
                    &images,
                    &vegetation,
                    &mut requests,
                    model_data.as_deref(),
                )?;
                let runtime_surfaces = shadow_updates::prepare_runtime_surface_shadows(
                    &input.runtime_surfaces,
                    input.clip,
                    bias,
                    0.0,
                    input.dimensions,
                    &input.clocks,
                    &materials,
                    &images,
                    &vegetation,
                    &mut requests,
                )?;
                Ok((plans, models, runtime_surfaces, target))
            })();
            (result, requests.into_slots())
        };
        let mut prepared_sides: Vec<Option<(Result<SidePreparation, String>, Vec<usize>)>> =
            (0..fresh.len()).map(|_| None).collect();
        if jobs.len() > 1 {
            let prepare_side = &prepare_side;
            let done =
                bevy::tasks::ComputeTaskPool::get().scope_with_executor(false, None, |scope| {
                    for &(ordinal, input, bias) in &jobs {
                        scope.spawn(async move { (ordinal, prepare_side(input, bias)) });
                    }
                });
            for (ordinal, result) in done {
                prepared_sides[ordinal] = Some(result);
            }
        } else {
            for &(ordinal, input, bias) in &jobs {
                prepared_sides[ordinal] = Some(prepare_side(input, bias));
            }
        }
        drop(jobs);
        let mut ordinal = 0;
        for light in lights {
            let bias = bias_of(light);
            for (side_index, side) in light.sides.iter().enumerate() {
                let Some(side) = side else {
                    continue;
                };
                let side_ordinal = ordinal;
                ordinal += 1;
                let clip = light.clips[side_index];
                let allocation = side.allocation;
                let dimensions = [
                    (allocation.rect[2] - allocation.rect[0] + 1) as u32,
                    (allocation.rect[3] - allocation.rect[1] + 1) as u32,
                ];
                let cache = side.cache.as_ref().map(|c| c.allocation);
                let input = if let Some(cache) = cache {
                    draws.static_inputs.get_mut(&cache.id).unwrap()
                } else {
                    fresh[side_ordinal].as_mut().unwrap()
                };
                if input.prepared.is_none() {
                    let (result, slots) = prepared_sides[side_ordinal]
                        .take()
                        .ok_or("local side preparation is missing")?;
                    shadow_textures.append_slots(slots);
                    let (plans, models, runtime_surfaces, target) = result?;
                    let contains_models = !models.is_empty() || !runtime_surfaces.is_empty();
                    let mut built =
                        build_world_layer(plans, matrices.as_ref(), target, &mut buffers).instances;
                    built.extend(models);
                    built.extend(runtime_surfaces);
                    input.prepared = Some((built, contains_models));
                }
                let static_prepared = !cache.is_some_and(|c| completed.contains_key(&c.id));
                let (mut instances, contains_models) = if cache.is_none() {
                    // A fresh input is dropped after this frame: move, not clone.
                    input.prepared.take().unwrap()
                } else if static_prepared {
                    input.prepared.as_ref().unwrap().clone()
                } else {
                    (Vec::new(), input.prepared.as_ref().unwrap().1)
                };
                let static_instances = instances.len();
                let dynamic = if light.refresh_dynamic {
                    local_side_models(&light.model_casters[1], clip, &model_sources)
                } else {
                    Vec::new()
                };
                instances.extend(shadow_updates::prepare_model_shadow_instances(
                    &dynamic,
                    clip,
                    bias,
                    0.0,
                    dimensions,
                    &clocks,
                    &model_sources,
                    &placements,
                    &materials,
                    &images,
                    &vegetation,
                    &mut shadow_textures,
                    model_data.as_deref(),
                )?);

                if light.refresh_dynamic {
                    let surfaces = local_side_runtime_surfaces(
                        &light.model_casters[1],
                        clip,
                        cpu.runtime_surfaces.as_ref(),
                    );
                    instances.extend(shadow_updates::prepare_runtime_surface_shadows(
                        &surfaces,
                        clip,
                        bias,
                        0.0,
                        dimensions,
                        &clocks,
                        &materials,
                        &images,
                        &vegetation,
                        &mut shadow_textures,
                    )?);
                }

                layers.push(shadow_pass::ShadowLayer {
                    ops: shadow_pass::ShadowLayerOps {
                        depth: shadow_pass::ShadowLoad::Load,
                        stencil: shadow_pass::StencilLoad::Load,
                    },
                    cache: shadow_pass::ShadowCacheOp::None,
                    instances,
                });
                regions.push(shadow_pass::LocalShadowRegion {
                    atlas: allocation,
                    cache,
                    static_instances,
                    contains_models,
                    static_prepared,
                });
            }
        }
        let receiver = (|| -> Result<shadow_pass::LocalShadowReceiver, String> {
            let environment = scene
                .environment_render_parameters
                .as_ref()
                .ok_or("local receiver has no environment parameter owner")?;
            let bias = render_shadow::parallel_shader_bias(environment, quality.depth_32_bits)?;
            let mut ordered = lights.iter().collect::<Vec<_>>();
            ordered.sort_by_key(|l| l.request.candidate.source);
            let mut receiver = shadow_pass::LocalShadowReceiver {
                bias,
                lights: Vec::new(),
                shadows: Vec::new(),
            };
            for light in ordered {
                let count = light.sides.len();
                let first = receiver.shadows.len();
                //2f7260 admits entire ranges in gathered-light order. A full
                //256-record buffer rejects later ranges without wrapping.
                if first + count > tiled_lighting::SHADOW_BUFFER_CAPACITY {
                    continue;
                }
                for (index, (allocation, atlas)) in light.receiver_sides.iter().enumerate() {
                    let mut descriptor = [0u8; 256];
                    descriptor[4..8].copy_from_slice(&(allocation.slice as u32).to_le_bytes());
                    for (i, value) in atlas.iter().flatten().enumerate() {
                        descriptor[32 + i * 4..36 + i * 4].copy_from_slice(&value.to_le_bytes());
                    }
                    // Native culling leaves the inverse untouched. It is not
                    // read by the perspective local receiver; reserve its ABI
                    // bytes rather than inventing an inverse for a culled face.
                    if let Some(side) = &light.sides[index] {
                        for (i, value) in side.geometry.inverse_atlas.iter().flatten().enumerate() {
                            descriptor[96 + i * 4..100 + i * 4]
                                .copy_from_slice(&value.to_le_bytes());
                        }
                    }
                    let mut packet = [0; 36];
                    render_light::fill_tlf_shadow_packet(&descriptor, &mut packet);
                    receiver.shadows.push(packet);
                }
                let source = &light.source_orientation;
                receiver.lights.push(shadow_pass::LocalShadowReceiverLight {
                    entity: light.entity,
                    kind: light.request.candidate.kind as u32,
                    position: light.request.candidate.position,
                    left: source[0],
                    direction: source[1].map(|v| -v),
                    first: first as u32,
                    count: count as u32,
                });
            }
            Ok(receiver)
        })();
        Ok(shadow_pass::LocalShadowSubmission {
            revision: u64::from(*frame),
            atlas: owner.atlas_image.clone(),
            cache: owner.cache_image.clone(),
            atlas_extent: owner.settings.atlas,
            cache_extent: owner.settings.cache,
            depth_32_bits: quality.depth_32_bits,
            copy_state: owner.copy_state,
            layers,
            regions,
            receiver,
        })
    })();
    shadow_textures.submit(&mut commands);
    draws.buffer_writes = Some(buffers.into_writes());
    match result {
        Ok(frame) => {
            if draws.error.take().is_some() || !draws.reported {
                println!(
                    "Local atlas submissions online: {} regions, {} draws",
                    frame.regions.len(),
                    frame
                        .layers
                        .iter()
                        .map(|l| l.instances.len())
                        .sum::<usize>()
                );
                draws.reported = true;
            }
            output.0 = Some(frame.into());
        }
        Err(error) => {
            if draws.error.as_ref() != Some(&error) {
                eprintln!("Local atlas submissions pending: {error}");
                draws.error = Some(error);
            }
        }
    }
}

pub(super) fn initialize_local_shadow_owner(
    mut commands: Commands,
    scene: Res<SceneData>,
    tome_world: Option<Res<TomeWorld>>,
    view_settings: Res<ViewSettings>,
    mut images: ResMut<Assets<Image>>,
    mut programs: ResMut<ProgramCacheSource>,
    existing: Option<Res<LocalShadowOwner>>,
) {
    if existing.is_some() {
        return;
    }
    let result = prepare_local_shadow_owner(
        &scene,
        tome_world.as_deref(),
        &view_settings,
        &mut images,
        &mut programs,
    );
    match result {
        Ok(owner) => {
            println!(
                "Local shadow targets allocated: atlas={:?}, cache={:?}; awaiting actual side draws",
                owner.settings.atlas, owner.settings.cache
            );
            commands.insert_resource(owner);
        }
        Err(error) => eprintln!("Local shadow owner unavailable: {error}"),
    }
}

pub(super) fn prepare_local_shadow_owner(
    scene: &SceneData,
    tome_world: Option<&TomeWorld>,
    view_settings: &ViewSettings,
    images: &mut dyn crate::rendering::bevy_backend::asset_preparation::AssetWrite<Image>,
    programs: &mut ProgramCacheSource,
) -> Result<LocalShadowOwner, String> {
    let (_, mut settings) = game_settings::read_local_shadow_settings()?;
    let quality = scene
        .shadow_quality
        .as_ref()
        .ok_or("local shadows have no selected original quality")?;
    let parameters = scene
        .environment_render_parameters
        .as_ref()
        .ok_or("local shadow environment parameters are absent")?;
    let clamp = scene
        .shadow_depth_bias_clamp
        .ok_or("local shadow depth-bias clamp is absent")?;
    let hardware_bias_point =
        render_shadow::local_hardware_bias(parameters, 0, quality.depth_32_bits, clamp)?;
    let hardware_bias_spot =
        render_shadow::local_hardware_bias(parameters, 2, quality.depth_32_bits, clamp)?;
    let mut program_source = programs
        .0
        .try_lock()
        .map_err(|_| "program cache is busy".to_owned())?;
    let copy_state = program_source
        .as_mut()
        .map_err(|e| e.clone())?
        .definition(b"depthcopy")?
        .ok_or("depthCopy RPD is unavailable")?
        .render_state();
    let format = match render_shadow::parallel_shadow_depth_format(quality.depth_32_bits)? {
        render_shadow::ParallelShadowDepthFormat::Depth16 => {
            bevy::render::render_resource::TextureFormat::Depth16Unorm
        }
        render_shadow::ParallelShadowDepthFormat::Depth24Stencil8 => {
            bevy::render::render_resource::TextureFormat::Depth24PlusStencil8
        }
    };
    // The original D3D11 renderer allocates these arrays from its managed
    // shadow heap.  wgpu's D3D12 backend accounts the whole depth array
    // against the device budget.  Refuse an allocation whose worst-case
    // storage cannot fit before creating either image, so the optional local
    // shadow feature is omitted cleanly instead of poisoning both views and
    // entering the renderer's error loop.
    let bytes_per_texel = match format {
        bevy::render::render_resource::TextureFormat::Depth16Unorm => 2u64,
        bevy::render::render_resource::TextureFormat::Depth24PlusStencil8 => 4u64,
        _ => return Err("local shadow depth format is not supported".into()),
    };
    let bytes = |extent: [u32; 3]| {
        u64::from(extent[0])
            .saturating_mul(u64::from(extent[1]))
            .saturating_mul(u64::from(extent[2]))
            .saturating_mul(bytes_per_texel)
    };
    let requested_bytes = bytes(settings.atlas).saturating_add(bytes(settings.cache));
    // Keep a conservative headroom for the level's ordinary color/depth
    // targets. The adapter budget is not exposed in this main-world owner.
    // Preserve the feature by reducing the host cache dimensions before
    // allocation. The original D3D11 cache is an implementation detail, while
    // the visible atlas remains at its authored size whenever it fits.
    let hard_limit = 256u64 * 1024 * 1024;
    if requested_bytes > hard_limit {
        settings.cache[0] = settings.cache[0].min(1024);
        settings.cache[1] = settings.cache[1].min(1024);
        let reduced = bytes(settings.atlas).saturating_add(bytes(settings.cache));
        if reduced > hard_limit {
            settings.atlas[0] = settings.atlas[0].min(1536);
            settings.atlas[1] = settings.atlas[1].min(1536);
        }
        let effective = bytes(settings.atlas).saturating_add(bytes(settings.cache));
        if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
            eprintln!(
                "HOST local shadow target reduced for D3D12 budget: authored_bytes={requested_bytes} effective_bytes={effective} atlas={:?} cache={:?}",
                settings.atlas, settings.cache
            );
        }
    }
    let roots = vec![
        [
            0,
            0,
            settings.atlas[0] as i32 - 1,
            settings.atlas[1] as i32 - 1
        ];
        settings.atlas[2] as usize
    ];
    let cache_roots = vec![
        [
            0,
            0,
            settings.cache[0] as i32 - 1,
            settings.cache[1] as i32 - 1
        ];
        settings.cache[2] as usize
    ];
    let topology = worker_topology::cpu_topology()?;
    let query_job_count = worker_topology::local_shadow_query_job_count(&topology);
    let mut precomputed_world_casters = HashMap::new();
    let precompute_started = std::time::Instant::now();
    if let Some(tome) = tome_world.as_ref() {
        let view = view_settings.0.as_ref().map_err(Clone::clone)?;
        let queries = local_caster_query::StaticLightCasterQueries {
            bytes: &tome.bytes,
            tree: &tome.tree,
            data: &tome.query_data,
            gates: &tome.gate_states,
            world: &scene.world,
            job_count: query_job_count,
            object_imprecision: view.umbra_distance_imprecision,
            accurate_threshold: view.umbra_accurate_threshold,
        };
        let precompute = |light: &entities::PlacedLight| -> Result<Option<Vec<Vec<u32>>>, String> {
            //881640 copies actor m_lightCulling(+448) to render-light+68.
            //232e50 only precomputes static-position shadow-enabled lights.
            if light.no_shadows || light.culling != entities::LightCulling::StaticPosition {
                return Ok(None);
            }
            let kind = match light.kind {
                entities::LightType::Point | entities::LightType::HalfPoint => 0,
                entities::LightType::Spot => 2,
                _ => return Ok(None),
            };
            let color = Color::srgb(
                light.color[0].max(0.),
                light.color[1].max(0.),
                light.color[2].max(0.),
            )
            .to_linear();
            let preset = light_preset(light, [color.red, color.green, color.blue])
                .ok_or("local caster precomputation has no original light preset")?;
            let near = light.shadow_near_plane.unwrap_or(0.1);
            let clips = if kind == 2 {
                vec![render_shadow::unfitted_spot_projection(
                    light.position,
                    light.rotation,
                    authored_light_cosines(light.angular_cutoff, light.angular_falloff).0,
                    near,
                    preset.range,
                )]
            } else {
                render_shadow::prepare_omni_projections(
                    light.position,
                    near,
                    preset.range,
                    0,
                    None,
                    &mut [[-1., -1., 1., 1.]; 6],
                    &mut render_shadow::ProjectionFitScratch::default(),
                )?
                .to_vec()
            };
            queries.query_light(light.position, &clips).map(Some)
        };
        // bevy_backend: 232e50 queries each static light independently; the
        // lights are spread over the compute pool in ordered chunks, and the
        // results are applied in light order so the first error is the one
        // the serial loop reports.
        let lights = &scene.placed_lights;
        let chunk = lights.len().div_ceil(64).max(1);
        let precompute = &precompute;
        let mut parts =
            bevy::tasks::ComputeTaskPool::get().scope_with_executor(false, None, |scope| {
                for (index, part) in lights.chunks(chunk).enumerate() {
                    scope.spawn(
                        async move { (index, part.iter().map(precompute).collect::<Vec<_>>()) },
                    );
                }
            });
        parts.sort_unstable_by_key(|(index, _)| *index);
        for (source, faces) in parts.into_iter().flat_map(|(_, part)| part).enumerate() {
            if let Some(faces) = faces? {
                precomputed_world_casters.insert(source, faces);
            }
        }
    }
    println!(
        "Local caster precomputation: {} lights, {} caster IDs in {:.1} ms, task-pool jobs={query_job_count}, physical cores={}",
        precomputed_world_casters.len(),
        precomputed_world_casters.values().flatten().map(Vec::len).sum::<usize>(),
        precompute_started.elapsed().as_secs_f64() * 1e3,
        topology.words[1]
    );
    let mut image = |extent: [u32; 3], label: &'static str| -> Result<Handle<Image>, String> {
        Ok(images.add(shadow_pipeline::shadow_depth_image_named(
            bevy::render::render_resource::Extent3d {
                width: extent[0],
                height: extent[1],
                depth_or_array_layers: extent[2],
            },
            format,
            label,
        )?))
    };
    let atlas_image = image(settings.atlas, "local shadow atlas")?;
    let cache_image = image(settings.cache, "local shadow static cache")?;
    Ok(LocalShadowOwner {
        settings,
        atlas_image,
        cache_image,
        atlas: render_shadow::ShadowAtlasAllocator::new(&roots, 0),
        cache: local_shadow_cache::LocalShadowCache::new(&[cache_roots]),
        view_flags: 0,
        world_query: scene.world.spatial_query(),
        precomputed_world_casters,
        query_job_count,
        hardware_bias_point,
        hardware_bias_spot,
        copy_state,
    })
}

pub(super) fn prepare_local_shadow_cpu(
    owner: Option<ResMut<LocalShadowOwner>>,
    scene: Res<SceneData>,
    lights: Query<(
        Entity,
        &LocalLightSource,
        &Visibility,
        Option<&super::fx_lights::FxLightRecord>,
    )>,
    cameras: Query<(&Camera, &Transform, &Projection), With<Camera3d>>,
    coarse: Res<coarse_depth::CoarseDepthMailbox>,
    frame: Res<bevy::diagnostic::FrameCount>,
    mut cpu: ResMut<LocalShadowCpu>,
    model_frame: Res<shadow_updates::ModelCasterFrame>,
    model_sources: Res<shadow_updates::ModelShadowSources>,
    runtime_casters: Res<shadow_updates::RuntimeSurfaceCasters>,
    completion: Res<shadow_pass::LocalShadowCompletion>,
    retained_draws: Res<LocalShadowDraws>,
    placements: Res<RenderSourcePlacements>,
    mut view_controls: ResMut<LocalShadowViewControls>,
    profile: Option<Res<frame_profile::CpuFrameProfile>>,
) {
    let _span = profile.as_deref().map(|p| p.measure(24));
    cpu.current = None;
    cpu.runtime_surfaces = None;
    let Some(mut owner) = owner else {
        return;
    };
    if let Ok(done) = completion.0.lock() {
        if let Some((_, atlas, cache, entries)) = &*done {
            if *atlas == owner.atlas_image.id() && *cache == owner.cache_image.id() {
                owner.cache.acknowledge_models(entries);
            }
        }
    }
    owner
        .cache
        .apply_view_controls(std::mem::take(&mut view_controls.0));
    let result = (|| -> Result<Vec<LocalProjectedLight>, String> {
        if owner.view_flags & 2 != 0 {
            return Ok(Vec::new());
        }
        let (camera, transform, projection) = cameras.single().map_err(|e| e.to_string())?;
        let Projection::Custom(custom) = projection else {
            return Err("local shadows have no original camera projection".into());
        };
        let projection = custom
            .get::<camera_projection::GameProjection>()
            .ok_or("local shadow camera type is absent")?;
        let extent = camera
            .physical_viewport_size()
            .ok_or("local camera viewport is absent")?;
        let horizontal_fov = tome::render_fov_radians(
            projection.reference_horizontal_degrees,
            extent.x,
            extent.y,
            1.0,
        )?
        .0;
        let pose = game_pose_from_view_transform(transform);
        let camera_position = view_to_game(transform.translation);
        let view = tome::render_query_base_rows(Mat4::IDENTITY.to_cols_array_2d(), pose);
        let matrix = projection.rows();
        let vp = render_shadow::multiply_rows(matrix, view);
        let (model_frame_number, model_casters) =
            model_frame.current.as_ref().ok_or_else(|| {
                model_frame
                    .error
                    .clone()
                    .unwrap_or("local model collector is unavailable".into())
            })?;
        if *model_frame_number != frame.0 {
            return Err("local model collector belongs to another frame".into());
        }
        let mut inverse_projection = [[0.0; 4]; 4];
        let mut inverse_vp = [[0.0; 4]; 4];
        if !render_shadow::invert_rows(&matrix, &mut inverse_projection)
            || !render_shadow::invert_rows(&vp, &mut inverse_vp)
        {
            return Err("local camera is singular".into());
        }
        let snapshot = coarse.latest()?;
        let pixels = snapshot
            .as_ref()
            .filter(|v| v.metadata.source_extent == [extent.x, extent.y])
            .map(|v| v.pixels.as_ref());
        let camera_fit = render_shadow::SpotFitCamera {
            planes: render_shadow::frustum_planes(vp, false, true),
            view,
            projection: matrix,
            inverse_projection,
            inverse_view_projection: inverse_vp,
            near: projection.near,
            coarse: pixels,
        };
        let mut sources = HashMap::new();
        let mut candidates = Vec::new();
        for (entity, source, visibility, runtime) in &lights {
            if *visibility == Visibility::Hidden {
                continue;
            }
            let key = source.key(scene.placed_lights.len())?;
            let light = match *source {
                LocalLightSource::Placed(index) => scene
                    .placed_lights
                    .get(index)
                    .ok_or("local light lost its authored source")?,
                LocalLightSource::Fx(_) => {
                    &runtime
                        .ok_or("FXLight source lost its retained record")?
                        .descriptor
                }
            };
            let kind = match light.kind {
                entities::LightType::Point => 0,
                entities::LightType::HalfPoint => 1,
                entities::LightType::Spot => 2,
                _ => continue,
            };
            let range = if let Some(runtime) = runtime {
                super::fx_lights::value(&runtime.base, 0x80)
            } else {
                let color = Color::srgb(
                    light.color[0].max(0.0),
                    light.color[1].max(0.0),
                    light.color[2].max(0.0),
                )
                .to_linear();
                light_preset(light, [color.red, color.green, color.blue])
                    .ok_or("local light preset is unresolved")?
                    .range
            };
            let quality = if kind != 2 || light.no_shadows {
                0
            } else {
                match light.spot_shadow_quality.as_deref() {
                    None | Some("SPOT_SHADOWQUALITY_NORMAL") => 0,
                    Some("SPOT_SHADOWQUALITY_DUALSHADOW") => 1,
                    Some("SPOT_SHADOWQUALITY_EXTRA_RESOLUTION") => 2,
                    Some(value) => {
                        return Err(format!("unsupported original spot shadow quality {value}"));
                    }
                }
            };
            let flags = if let Some(runtime) = runtime {
                [runtime.base[0], runtime.base[1]]
            } else {
                [
                    (u8::from(!light.no_shadows) * 2)
                        | (u8::from(light.cast_volumetric_shadows) * 0x20)
                        | (u8::from(light.dont_alter_volumetric_dynamic_shadow) * 0x40),
                    u8::from(light.scatter_only),
                ]
            };
            sources.insert(key, (entity, light));
            candidates.push(render_shadow::LocalShadowCandidate {
                source: key,
                flags,
                kind,
                quality,
                position: light.position,
                range,
            });
        }
        // Runtime capture maps158 authored lights in strictly increasing
        // declaration order, independently of Bevy entity iteration. Spawned
        // runtime lights require their own retained registry entries later.
        candidates.sort_by_key(|candidate| candidate.source);
        let settings = owner.settings;
        let additional_view = owner.view_flags & 1 != 0;
        let quality = scene
            .shadow_quality
            .as_ref()
            .ok_or("local shadow quality is absent")?;
        let (mut requests, _) = render_shadow::size_local_shadow_requests(
            &candidates,
            camera_position,
            horizontal_fov,
            &settings,
            quality.local_low_resolution_divider,
            additional_view,
            0,
            &mut owner.atlas,
        );
        for request in &mut requests {
            request.side_count = render_shadow::local_shadow_side_count(
                request.candidate.kind,
                request.candidate.quality,
                request.priority,
            );
        }
        let runtime_surfaces = runtime_casters.current.as_ref().map(|(_, casters)| casters);
        let model_inputs: LocalModelInputs = std::array::from_fn(|bucket| {
            let mut records = Vec::new();
            let mut inputs = Vec::new();
            if requests.is_empty() {
                return (records, inputs);
            }
            for caster in model_casters
                .iter()
                .filter(|caster| caster.dynamic == (bucket != 0))
            {
                for &instance in &caster.instances {
                    records.push(render_model::LocalModelCasterRecord {
                        bounds: model_sources.0[caster.source].bounds,
                        camera_clip_mask: caster.camera_clip_mask,
                    });
                    inputs.push((caster.source, instance));
                }
            }
            // FX systems are static-bucket model owners (201480).
            {
                for (index, caster) in runtime_surfaces
                    .iter()
                    .flat_map(|p| p.iter())
                    .enumerate()
                    .filter(|(_, caster)| caster.dynamic == (bucket != 0))
                {
                    records.push(render_model::LocalModelCasterRecord {
                        bounds: caster.bounds,
                        camera_clip_mask: caster.camera_clip_mask,
                    });
                    inputs.push((usize::MAX - index, 0));
                }
            }
            (records, inputs)
        });
        // Fitting and model selection have no atlas/cache side effects. Run the same
        // original numeric helpers on independent light banks, then restore
        // request order before the native allocator and cache are touched.
        let chunk_size = requests
            .len()
            .div_ceil(owner.query_job_count as usize)
            .max(1);
        let mut projected = bevy::tasks::ComputeTaskPool::get().scope_with_executor(
            crate::platform::worker_topology::scope_ticks_pool(),
            None,
            |scope| {
                for (chunk, requests) in requests.chunks(chunk_size).enumerate() {
                    let source_lights = &sources;
                    let camera = &camera_fit;
                    let view_flags = owner.view_flags;
                    let model_inputs = &model_inputs;
                    scope.spawn(async move {
                        let mut scratch = render_shadow::ProjectionFitScratch::default();
                        (
                            chunk,
                            requests
                                .iter()
                                .map(|request| {
                                    let light = source_lights[&request.candidate.source].1;
                                    (
                                        project_local_shadow(
                                            request,
                                            light,
                                            view_flags,
                                            camera,
                                            &mut scratch,
                                        ),
                                        collect_local_light_models(
                                            request,
                                            light,
                                            view_flags,
                                            &vp,
                                            model_inputs,
                                        ),
                                    )
                                })
                                .collect::<Vec<_>>(),
                        )
                    });
                }
            },
        );
        projected.sort_by_key(|(chunk, _)| *chunk);
        let mut output = Vec::with_capacity(requests.len());
        for (request, (projected, model_casters)) in requests
            .into_iter()
            .zip(projected.into_iter().flat_map(|(_, results)| results))
        {
            let light = sources[&request.candidate.source].1;
            //333570/332f20 reserve every face before doing any projection.
            //One failed reservation releases the entire light's partial bank.
            let mut allocations = Vec::with_capacity(request.side_count);
            for _ in 0..request.side_count {
                let Some(allocation) = owner
                    .atlas
                    .allocate(request.resolution[0] as u32, request.resolution[1] as u32)
                else {
                    break;
                };
                allocations.push(allocation);
            }
            if allocations.len() != request.side_count {
                for allocation in allocations {
                    owner.atlas.release(allocation.id);
                }
                continue;
            }
            let (clips, crops) = projected?;
            let id = u16::try_from(request.candidate.source)
                .map_err(|_| "local light registry exceeds16-bit identities")?;
            let mut bounds = [
                [f32::from_bits(0x7149f2ca); 3],
                [f32::from_bits(0xf149f2ca); 3],
            ];
            let mut sides = Vec::with_capacity(request.side_count);
            let mut receiver_sides = Vec::with_capacity(request.side_count);
            for (side, allocation) in allocations.into_iter().enumerate() {
                receiver_sides.push((
                    allocation,
                    render_shadow::local_shadow_side_atlas(
                        clips[side],
                        allocation,
                        [settings.atlas[0], settings.atlas[1]],
                    ),
                ));
                let Some(geometry) = render_shadow::local_shadow_side_geometry(
                    clips[side],
                    vp,
                    allocation,
                    [settings.atlas[0], settings.atlas[1]],
                )?
                else {
                    owner.atlas.release(allocation.id);
                    sides.push(None);
                    continue;
                };
                for axis in 0..3 {
                    if !(bounds[0][axis] < geometry.bounds[0][axis]) {
                        bounds[0][axis] = geometry.bounds[0][axis];
                    }
                    if !(bounds[1][axis] > geometry.bounds[1][axis]) {
                        bounds[1][axis] = geometry.bounds[1][axis];
                    }
                }
                let slot = render_shadow::local_shadow_cache_slot(
                    request.candidate.kind,
                    request.side_count,
                    side,
                );
                let key = local_shadow_cache::cache_key(id, slot as u32);
                let cache_source = local_shadow_cache::LocalShadowCacheSource {
                    position: light.position,
                    forward: light.rotation[0],
                    up: light.rotation[2],
                    crop: crops[side],
                    width: request.resolution[0] as u32,
                };
                //235880 publishes renderer dirtiness;2cc860/2cd200 revoke
                //cached model pixels. bevy_backend: validate that same source
                //at the existing lookup, including Hide/removal and palette
                //generation. A changed source gets a new real allocation and
                //GPU completion fence through insert(), never a ready bypass.
                let cached = owner
                    .cache
                    .lookup(0, key, &cache_source, frame.0)
                    .cloned()
                    .filter(|cached| match &model_casters {
                        Ok(models) => retained_draws
                            .static_inputs
                            .get(&cached.allocation.id)
                            .is_some_and(|input| {
                                input.matches_models(
                                    &models[0],
                                    clips[side],
                                    &model_sources,
                                    &placements,
                                    runtime_surfaces,
                                )
                            }),
                        // Preserve the original allocation/error boundary
                        //below; this error never publishes an accepted frame.
                        Err(_) => true,
                    });
                let cached = cached.or_else(|| {
                    owner
                        .cache
                        .insert(0, key, cache_source, request.resolution[1] as u32, frame.0)
                        .cloned()
                });
                sides.push(Some(LocalShadowSide {
                    allocation,
                    geometry,
                    cache: cached,
                }));
            }
            let precomputed = owner
                .precomputed_world_casters
                .get(&request.candidate.source);
            let world_casters = sides
                .iter()
                .enumerate()
                .map(|(side, geometry)| {
                    if geometry.is_none() {
                        return Vec::new();
                    }
                    let source_side = if request.candidate.kind == 2 { 0 } else { side };
                    if let Some(ids) = precomputed
                        .and_then(|faces| faces.get(source_side))
                        .filter(|ids| !ids.is_empty())
                    {
                        ids.clone()
                    } else {
                        //32cea0 uses aggregate light bounds and this side's clip
                        //only when the retained list for that face is empty.
                        owner
                            .world_query
                            .query(bounds, &clips[side])
                            .iter()
                            .enumerate()
                            .filter_map(|(id, &value)| (value != 0).then_some(id as u32))
                            .collect()
                    }
                })
                .collect();
            // Allocation/cache side effects retain native order, including
            // deferring a failed whole-light model query until this boundary.
            let model_casters = model_casters?;
            let delta: [f32; 3] = std::array::from_fn(|i| light.position[i] - camera_position[i]);
            let squared = (delta[1] * delta[1] + delta[0] * delta[0]) + delta[2] * delta[2];
            let skip_dynamic = request.priority <= quality.local_partial_dynamic_threshold
                && quality.local_partial_squared_distance < squared;
            let refresh_dynamic = request.candidate.flags[0] & 0x40 != 0 || !skip_dynamic;
            output.push(LocalProjectedLight {
                entity: sources[&request.candidate.source].0,
                source_orientation: [light.rotation[1], light.rotation[0]],
                request,
                clips,
                sides,
                receiver_sides,
                world_casters,
                model_casters,
                refresh_dynamic,
            });
        }
        //34fbf0's captured cache contains the current frame's lookup stamps
        //already. It evicts unused entries after preparation, preserving all
        //current hits; evicting before lookups would destroy cross-frame reuse.
        if !additional_view {
            owner.cache.evict_before(0, frame.0);
        }
        Ok(output)
    })();
    match result {
        Ok(lights) => {
            if cpu.error.take().is_some() || !cpu.reported {
                println!(
                    "Local shadow CPU projections online: {} lights, {} sides; GPU submission pending",
                    lights.len(),
                    lights.iter().map(|v| v.clips.len()).sum::<usize>()
                );
                cpu.reported = true;
            }
            cpu.current = Some((frame.0, lights));
            cpu.runtime_surfaces = runtime_casters
                .current
                .as_ref()
                .map(|(_, casters)| casters.clone());
        }
        Err(error) => {
            if cpu.error.as_ref() != Some(&error) {
                eprintln!("Local shadow CPU projections pending: {error}");
                cpu.error = Some(error);
            }
        }
    }
}
