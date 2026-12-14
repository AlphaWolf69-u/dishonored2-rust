//! Runtime world render actors (874c50/329120/31ad30). Prototypes prepare
//! shared geometry/materials before input without allocating managed actors.
//! Real entity generations instantiate draws only after GPU upload ack.
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Weak,
};

use bevy::prelude::*;
use hashbrown::HashMap;

use super::player_arms::{
    attachment::{Models, Template},
    RetiredModel,
};
use crate::{
    assets::equipment::attachment::Descriptor,
    gameplay::{
        entity_lifetime::{EntityId, LiveEntities},
        reference_frame::ReferenceFrame,
    },
};
pub(super) mod pipelines;
pub(super) struct Request {
    pub key: usize,
    pub descriptor: Arc<Descriptor>,
}
pub(super) struct Prepared {
    pub key: usize,
    pub model: Template,
}
#[derive(Clone, Copy, Default)]
pub(super) struct RenderState {
    pub hidden: bool,
    pub current: bool,
    pub previous: bool,
}
struct Entry {
    descriptor: Arc<Descriptor>,
    ///Actual render-model+18bc, independent of the shared declaration bit.
    flags_18bc: u8,
    local_cast_shadows: bool,
    frame: ReferenceFrame,
    scale: [f32; 3],
    visible: bool,
    area: Option<f32>,
    render: RenderState,
}
struct Prototype {
    descriptor: Weak<Descriptor>,
    model: Option<Arc<Template>>,
    uploaded: Arc<AtomicBool>,
    pipeline_error: Arc<pipelines::Failure>,
    error: Option<String>,
    owners: hashbrown::HashSet<Arc<str>>,
    lease: Arc<()>,
}
#[derive(Resource, Default)]
pub(super) struct WorldModels {
    entries: HashMap<EntityId, Entry>,
    prototypes: HashMap<usize, Prototype>,
    models: Models,
    retiring: HashMap<EntityId, RetiredModel>,
    retiring_resources: Vec<RetiredModel>,
    closing: bool,
}
/// Called only inside the existing F8 exclusive callback. The bounded snapshot
/// borrows runtime model entries; it does not walk placed level geometry.
pub(super) fn write_query_diagnostics(world: &World, output: &mut String) {
    use std::fmt::Write;
    let Some(owner) = world.get_resource::<WorldModels>() else {
        return;
    };
    let state = world
        .get_resource::<super::SceneRenderQueue>()
        .and_then(|queue| queue.shadow_ordinary_query.as_ref())
        .and_then(|query| query.state.as_ref());
    let _ = writeln!(
        output,
        "\nruntime model queries: {} entries; at most 32 current CPU explanations",
        owner.entries.len()
    );
    let pixels = world
        .get_resource::<super::SceneRenderQueue>()
        .map_or(0, |queue| queue.texture_viewport_pixels);
    for &id in owner.entries.keys().take(32) {
        match owner.query_diagnostic(id, state, pixels) {
            Ok(Some(explanation)) => {
                let _ = writeln!(output, "model {id:?}: {explanation}");
            }
            Ok(None) => {}
            Err(error) => {
                let _ = writeln!(output, "model {id:?}: query explanation failed: {error}");
            }
        }
    }
}
impl WorldModels {
    /// Borrow the actual renderer pose and draw entities for action diagnostics.
    /// Requested Entry.frame alone does not prove the surface publisher ran.
    pub(super) fn publication_pose(
        &self,
        id: EntityId,
    ) -> Option<(ReferenceFrame, [f32; 3], bool)> {
        let entry = self.entries.get(&id)?;
        Some((
            self.models.frame(id)?,
            entry.scale,
            matches!(
                &entry.descriptor.geometry,
                crate::assets::equipment::attachment::Geometry::Rigid(_)
            ),
        ))
    }
    pub(super) fn publication_draws(
        &self,
        id: EntityId,
    ) -> Option<impl Iterator<Item = Entity> + '_> {
        Some(
            self.models
                .projection_draws(id)?
                .map(|(entity, _, _, _, _)| entity),
        )
    }
    pub(super) fn publication_visibility(&self, id: EntityId) -> Option<(bool, bool, Option<f32>)> {
        let entry = self.entries.get(&id)?;
        self.models
            .has(id)
            .then_some((entry.visible, self.models.visible(id), entry.area))
    }
    /// F8/action-diagnostic only: re-evaluate the actual current 31ad30 inputs.
    /// This is a CPU explanation, not evidence of a completed GPU draw.
    pub(super) fn query_diagnostic(
        &self,
        id: EntityId,
        state: Option<&crate::visibility::tome::RenderQueryState>,
        viewport_pixels: u32,
    ) -> Result<Option<String>, String> {
        let Some(entry) = self.entries.get(&id) else {
            return Ok(None);
        };
        let bounds = self
            .interaction_bounds(id)
            .ok_or("runtime model bounds absent")?;
        let published_pose = self.models.frame(id);
        let Some(state) = state else {
            return Ok(Some(format!("query=absent requested={} model_present={} frame={:?} published_frame={published_pose:?} bounds={bounds:?}", entry.visible, self.models.has(id), entry.frame)));
        };
        let mut input = super::initial_placed_model_query(
            &entry.descriptor.placement,
            entry.descriptor.geometry.bounds(),
        )
        .ok_or("world model has no prepared bounds query")?;
        input.bounds = bounds;
        input.region = crate::render_model::range_region(
            bounds,
            entry
                .descriptor
                .placement
                .max_visible_range
                .unwrap_or(crate::render_model::INITIAL_MODEL_MAX_VISIBLE_RANGE),
        );
        let query = crate::visibility::tome::RenderAabbQuery::from_state(state)?;
        let eligible = crate::render_model::model_eligible(input.frame_flags, input.shape_flags);
        let in_region = crate::render_model::in_model_region(state.camera_point, input.region);
        let frustum = query.bounds_in_frustum(bounds)?;
        let (spatial_visible, area) = query.visibility_and_area(bounds)?;
        let accepted = crate::render_model::model_visible_area_pixels(
            &query,
            state.camera_point,
            viewport_pixels,
            input,
        )?;
        let pixels = area * viewport_pixels as f32;
        let reason = if !self.models.has(id) {
            "unpublished"
        } else if !entry.visible {
            "owner_hidden"
        } else if !eligible {
            "flags"
        } else if !in_region {
            "range"
        } else if !frustum {
            "frustum"
        } else if !spatial_visible {
            "spatial_depth"
        } else if accepted.is_none() {
            "minimum_area"
        } else {
            "accepted"
        };
        Ok(Some(format!("reason={reason} requested={} published_visible={} cached_area={:?} flags={:#x}/{:#x} camera={:?} viewport_pixels={viewport_pixels} tome_tile={:?} region={:?} bounds={bounds:?} eligible={eligible} in_region={in_region} frustum={frustum} spatial_visible={spatial_visible} area={area} pixels={pixels} threshold_pixels=25 accepted_area={accepted:?} frame={:?} published_frame={published_pose:?}", entry.visible, self.models.visible(id), entry.area, input.frame_flags, input.shape_flags, state.camera_point, state.viewport, input.region, entry.frame)))
    }
    pub(super) fn interaction_bounds(&self, id: EntityId) -> Option<[[f32; 3]; 2]> {
        let entry = self.entries.get(&id)?;
        Some(crate::render_model::transformed_bounds(
            entry.descriptor.geometry.bounds(),
            entry.frame.position,
            entry.frame.basis,
            entry.scale,
        ))
    }
    pub(super) fn interaction_visible(&self, id: EntityId) -> bool {
        self.entries
            .get(&id)
            .is_some_and(|entry| entry.visible && !entry.render.hidden && self.models.has(id))
    }
    pub(super) fn publish_clock(
        &self,
        id: EntityId,
        bank: &mut super::model_motion::ModelProbeLighting,
        patches: &mut crate::rendering::bevy_backend::shader_buffer_patches::ShaderBufferPatches,
        time: [f32; 2],
    ) {
        if let Some(draws) = self.models.projection_draws(id) {
            for (_, _, _, tag, _) in draws {
                if tag & 0x80000000 == 0 {
                    bank.publish_clock(patches, tag, time);
                }
            }
        }
    }
    pub(super) fn projection_keys(&self) -> impl Iterator<Item = EntityId> + '_ {
        self.entries.keys().copied()
    }
    pub(super) fn projection_input(
        &self,
        id: EntityId,
    ) -> Option<([[f32; 4]; 4], Vec<(usize, [[f32; 3]; 2])>)> {
        let entry = self.entries.get(&id)?;
        let affine =
            crate::render_model::affine_rows(entry.frame.position, entry.frame.basis, entry.scale);
        let model = [affine[0], affine[1], affine[2], [0., 0., 0., 1.]];
        let local = match &entry.descriptor.geometry {
            crate::assets::equipment::attachment::Geometry::Rigid(source) => source
                .surfaces
                .iter()
                .map(|surface| surface.authored_bounds)
                .collect::<Vec<_>>(),
            crate::assets::equipment::attachment::Geometry::Animated { model, .. } => model
                .surfaces
                .iter()
                .map(|surface| {
                    let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
                    for position in &surface.positions {
                        for axis in 0..3 {
                            bounds[0][axis] = bounds[0][axis].min(position[axis]);
                            bounds[1][axis] = bounds[1][axis].max(position[axis]);
                        }
                    }
                    bounds
                })
                .collect(),
        };
        let surfaces = local
            .into_iter()
            .enumerate()
            .map(|(surface, bounds)| {
                (
                    surface,
                    crate::render_model::transformed_bounds(
                        bounds,
                        entry.frame.position,
                        entry.frame.basis,
                        entry.scale,
                    ),
                )
            })
            .collect();
        Some((model, surfaces))
    }
    pub(super) fn projection_receivers(
        &self,
        layouts: &hashbrown::HashMap<bevy::asset::AssetId<Mesh>, u32>,
        materials: &super::ShadowMaterials,
        visibility: &Query<&ViewVisibility>,
        contexts: &super::projected_decals::ModelProjectionContexts,
        output: &mut Vec<crate::rendering::bevy_backend::projected_decals::Receiver>,
    ) {
        for (&id, entry) in &self.entries {
            if !entry.visible {
                continue;
            }
            let Some(draws) = self.models.projection_draws(id) else {
                continue;
            };
            let bounds = crate::render_model::transformed_bounds(
                entry.descriptor.geometry.bounds(),
                entry.frame.position,
                entry.frame.basis,
                entry.scale,
            );
            let affine = crate::render_model::affine_rows(
                entry.frame.position,
                entry.frame.basis,
                entry.scale,
            );
            let rigid = super::view_geometry::game_affine_to_view(&std::array::from_fn(|i| {
                affine[i / 4][i % 4]
            }))
            .to_matrix();
            let rows = contexts
                .rows(super::projected_decals::ModelKey::Actor(id))
                .cloned();
            for (entity, mesh, surface, probe, material) in draws {
                if !visibility
                    .get(entity)
                    .is_ok_and(|visibility| visibility.get())
                {
                    continue;
                }
                let Some(&layout) = layouts.get(&mesh.id()) else {
                    continue;
                };
                let Some(Ok(material)) = materials.map.get(material) else {
                    continue;
                };
                output.push(crate::rendering::bevy_backend::projected_decals::Receiver {
                    entity: bevy::render::sync_world::MainEntity::from(entity),
                    mesh: mesh.id(),
                    model: if matches!(
                        &entry.descriptor.geometry,
                        crate::assets::equipment::attachment::Geometry::Animated { .. }
                    ) {
                        Mat4::IDENTITY
                    } else {
                        rigid
                    },
                    probe,
                    world_instance: None,
                    opaque: material.source.main_blend_state & 1 == 0,
                    flags48: 0,
                    bounds,
                    layout,
                    surface,
                    model_projections: rows.clone(),
                });
            }
        }
    }
    pub(super) fn shadow_bounds(&self) -> impl Iterator<Item = [[f32; 3]; 2]> + '_ {
        self.entries
            .values()
            .filter(|entry| entry.visible && entry.flags_18bc & 8 != 0)
            .map(|entry| {
                crate::render_model::transformed_bounds(
                    entry.descriptor.geometry.bounds(),
                    entry.frame.position,
                    entry.frame.basis,
                    entry.scale,
                )
            })
    }
    pub(super) fn collect_shadow_casters(
        &self,
        materials: &super::ShadowMaterials,
        shader_data: &super::model_motion::ModelShaderData,
        inverse_view: &[[f32; 4]; 4],
        clip: &[f32; 16],
        cull_distance: f32,
        output: &mut Vec<super::shadow_updates::RuntimeSurfaceCaster>,
    ) -> Result<(), String> {
        for (&id, entry) in &self.entries {
            // Actual hidden state, independent of the main camera's visibility.
            if !entry.visible || entry.flags_18bc & 8 == 0 {
                continue;
            }
            let Some((bounds, mut surfaces)) = self.models.shadow_surfaces(id, materials)? else {
                continue;
            };
            let clock = shader_data.clock(super::model_motion::ModelKey::Actor(id));
            for surface in &mut surfaces {
                surface.clock = Some(clock);
            }
            let flags = crate::render_model::model_owner_bounds_flags(
                0,
                [bounds[0][0], bounds[0][1], bounds[0][2], 0.],
                [bounds[1][0], bounds[1][1], bounds[1][2], 0.],
            );
            let info = crate::render_model::prepare_model_caster_info(
                bounds,
                flags,
                entry.flags_18bc,
                0,
                surfaces.iter().any(|surface| surface.skin.is_some()),
                surfaces.iter().map(|_| (1, 1)),
            );
            let Some(sphere) = info.sphere else { continue };
            let Some(sort_distance) = crate::render_model::model_caster_sort_distance(
                info.flags,
                sphere,
                inverse_view,
                cull_distance,
            ) else {
                continue;
            };
            output.push(super::shadow_updates::RuntimeSurfaceCaster {
                bounds,
                sort_distance,
                camera_clip_mask: crate::render_model::transformed_aabb_clip_cull(
                    clip, bounds[0], bounds[1],
                )
                .output_byte,
                surfaces,
                // bevy_backend: runtime actor poses are not kept in the baked
                // WORLD atlas cache. This prevents stale poses/deleted actors;
                // both buckets otherwise use identical source draw programs.
                dynamic: true,
            });
        }
        Ok(())
    }
}

#[derive(Clone)]
struct Upload {
    surfaces: Vec<pipelines::Surface>,
    complete: Arc<AtomicBool>,
    error: Arc<pipelines::Failure>,
}
#[derive(Resource, Clone, Default, bevy::render::extract_resource::ExtractResource)]
struct Uploads(
    Arc<Vec<Upload>>,
    Arc<HashMap<EntityId, pipelines::Admission>>,
    Option<pipelines::Admission>,
);

/// Shared model draw admission, including the actual owned equipment/children.
/// This stores IDs/readiness only; each existing model owner retains its assets.
pub(super) fn register_pipelines(
    world: &mut World,
    id: EntityId,
    surfaces: Vec<pipelines::Surface>,
) -> Result<(), String> {
    let mut uploads = world.resource_mut::<Uploads>();
    if uploads.1.contains_key(&id) {
        return Err(format!("model pipelines already registered for {id:?}"));
    }
    let admission = pipelines::Admission::default();
    if surfaces.is_empty() {
        admission.complete.store(true, Ordering::Release);
    }
    Arc::make_mut(&mut uploads.0).push(Upload {
        surfaces,
        complete: admission.complete.clone(),
        error: admission.error.clone(),
    });
    Arc::make_mut(&mut uploads.1).insert(id, admission);
    Ok(())
}
pub(super) fn pipelines_ready(world: &World, id: EntityId) -> Result<bool, String> {
    let Some(admission) = world
        .get_resource::<Uploads>()
        .and_then(|uploads| uploads.1.get(&id))
    else {
        return Ok(false);
    };
    if let Some(error) = admission.error.message() {
        return Err(error);
    }
    Ok(admission.complete.load(Ordering::Acquire))
}
pub(super) fn pipelines_pending(world: &World) -> bool {
    world.get_resource::<Uploads>().is_some_and(|uploads| {
        uploads
            .1
            .values()
            .chain(uploads.2.iter())
            .any(|admission| !admission.complete.load(Ordering::Acquire))
    })
}
pub(super) fn pipelines_error(world: &World) -> Option<String> {
    let uploads = world.get_resource::<Uploads>()?;
    uploads
        .1
        .values()
        .chain(uploads.2.iter())
        .find_map(|admission| admission.error.message())
}
pub(super) fn release_pipelines(world: &mut World, id: EntityId) {
    let Some(mut uploads) = world.get_resource_mut::<Uploads>() else {
        return;
    };
    let Some(admission) = Arc::make_mut(&mut uploads.1).remove(&id) else {
        return;
    };
    Arc::make_mut(&mut uploads.0)
        .retain(|upload| !Arc::ptr_eq(&upload.complete, &admission.complete));
}
fn key(descriptor: &Arc<Descriptor>) -> usize {
    Arc::as_ptr(descriptor) as usize
}
pub(super) fn install(app: &mut App) {
    app.init_resource::<super::model_motion::ModelShaderData>();
    app.init_resource::<WorldModels>()
        .init_resource::<Uploads>()
        .add_plugins(bevy::render::extract_resource::ExtractResourcePlugin::<
            Uploads,
        >::default());
    if let Some(render) = app.get_sub_app_mut(bevy::render::RenderApp) {
        render.add_systems(
            bevy::render::Render,
            storage_bindings_ready
                .after(
                    bevy::render::render_asset::prepare_assets::<
                        bevy::render::storage::GpuShaderBuffer,
                    >,
                )
                .before(
                    bevy::render::erased_render_asset::prepare_erased_assets::<
                        MeshMaterial3d<super::ProbeMaterial>,
                    >,
                )
                .before(
                    bevy::render::erased_render_asset::prepare_erased_assets::<
                        MeshMaterial3d<super::DecalMaterial>,
                    >,
                ),
        );
        render.add_systems(
            bevy::render::Render,
            pipelines::acknowledge
                .run_if(pipelines::needed)
                .in_set(bevy::render::RenderSystems::PrepareBindGroups)
                .before(crate::rendering::bevy_backend::alpha_depth_scene::AlphaDepthPreparation),
        );
        render.init_resource::<pipelines::Pending>();
    }
}
// bevy_backend: storage replacement must precede dependent material binding.
// The two generic asset plugins otherwise have no dependency on each other.
fn storage_bindings_ready() {}
pub(super) fn initialize(world: &mut World) -> Result<(), String> {
    if let Some(owner) = world.get_resource::<WorldModels>() {
        if !owner.entries.is_empty()
            || !owner.retiring.is_empty()
            || !owner.retiring_resources.is_empty()
        {
            return Err("previous world models still own live/GPU generations".into());
        }
    }
    world.insert_resource(WorldModels::default());
    world.insert_resource(Uploads::default());
    register_placed_pipelines(world)?;
    Ok(())
}
pub(super) fn prewarm(world: &mut World, descriptor: Arc<Descriptor>) -> Result<(), String> {
    let mut owner = world
        .get_resource_mut::<WorldModels>()
        .ok_or("world model owner is absent")?;
    if owner.closing {
        return Err("world model acquisition is closed".into());
    }
    if let Some(prototype) = owner.prototypes.get(&key(&descriptor)) {
        return prototype.error.clone().map_or(Ok(()), Err);
    }
    owner.prototypes.insert(
        key(&descriptor),
        Prototype {
            descriptor: Arc::downgrade(&descriptor),
            model: None,
            uploaded: Arc::default(),
            pipeline_error: Arc::default(),
            error: None,
            owners: Default::default(),
            lease: Arc::new(()),
        },
    );
    super::runtime_materials::invalidate_world_models(world);
    Ok(())
}
pub(super) fn prewarm_for(
    world: &mut World,
    scope: Arc<str>,
    descriptor: Arc<Descriptor>,
) -> Result<(), String> {
    prewarm(world, descriptor.clone())?;
    world
        .resource_mut::<WorldModels>()
        .prototypes
        .get_mut(&key(&descriptor))
        .unwrap()
        .owners
        .insert(scope);
    Ok(())
}
pub(super) fn release_prewarm_for(
    world: &mut World,
    scope: &str,
    descriptor: &Arc<Descriptor>,
) -> Result<(), String> {
    if let Some(mut owner) = world.get_resource_mut::<WorldModels>() {
        if let Some(prototype) = owner.prototypes.get_mut(&key(descriptor)) {
            prototype.owners.remove(scope);
        }
    }
    prune(world);
    Ok(())
}
pub(super) fn prototype_ready(world: &World, descriptor: &Arc<Descriptor>) -> Result<bool, String> {
    let Some(prototype) = world
        .get_resource::<WorldModels>()
        .and_then(|owner| owner.prototypes.get(&key(descriptor)))
    else {
        return Ok(false);
    };
    if let Some(error) = &prototype.error {
        return Err(error.clone());
    }
    if let Some(error) = prototype.pipeline_error.message() {
        return Err(error);
    }
    Ok(prototype.model.is_some() && prototype.uploaded.load(Ordering::Acquire))
}
/// The normal entity constructor can already hold the canonical live owner.
/// Validate that generation directly instead of moving it back into World.
pub(super) fn request_with_live(
    world: &mut World,
    live: &LiveEntities,
    id: EntityId,
    descriptor: Arc<Descriptor>,
    frame: ReferenceFrame,
) -> Result<(), String> {
    if live.get(id).is_none() {
        return Err("world model request has no live managed generation".into());
    }
    request_validated(world, id, descriptor, frame)
}

fn request_validated(
    world: &mut World,
    id: EntityId,
    descriptor: Arc<Descriptor>,
    frame: ReferenceFrame,
) -> Result<(), String> {
    prewarm(world, descriptor.clone())?;
    let mut owner = world.resource_mut::<WorldModels>();
    if let Some(entry) = owner.entries.get(&id) {
        if Arc::ptr_eq(&entry.descriptor, &descriptor) {
            return Ok(());
        }
        return Err("world generation owns another model descriptor".into());
    }
    let scale = descriptor.placement.scale;
    let local_cast_shadows = descriptor.cast_shadows;
    let flags_18bc = (crate::render_model::INITIAL_MODEL_CONTEXT_FLAGS_18BC & !8)
        | (u8::from(descriptor.cast_shadows) << 3);
    owner.entries.insert(
        id,
        Entry {
            descriptor,
            flags_18bc,
            local_cast_shadows,
            frame,
            scale,
            visible: true,
            area: None,
            render: RenderState::default(),
        },
    );
    if let Some(mut contexts) =
        world.get_resource_mut::<super::projected_decals::ModelProjectionContexts>()
    {
        contexts.dirty(super::projected_decals::ModelKey::Actor(id));
    }
    advance(world)
}
///2679a0 ->87bcb0/873350 replaces only the actual render model. Source
///prototypes are prepared before the firing callback; old draws retain their
///exact handles/SH/skin leases through the normal submitted-work receipt.
pub(super) fn replace(
    world: &mut World,
    id: EntityId,
    descriptor: Arc<Descriptor>,
    frame: ReferenceFrame,
) -> Result<bool, String> {
    if world
        .get_resource::<LiveEntities>()
        .and_then(|live| live.get(id))
        .is_none()
    {
        return Err("model replacement entity generation stale".into());
    }
    if !prototype_ready(world, &descriptor)? {
        return Ok(false);
    }
    let mut owner = world
        .remove_resource::<WorldModels>()
        .ok_or("world model owner absent")?;
    let mut commands = super::setup_commands::SetupCommands::prepared(world);
    let result = (|| {
        let entry = owner
            .entries
            .get(&id)
            .ok_or("model replacement has no actual render owner")?;
        if Arc::ptr_eq(&entry.descriptor, &descriptor) {
            owner.entries.get_mut(&id).unwrap().frame = frame;
            owner.models.set_world_frame(id, frame)?;
            return Ok(true);
        }
        let visible = entry.visible;
        let scale = entry.scale;
        let casts = entry.flags_18bc & 8 != 0;
        let template = owner
            .prototypes
            .get(&key(&descriptor))
            .and_then(|prototype| prototype.model.clone())
            .ok_or("ready replacement template absent")?;
        let mut prepared = template.instantiate(&mut commands)?;
        prepared.assign_probe_slots(None, world, &mut commands)?;
        let old = owner
            .models
            .remove(id, &mut commands)
            .ok_or("replacement old draw generation absent")?;
        owner.retiring_resources.push(old);
        owner.models.publish_world(id, prepared, frame, visible)?;
        owner.models.set_shadow_casting(id, casts)?;
        for entity in owner.models.shadow_entities(id) {
            commands.queue(move |world: &mut World| {
                if let Ok(mut entity) = world.get_entity_mut(entity) {
                    if casts {
                        entity.remove::<bevy::light::NotShadowCaster>();
                    } else {
                        entity.insert(bevy::light::NotShadowCaster);
                    }
                }
            });
        }
        owner.models.set_world_scale(id, scale)?;
        let entry = owner.entries.get_mut(&id).unwrap();
        entry.descriptor = descriptor;
        entry.frame = frame;
        entry.area = None;
        entry.render = RenderState {
            hidden: !visible,
            current: false,
            previous: false,
        };
        //873350 copies18a0/18b0/depth/cast fields, not local projection rows
        //or1c2c/1c31 shader time. The fresh constructor owns their defaults.
        if let Some(mut contexts) =
            world.get_resource_mut::<super::projected_decals::ModelProjectionContexts>()
        {
            contexts.remove(super::model_motion::ModelKey::Actor(id));
            contexts.dirty(super::model_motion::ModelKey::Actor(id));
        }
        if let Some(mut data) = world.get_resource_mut::<super::model_motion::ModelShaderData>() {
            data.replace_model(super::model_motion::ModelKey::Actor(id));
        }
        Ok(true)
    })();
    if result.is_ok() {
        commands.publish(world);
    }
    world.insert_resource(owner);
    result
}
pub(super) fn update(
    world: &mut World,
    id: EntityId,
    frame: ReferenceFrame,
    visible: bool,
) -> Result<(), String> {
    let changed = self::frame(world, id)
        .is_none_or(|old| old.position != frame.position || old.basis != frame.basis);
    if changed {
        if let Some(mut contexts) =
            world.get_resource_mut::<super::projected_decals::ModelProjectionContexts>()
        {
            contexts.dirty(super::projected_decals::ModelKey::Actor(id));
        }
    }
    let mut owner = world
        .get_resource_mut::<WorldModels>()
        .ok_or("world model owner is absent")?;
    let entry = owner
        .entries
        .get_mut(&id)
        .ok_or("world model generation is absent")?;
    entry.frame = frame;
    entry.visible = visible;
    entry.render.hidden = !visible;
    if owner.models.has(id) {
        owner.models.set_world_frame(id, frame)?;
        owner.models.set_visible(id, visible)?;
    }
    Ok(())
}
pub(super) fn set_visible(world: &mut World, id: EntityId, visible: bool) -> Result<bool, String> {
    let Some(frame) = self::frame(world, id) else {
        return Ok(false);
    };
    update(world, id, frame, visible)?;
    Ok(true)
}
///873340's wrapper and87e0a0's actual model flags remain per generation;
///the immutable descriptor supplies only the constructor's local default.
pub(super) fn shadow_state(world: &World, id: EntityId) -> Option<(bool, u8)> {
    let entry = world.get_resource::<WorldModels>()?.entries.get(&id)?;
    Some((entry.local_cast_shadows, entry.flags_18bc))
}
pub(super) fn set_local_shadow_casting(world: &mut World, id: EntityId, value: bool) -> bool {
    let Some(mut owner) = world.get_resource_mut::<WorldModels>() else {
        return false;
    };
    let Some(entry) = owner.entries.get_mut(&id) else {
        return false;
    };
    entry.local_cast_shadows = value;
    true
}
pub(super) fn publish_shadow_state(
    world: &mut World,
    id: EntityId,
    resolved: crate::render_model::InheritedModelDepthState,
) -> Result<Option<bool>, String> {
    let Some(mut owner) = world.get_resource_mut::<WorldModels>() else {
        return Ok(None);
    };
    let Some(entry) = owner.entries.get_mut(&id) else {
        return Ok(None);
    };
    let before = entry.flags_18bc;
    let mut depth = 0.;
    crate::render_model::publish_model_depth_state(&mut entry.flags_18bc, &mut depth, resolved);
    let casts = entry.flags_18bc & 8 != 0;
    let changed = (before ^ entry.flags_18bc) & 8 != 0;
    let entities = if owner.models.has(id) {
        owner.models.set_shadow_casting(id, casts)?;
        if changed {
            owner.models.shadow_entities(id)
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };
    for entity in entities {
        if let Ok(mut entity) = world.get_entity_mut(entity) {
            if casts {
                entity.remove::<bevy::light::NotShadowCaster>();
            } else {
                entity.insert(bevy::light::NotShadowCaster);
            }
        }
    }
    Ok(Some(changed))
}
pub(super) fn set_scale(world: &mut World, id: EntityId, scale: [f32; 3]) -> Result<(), String> {
    if let Some(mut contexts) =
        world.get_resource_mut::<super::projected_decals::ModelProjectionContexts>()
    {
        contexts.dirty(super::projected_decals::ModelKey::Actor(id));
    }
    let mut owner = world
        .get_resource_mut::<WorldModels>()
        .ok_or("world model owner is absent")?;
    owner
        .entries
        .get_mut(&id)
        .ok_or("world model generation is absent")?
        .scale = scale;
    if owner.models.has(id) {
        owner.models.set_world_scale(id, scale)?;
    }
    Ok(())
}
pub(super) fn render_state(world: &World, id: EntityId) -> Option<RenderState> {
    let owner = world.get_resource::<WorldModels>()?;
    owner
        .models
        .has(id)
        .then(|| owner.entries.get(&id).map(|entry| entry.render))
        .flatten()
}
/// Actual renderer model resource and current entity scale for tag-property
///selection (784e30/879890). No rig lookup, conversion or tag alias fallback.
pub(super) fn descriptor(world: &World, id: EntityId) -> Option<Arc<Descriptor>> {
    Some(
        world
            .get_resource::<WorldModels>()?
            .entries
            .get(&id)?
            .descriptor
            .clone(),
    )
}
pub(super) fn tag_model<'w>(
    world: &'w World,
    live: &LiveEntities,
    id: EntityId,
) -> Result<Option<(&'w str, [f32; 3])>, String> {
    let (name, _) = live.get(id).ok_or("tag model entity generation stale")?;
    if let Some(entry) = world
        .get_resource::<WorldModels>()
        .and_then(|owner| owner.entries.get(&id))
    {
        return Ok(Some((
            entry.descriptor.placement.resource_path.as_str(),
            entry.scale,
        )));
    }
    let Some(placements) = world.get_resource::<super::RenderSourcePlacements>() else {
        return Ok(None);
    };
    let mut matches = placements
        .0
        .iter()
        .filter(|placement| placement.id.eq_ignore_ascii_case(name));
    let Some(placement) = matches.next() else {
        return Ok(None);
    };
    if matches.any(|other| {
        other.resource_path != placement.resource_path || other.scale != placement.scale
    }) {
        return Err("entity has multiple incompatible current tag model sources".into());
    }
    Ok(Some((placement.resource_path.as_str(), placement.scale)))
}
pub(super) fn frame(world: &World, id: EntityId) -> Option<ReferenceFrame> {
    world
        .get_resource::<WorldModels>()?
        .entries
        .get(&id)
        .map(|entry| entry.frame)
}
pub(super) fn bounds(world: &World, id: EntityId) -> Option<[[f32; 3]; 2]> {
    let entry = world.get_resource::<WorldModels>()?.entries.get(&id)?;
    Some(crate::render_model::transformed_bounds(
        entry.descriptor.geometry.bounds(),
        entry.frame.position,
        entry.frame.basis,
        entry.scale,
    ))
}
///878230/738bf0 query actual render-model world bounds independently of
///camera visibility. Placed resources use their existing authored model bounds
///and current placement transform, including physics/animation publication.
pub(super) fn entity_bounds(
    world: &World,
    live: &LiveEntities,
    id: EntityId,
) -> Result<Option<[[f32; 3]; 2]>, String> {
    if let Some(bounds) = self::bounds(world, id) {
        return Ok(Some(bounds));
    }
    let placements = world
        .get_resource::<super::RenderSourcePlacements>()
        .ok_or("entity bounds require the canonical placed model owner")?;
    entity_bounds_from_parts(
        live,
        id,
        None,
        world.get_resource::<super::shadow_updates::ModelShadowSources>(),
        placements,
    )
}
///Same8780d0 owner when a gameplay/UI caller already borrows its actual parts.
pub(super) fn entity_bounds_from_parts(
    live: &LiveEntities,
    id: EntityId,
    runtime: Option<&WorldModels>,
    sources: Option<&super::shadow_updates::ModelShadowSources>,
    placements: &super::RenderSourcePlacements,
) -> Result<Option<[[f32; 3]; 2]>, String> {
    if let Some(bounds) = runtime.and_then(|owner| owner.interaction_bounds(id)) {
        return Ok(Some(bounds));
    }
    let (name, _) = live.get(id).ok_or("entity bounds generation is stale")?;
    let Some(models) = sources else {
        if !placements
            .0
            .iter()
            .any(|placement| placement.id.eq_ignore_ascii_case(name))
        {
            return Ok(None); // Actual source entity has no authored render model.
        }
        return Err("entity bounds require prepared model resource bounds".into());
    };
    // Confirmed moving-workload optimization: the entity's placements and
    // model sources are found through a
    // name index instead of case-insensitive scans of every placement and
    // every source on each call (the Heart queries many entities per frame).
    let Some(matching) = with_bounds_index(placements, models, |index| {
        index.get(name.to_ascii_lowercase().as_str()).cloned()
    }) else {
        return Ok(None); // Actual source entity has no authored render model.
    };
    let mut merged = None::<[[f32; 3]; 2]>;
    for source in matching.iter().map(|&index| &models.0[index]) {
        let Some(placement) = placements.0.get(source.placement) else {
            continue;
        };
        let bounds = crate::render_model::transformed_bounds(
            source.local_bounds,
            placement.position,
            placement.rotation,
            placement.scale,
        );
        if let Some(current) = &mut merged {
            for axis in 0..3 {
                current[0][axis] = current[0][axis].min(bounds[0][axis]);
                current[1][axis] = current[1][axis].max(bounds[1][axis]);
            }
        } else {
            merged = Some(bounds);
        }
    }
    // A placement declaration can exist without a published render model.
    // 8780d0 tests the model pointer and uses the actual actor origin when null.
    Ok(merged)
}

/// Lower-cased placement name -> indices (ascending) of the model sources whose
/// placement has that name. A name with placements but no source maps to an
/// empty list. Rebuilt when either table's storage or length changes.
type BoundsIndex = hashbrown::HashMap<Box<str>, std::sync::Arc<[usize]>>;
fn with_bounds_index<R>(
    placements: &super::RenderSourcePlacements,
    sources: &super::shadow_updates::ModelShadowSources,
    read: impl FnOnce(&BoundsIndex) -> R,
) -> R {
    static INDEX: std::sync::Mutex<Option<((usize, usize, usize, usize), BoundsIndex)>> =
        std::sync::Mutex::new(None);
    let key = (
        placements.0.as_ptr() as usize,
        placements.0.len(),
        sources.0.as_ptr() as usize,
        sources.0.len(),
    );
    let mut cached = INDEX
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if cached.as_ref().is_none_or(|(old, _)| *old != key) {
        let mut lists: hashbrown::HashMap<Box<str>, Vec<usize>> = hashbrown::HashMap::new();
        for placement in &placements.0 {
            lists
                .entry(placement.id.to_ascii_lowercase().into_boxed_str())
                .or_default();
        }
        for (index, source) in sources.0.iter().enumerate() {
            if let Some(placement) = placements.0.get(source.placement) {
                lists
                    .entry(placement.id.to_ascii_lowercase().into_boxed_str())
                    .or_default()
                    .push(index);
            }
        }
        let index = lists
            .into_iter()
            .map(|(name, list)| (name, list.into()))
            .collect();
        *cached = Some((key, index));
    }
    read(&cached.as_ref().unwrap().1)
}

pub(super) fn requested(world: &World) -> Vec<Request> {
    world
        .get_resource::<WorldModels>()
        .map_or_else(Vec::new, |owner| {
            owner
                .prototypes
                .iter()
                .filter(|(_, prototype)| prototype.model.is_none() && prototype.error.is_none())
                .filter_map(|(&key, prototype)| {
                    prototype
                        .descriptor
                        .upgrade()
                        .map(|descriptor| Request { key, descriptor })
                })
                .collect()
        })
}
pub(super) fn validate(world: &World, prepared: &Prepared) -> Result<(), String> {
    let prototype = world
        .get_resource::<WorldModels>()
        .and_then(|owner| owner.prototypes.get(&prepared.key))
        .ok_or("world model prototype retired during preparation")?;
    if !prototype
        .descriptor
        .ptr_eq(&Arc::downgrade(prepared.model.descriptor()))
    {
        return Err("world model prototype generation changed".into());
    }
    Ok(())
}
pub(super) fn publish(world: &mut World, mut prepared: Prepared) -> Result<(), String> {
    validate(world, &prepared)?;
    let surfaces = prepared
        .model
        .pipeline_surfaces()
        .into_iter()
        .map(|(mesh, material, skinned)| pipelines::Surface {
            mesh,
            material,
            skinned,
            cpu_skin: false,
            alpha: None,
        })
        .collect();
    let meshes = prepared.model.receiver_meshes();
    let lease = Arc::downgrade(&world.resource::<WorldModels>().prototypes[&prepared.key].lease);
    super::projected_decals::register_model_layouts(world, &meshes, lease);
    let mut owner = world.resource_mut::<WorldModels>();
    let prototype = owner.prototypes.get_mut(&prepared.key).unwrap();
    let complete = prototype.uploaded.clone();
    let error = prototype.pipeline_error.clone();
    prepared.model.retain_lease(prototype.lease.clone());
    prototype.model = Some(Arc::new(prepared.model));
    Arc::make_mut(&mut world.resource_mut::<Uploads>().0).push(Upload {
        surfaces,
        complete,
        error,
    });
    Ok(())
}
pub(super) fn add_leases(
    world: &World,
    keys: impl Iterator<Item = usize>,
    leases: &mut Vec<Weak<()>>,
) {
    let Some(owner) = world.get_resource::<WorldModels>() else {
        return;
    };
    for key in keys {
        if let Some(prototype) = owner.prototypes.get(&key) {
            if !leases
                .iter()
                .any(|lease| lease.ptr_eq(&Arc::downgrade(&prototype.lease)))
            {
                leases.push(Arc::downgrade(&prototype.lease));
            }
        }
    }
}
pub(super) fn failed(world: &mut World, error: &str) {
    if let Some(mut owner) = world.get_resource_mut::<WorldModels>() {
        for prototype in owner
            .prototypes
            .values_mut()
            .filter(|prototype| prototype.model.is_none())
        {
            prototype.error = Some(error.to_owned());
        }
    }
}
pub(super) fn advance_after_materials(world: &mut World) {
    let pending = world
        .get_resource::<WorldModels>()
        .is_some_and(WorldModels::admission_pending);
    if !pending {
        return;
    }
    if let Err(error) = advance(world) {
        error!("World model admission failed: {error}");
        crate::platform::client_diagnostics::record(&format!(
            "World model admission failed: {error}"
        ));
        world.write_message(AppExit::error());
    }
    prune(world);
}
impl WorldModels {
    fn admission_pending(&self) -> bool {
        self.entries.iter().any(|(&id, _)| !self.models.has(id))
            || self
                .retiring_resources
                .iter()
                .any(|receipt| !receipt.complete())
            || self
                .prototypes
                .values()
                .any(|prototype| prototype.owners.is_empty())
    }
}
pub(super) fn advance(world: &mut World) -> Result<(), String> {
    let Some(mut owner) = world.remove_resource::<WorldModels>() else {
        return Ok(());
    };
    let mut commands = super::setup_commands::SetupCommands::prepared(world);
    let result = (|| {
        let WorldModels {
            entries,
            models,
            prototypes,
            ..
        } = &mut owner;
        for (&id, entry) in entries {
            if models.has(id) {
                continue;
            }
            let Some(prototype) = prototypes
                .get(&key(&entry.descriptor))
                .filter(|prototype| prototype.uploaded.load(Ordering::Acquire))
            else {
                continue;
            };
            let Some(template) = &prototype.model else {
                continue;
            };
            let mut prepared = template.instantiate(&mut commands)?;
            prepared.assign_probe_slots(None, world, &mut commands)?;
            models.publish_world(id, prepared, entry.frame, entry.visible)?;
            let casts = entry.flags_18bc & 8 != 0;
            models.set_shadow_casting(id, casts)?;
            for entity in models.shadow_entities(id) {
                commands.queue(move |world: &mut World| {
                    if let Ok(mut entity) = world.get_entity_mut(entity) {
                        if casts {
                            entity.remove::<bevy::light::NotShadowCaster>();
                        } else {
                            entity.insert(bevy::light::NotShadowCaster);
                        }
                    }
                });
            }
            models.set_world_scale(id, entry.scale)?;
        }
        Ok(())
    })();
    commands.publish(world);
    world.insert_resource(owner);
    result
}
pub(super) fn remove(world: &mut World, id: EntityId) -> Result<(), String> {
    super::flash_surface_movie::retire_model(world, id)?;
    if let Some(mut contexts) =
        world.get_resource_mut::<super::projected_decals::ModelProjectionContexts>()
    {
        contexts.retire(super::projected_decals::ModelKey::Actor(id));
    }
    if let Some(mut data) = world.get_resource_mut::<super::model_motion::ModelShaderData>() {
        data.remove(super::model_motion::ModelKey::Actor(id));
    }
    let Some(mut owner) = world.remove_resource::<WorldModels>() else {
        return Ok(());
    };
    let mut commands = super::setup_commands::SetupCommands::prepared(world);
    if let Some(receipt) = owner.models.remove(id, &mut commands) {
        owner.retiring.insert(id, receipt);
    }
    owner.entries.remove(&id);
    commands.publish(world);
    world.insert_resource(owner);
    Ok(())
}
/// Retire an actual dynamic or map-placed renderer generation. Placed source
/// geometry remains owned by the map's scene registry; only the actor's draw
/// entities disappear, and the queue receipt gates deletion of its managed ID.
pub(super) fn remove_entity(
    world: &mut World,
    live: &LiveEntities,
    id: EntityId,
) -> Result<(), String> {
    if world
        .get_resource::<WorldModels>()
        .is_some_and(|owner| owner.entries.contains_key(&id))
    {
        return remove(world, id);
    }
    if world
        .get_resource::<WorldModels>()
        .is_some_and(|owner| owner.retiring.contains_key(&id))
    {
        return Ok(());
    }
    super::flash_surface_movie::retire_model(world, id)?;
    let (name, _) = live
        .get(id)
        .ok_or("render retirement targeted a stale entity generation")?;
    let name = name.to_owned();
    super::model_motion::set_entity_visible(world, live, id, false)?;
    let placements = world
        .resource::<super::RenderSourcePlacements>()
        .0
        .iter()
        .enumerate()
        .filter_map(|(index, placement)| placement.id.eq_ignore_ascii_case(&name).then_some(index))
        .collect::<Vec<_>>();
    if let Some(mut contexts) =
        world.get_resource_mut::<super::projected_decals::ModelProjectionContexts>()
    {
        for &placement in &placements {
            contexts.retire(super::projected_decals::ModelKey::Placed(placement));
        }
    }
    if let Some(mut data) = world.get_resource_mut::<super::model_motion::ModelShaderData>() {
        for &placement in &placements {
            data.remove(super::model_motion::ModelKey::Placed(placement));
        }
    }
    let mut entities = Vec::new();
    let mut handles = Vec::new();
    for instance in &mut world.resource_mut::<super::SceneRenderQueue>().instances {
        let Some(source) = instance.source else {
            continue;
        };
        let placement = match source.surface {
            super::RenderModelSurface::Bmodel { placement, .. }
            | super::RenderModelSurface::Bmd6 { placement, .. } => placement,
            _ => continue,
        };
        if !placements.contains(&placement) {
            continue;
        }
        if let Some(entity) = instance.entity.take() {
            entities.push(entity);
            handles.push((instance.mesh.clone(), instance.material.clone()));
        }
    }
    for entity in entities {
        if world.entities().contains(entity) {
            world.despawn(entity);
        }
    }
    if !handles.is_empty() {
        world
            .resource_mut::<WorldModels>()
            .retiring
            .insert(id, RetiredModel::new(handles));
    }
    Ok(())
}
pub(super) fn retired_entity(world: &mut World, id: EntityId) -> bool {
    retired(world, id)
}
pub(super) fn retired(world: &mut World, id: EntityId) -> bool {
    let Some(mut owner) = world.get_resource_mut::<WorldModels>() else {
        return true;
    };
    if owner.entries.contains_key(&id)
        || owner
            .retiring
            .get(&id)
            .is_some_and(|receipt| !receipt.complete())
    {
        return false;
    }
    let changed = owner.retiring.remove(&id).is_some();
    if changed {
        super::runtime_materials::invalidate_world_models(world);
    }
    true
}
pub(super) fn retirement_receipts(owner: &WorldModels) -> impl Iterator<Item = RetiredModel> + '_ {
    owner
        .retiring
        .values()
        .chain(owner.retiring_resources.iter())
        .cloned()
}

pub(super) fn acknowledge_without_render(world: &mut World) {
    let Some(owner) = world.get_resource::<WorldModels>() else {
        return;
    };
    for receipt in owner.retiring.values() {
        receipt.complete_without_render();
    }
    for receipt in &owner.retiring_resources {
        receipt.complete_without_render();
    }
}
pub(super) fn prune(world: &mut World) {
    let Some(mut owner) = world.remove_resource::<WorldModels>() else {
        return;
    };
    let before = owner.retiring_resources.len();
    owner
        .retiring_resources
        .retain(|receipt| !receipt.complete());
    let mut changed = before != owner.retiring_resources.len();
    let dead = owner
        .prototypes
        .iter()
        .filter_map(|(&key, prototype)| {
            (prototype.owners.is_empty()
                && !owner
                    .entries
                    .values()
                    .any(|entry| self::key(&entry.descriptor) == key))
            .then_some(key)
        })
        .collect::<Vec<_>>();
    for key in dead {
        if let Some(prototype) = owner.prototypes.remove(&key) {
            Arc::make_mut(&mut world.resource_mut::<Uploads>().0)
                .retain(|upload| !Arc::ptr_eq(&upload.complete, &prototype.uploaded));
            if let Some(model) = prototype.model {
                owner.retiring_resources.push(RetiredModel::new(model));
            }
            changed = true;
        }
    }
    world.insert_resource(owner);
    super::projected_decals::prune_model_layouts(world);
    if changed {
        super::runtime_materials::invalidate_world_models(world);
    }
}
pub(super) fn shutdown(world: &mut World) -> Result<bool, String> {
    let Some(mut owner) = world.get_resource_mut::<WorldModels>() else {
        return Ok(true);
    };
    owner.closing = true;
    let ids = owner.entries.keys().copied().collect::<Vec<_>>();
    for id in ids {
        remove(world, id)?;
    }
    let mut owner = world.resource_mut::<WorldModels>();
    let prototypes = std::mem::take(&mut owner.prototypes);
    for (_, prototype) in prototypes {
        if let Some(model) = prototype.model {
            owner.retiring_resources.push(RetiredModel::new(model));
        }
    }
    owner.retiring.retain(|_, receipt| !receipt.complete());
    owner
        .retiring_resources
        .retain(|receipt| !receipt.complete());
    let done = owner.retiring.is_empty() && owner.retiring_resources.is_empty();
    world.resource_mut::<Uploads>().0 = Arc::default();
    world.resource_mut::<Uploads>().1 = Arc::default();
    world.resource_mut::<Uploads>().2 = None;
    super::runtime_materials::invalidate_world_models(world);
    Ok(done)
}
pub(super) fn publish_poses(
    mut owner: ResMut<WorldModels>,
    queue: Option<Res<super::SceneRenderQueue>>,
    mut exit: MessageWriter<AppExit>,
    world_poses: Option<Res<super::physics_scene::PhysicsScene>>,
    live: Option<Res<LiveEntities>>,
    mut projections: Option<ResMut<super::projected_decals::ModelProjectionContexts>>,
    mut shadow_bounds: ResMut<WorldModelShadowBounds>,
) {
    shadow_bounds.0.clear();
    if owner.entries.is_empty() && owner.models.is_empty() {
        return;
    }
    let state = queue
        .as_ref()
        .and_then(|queue| queue.shadow_ordinary_query.as_ref())
        .and_then(|query| query.state.as_ref());
    let query = state
        .map(crate::visibility::tome::RenderAabbQuery::from_state)
        .transpose();
    let result = (|| -> Result<(), String> {
        let query = query?;
        let WorldModels {
            entries, models, ..
        } = &mut *owner;
        for (&id, entry) in entries {
            if !models.has(id) {
                continue;
            }
            //7545a0/753c10 publish the same bound reference actor before its
            //render wrapper is queried. Model producers need not manually
            //repeat that publication (e.g. a bound component-less idEntity).
            //Keep requested visibility and the existing depth/clock owner.
            if let (Some(scene), Some(live)) = (world_poses.as_deref(), live.as_deref()) {
                if live.get(id).is_some() {
                    if let Some(frame) = scene.entity_frame(live, id)? {
                        if entry.frame.position != frame.position
                            || entry.frame.basis != frame.basis
                        {
                            entry.frame = frame;
                            models.set_world_frame(id, frame)?;
                            if let Some(projections) = projections.as_deref_mut() {
                                projections.dirty(super::projected_decals::ModelKey::Actor(id));
                            }
                        }
                    }
                }
            }
            let mut visible = entry.visible;
            // 878c60's actor Hidden bit excludes these models from the view.
            // Keep their pose current for physics, attachment and Show callbacks.
            if !visible {
                entry.area = None;
            } else if let (Some(query), Some(state)) = (query.as_ref(), state) {
                let descriptor = &entry.descriptor;
                let bounds = crate::render_model::transformed_bounds(
                    descriptor.geometry.bounds(),
                    entry.frame.position,
                    entry.frame.basis,
                    entry.scale,
                );
                let mut input = super::initial_placed_model_query(
                    &descriptor.placement,
                    descriptor.geometry.bounds(),
                )
                .ok_or("world model has no prepared bounds query")?;
                input.bounds = bounds;
                input.region = crate::render_model::range_region(
                    bounds,
                    descriptor
                        .placement
                        .max_visible_range
                        .unwrap_or(crate::render_model::INITIAL_MODEL_MAX_VISIBLE_RANGE),
                );
                //31ad30/31c710 use actual render pixels, not the descriptor's
                //normalized 64-unit tile (which still clips the spatial grid).
                let pixels = queue
                    .as_ref()
                    .map_or(0, |queue| queue.texture_viewport_pixels);
                entry.area = crate::render_model::model_visible_area_pixels(
                    query,
                    state.camera_point,
                    pixels,
                    input,
                )?;
                visible &= entry.area.is_some();
            }
            models.set_visible(id, visible)?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        error!("World model visibility publication failed: {error}");
        exit.write(AppExit::error());
        return;
    }
    // The shadow CPU frame reads only these entry bounds; publishing them here
    // lets render-pose publication below run beside shadow preparation.
    shadow_bounds.0.extend(owner.shadow_bounds());
}

/// Bounds of visible shadow-casting world models after this frame's entry
/// publication (`publish_poses`), read by the parallel shadow CPU frame.
#[derive(Resource, Default)]
pub(super) struct WorldModelShadowBounds(pub(super) Vec<[[f32; 3]; 2]>);

/// Render-pose publication of the world models whose frames and visibility
/// `publish_poses` set this frame. It writes only the live render models.
pub(super) fn publish_render_poses(
    mut owner: ResMut<WorldModels>,
    scene: Option<Res<super::SceneData>>,
    mut visibility: Query<&mut Visibility>,
    mut transforms: Query<
        (&mut Transform, &mut GlobalTransform),
        (With<Mesh3d>, Without<Camera3d>),
    >,
    mut lighting: Option<ResMut<super::model_motion::ModelProbeLighting>>,
    mut patches: ResMut<crate::rendering::bevy_backend::shader_buffer_patches::ShaderBufferPatches>,
    mut buffers: ResMut<Assets<super::ShaderBuffer>>,
    mut commands: Commands,
    mut inverse: ResMut<Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>>,
    mut joints: Query<&mut GlobalTransform, Without<Mesh3d>>,
    clock: Option<Res<crate::gameplay::game_clock_runtime::ClockRuntime>>,
    world_poses: Option<Res<super::physics_scene::PhysicsScene>>,
    mut model_bounds: Query<&mut bevy::camera::primitives::Aabb, With<Mesh3d>>,
) {
    if owner.entries.is_empty() && owner.models.is_empty() {
        return;
    }
    if let Err(error) = owner.models.update(
        &[],
        &mut visibility,
        &mut transforms,
        scene
            .as_ref()
            .and_then(|scene| scene.environment_probes.as_deref()),
        lighting.as_deref_mut(),
        &mut patches,
        &mut buffers,
        &mut commands,
        &mut inverse,
        &mut joints,
        None,
        clock.as_deref(),
        world_poses.as_deref(),
    ) {
        error!("World model pose publication failed: {error}");
        crate::platform::client_diagnostics::record(&format!(
            "World model pose publication failed: {error}"
        ));
        commands.write_message(AppExit::error());
    }
    owner
        .models
        .publish_animated_bounds(&mut model_bounds, &mut commands);
}
pub(super) fn observe_visibility(mut owner: ResMut<WorldModels>, views: Query<&ViewVisibility>) {
    let WorldModels {
        models, entries, ..
    } = &mut *owner;
    for (id, entry) in entries {
        entry.render.previous = entry.render.current;
        entry.render.current = models.view_visible(*id, &views);
        entry.render.hidden = !entry.visible;
    }
}

///bevy_backend: capture only the already-created level source identities.
///Existing common/map base-image phases own residency; this requests NO
///resource/media/texture/model and creates NO managed or visible entity.
fn register_placed_pipelines(world: &mut World) -> Result<(), String> {
    let queue = world
        .get_resource::<super::SceneRenderQueue>()
        .ok_or("placed pipeline source roster absent")?;
    let alpha = world
        .get_resource::<super::material_loading::alpha::AlphaDepthMaterials>()
        .ok_or("placed Alpha material source owner absent")?;
    let placements = world
        .get_resource::<super::RenderSourcePlacements>()
        .ok_or("placed pipeline source placements absent")?;
    let deformed = super::skin_publication::deformed_placements(
        world.get_resource::<super::machinery::AmbientMachinery>(),
        world.get_resource::<super::interactions::Interactions>(),
        &placements.0,
    );
    let mut seen = hashbrown::HashSet::new();
    let mut surfaces = Vec::new();
    let mut exclusions = hashbrown::HashSet::new();
    //Transient roster-build interning only: the selected source metadata
    //depends on material/route, not on each mesh using that material.
    let mut alpha_inputs = hashbrown::HashMap::new();
    for instance in &queue.instances {
        let material = match &instance.material {
            super::MaterialHandle::Probe(handle) => handle.id().untyped(),
            super::MaterialHandle::Decal(handle) => handle.id().untyped(),
            _ => continue,
        };
        let bank = match instance.source.map(|source| source.surface) {
            Some(super::RenderModelSurface::World { .. }) => 2u8,
            Some(super::RenderModelSurface::Bmodel { .. }) => 0,
            Some(super::RenderModelSurface::Bmd6 {
                skin_influences: 0, ..
            }) => 0,
            Some(super::RenderModelSurface::Bmd6 { .. })
                if alpha
                    .0
                    .get(&instance.material)
                    .is_some_and(|routes| routes[0] == routes[1]) =>
            {
                0
            }
            //3/255 are local unresolved-source discriminators, NOT native
            //bank choices. They can never produce an admitted descriptor.
            Some(super::RenderModelSurface::Bmd6 { .. }) => 3,
            None => {
                exclusions.insert(
                    "placed source association absent; MAIN/prepass retained, Alpha unadmitted"
                        .to_owned(),
                );
                255
            }
        };
        let cpu_skin = instance.source.is_some_and(|source| {
            matches!(source.surface,
            super::RenderModelSurface::Bmd6{placement,skin_influences,..}
                if skin_influences!=0&&deformed.contains(&placement))
        });
        if !seen.insert((instance.mesh.id(), material, bank, cpu_skin)) {
            continue;
        }
        let route = alpha_inputs
            .entry((material, bank))
            .or_insert_with(|| {
                let route = alpha
                    .0
                    .get(&instance.material)
                    .map(|routes| super::alpha_depth_pass::surface_for(instance, routes));
                match route {
                    Some(surface) if surface.depth.is_err() || surface.lit.is_err() => {
                        if let Err(error) = &surface.depth {
                            exclusions.insert(error.clone());
                        }
                        if let Err(error) = &surface.lit {
                            exclusions.insert(error.clone());
                        }
                        None //Explicitly UNADMITTED Alpha metadata, never empty-success.
                    }
                    surface => surface.map(Arc::new),
                }
            })
            .clone();
        //Placed draw construction has no SkinnedMesh/PreviousSkin marker;
        //its actual retained vertex layout owns direct source skin inputs.
        surfaces.push(pipelines::Surface {
            mesh: instance.mesh.id(),
            material,
            skinned: false,
            cpu_skin,
            alpha: route,
        });
    }
    let mut particle_surfaces = world.query::<(
        &Mesh3d,
        &MeshMaterial3d<super::ProbeMaterial>,
        &super::particle_surface::ParticleSurfaceAlpha,
    )>();
    for (mesh, material, alpha) in particle_surfaces.iter(world) {
        if alpha.0.depth.is_err() || alpha.0.lit.is_err() {
            continue;
        }
        surfaces.push(pipelines::Surface {
            mesh: mesh.0.id(),
            material: material.0.id().untyped(),
            skinned: false,
            cpu_skin: false,
            alpha: Some(alpha.0.clone()),
        });
    }
    drop(alpha_inputs); //Only enrolled Arc leases survive, no second cache.
    for error in exclusions {
        bevy::log::warn!("Placed program admission: Alpha/source coverage excluded: {error}");
    }
    let admission = pipelines::Admission::default();
    if surfaces.is_empty() {
        admission.complete.store(true, Ordering::Release);
    }
    let mut uploads = world.resource_mut::<Uploads>();
    Arc::make_mut(&mut uploads.0).push(Upload {
        surfaces,
        complete: admission.complete.clone(),
        error: admission.error.clone(),
    });
    uploads.2 = Some(admission);
    Ok(())
}
