//! Game-thread ownership of the native parallel prepare/receiver/gather sequence.
//! Rendering consumes these masks, never the color-visible instance list.
use bevy::prelude::*;

use super::{
    camera_projection, coarse_depth, frame_profile, game_clock, game_clock_runtime,
    game_pose_from_view_transform, material_option_overrides, placed_direction, render_model,
    render_program, render_shadow, screen_shadow_pass, screen_shadow_pipeline, shader_cache,
    shadow_pass, shadow_pipeline, shadow_receiver, shadow_sampling, tome, view_distance_scale,
    view_to_game, Arc, Extent3d, ParallelShadowOwner, ProgramCacheSource, Projection,
    RenderModelSurface, RenderSourcePlacements, SceneData, SceneRenderQueue, ShaderBuffer,
    ShadowCasterWorld, ShadowMaterials, ShadowModelBoundsSources, TomeWorld, VegetationMeshInputs,
    ViewSettings, WorldShadowMeshSources,
};
mod query_cache;

use tome::shadow_caster::{
    CasterDirection, GlobalShadowCasterInput, GlobalShadowCasterScratch, ReceiverDepthProjection,
    ShadowDistanceDescriptor, ShadowFrustumQuery, ShadowInstanceMasks, ShadowObjectDistanceQuery,
    ShadowReceiverState,
};

#[derive(Resource, Default)]
pub(super) struct ModelShadowSources(pub(super) Vec<ModelShadowSource>);

pub(super) struct ModelShadowSource {
    pub placement: usize,
    /// Resource-space bounds retained for physics pose publication.
    pub local_bounds: [[f32; 3]; 2],
    pub bounds: [[f32; 3]; 2],
    pub skinned: bool,
    pub surfaces: Vec<(usize, i32, Result<u8, String>)>,
    pub instances: std::ops::Range<usize>,
    pub flags_1c30: u8,
    pub flags_18bc: u8,
    pub flags_18bd: u8,
    pub skinning: Option<Result<Arc<RestSkinning>, String>>,
}

pub(super) struct RestSkinning {
    pub palette: Handle<ShaderBuffer>,
    pub matrices: Vec<[[f32; 4]; 3]>,
}

#[derive(Clone)]
pub(super) struct ModelShadowCaster {
    pub source: usize,
    pub instances: Vec<usize>,
    pub sort_distance: f32,
    pub camera_clip_mask: u8,
    pub dynamic: bool,
}

/// A runtime renderer surface: FX instances or an actual world actor. Shared
/// mesh/material handles use the same ordinary source shadow programs.
#[derive(Clone, PartialEq)]
pub(super) struct RuntimeShadowSurface {
    pub mesh: Handle<Mesh>,
    pub material: super::MaterialHandle,
    pub models: Vec<[[f32; 4]; 4]>,
    /// Game-space bounds of each instance, for the per-instance cull.
    pub bounds: Vec<[[f32; 3]; 2]>,
    pub skin: Option<RuntimeSurfaceSkin>,
    pub clock: Option<(u8, f32)>,
}

#[derive(Clone, PartialEq)]
pub(super) struct RuntimeSurfaceSkin {
    pub palette: Handle<ShaderBuffer>,
    pub matrix_offset: u32,
    pub influences: u8,
    /// Host color/shadow palette includes the world frame; preserve its source
    /// model transform separately for native MVP winding/raster selection.
    pub raster_model: [[f32; 4]; 4],
}

/// A particle system as the model caster it is: each FX system is a render
/// model (1401fcaa0 initializes it, 201480 publishes its bounds and caster
/// record with the model rule). The base constructor (140233e50 via the
/// model owner constructor) leaves +0x18bc = 8, +0x18bd bit3 clear and
/// +0x1c30 = 1; no FX path sets the dynamic-caster bit, so systems are
/// static-bucket model casters. The eotw stink-bug capture shows the bug's
/// surface in the parallel cascades (8287, 12954, 32193) and the
/// local-light atlas (20259-27780).
#[derive(Clone)]
pub(super) struct RuntimeSurfaceCaster {
    pub bounds: [[f32; 3]; 2],
    pub sort_distance: f32,
    /// The system bounds' camera clip byte, as model casters publish it.
    pub camera_clip_mask: u8,
    pub surfaces: Vec<RuntimeShadowSurface>,
    pub dynamic: bool,
}

/// Local-light caster lists address particle systems above the model
/// source range: entry `usize::MAX - index` is system `index`.
pub(super) fn runtime_surface_caster_index(source: usize, count: usize) -> Option<usize> {
    let index = usize::MAX - source;
    (index < count).then_some(index)
}

#[derive(Resource, Default)]
pub(super) struct RuntimeSurfaceCasters {
    pub current: Option<(u32, Arc<Vec<RuntimeSurfaceCaster>>)>,
    error: Option<String>,
}

/// FX systems' model caster records (201480) and their renderer surfaces,
/// gated by FUN_140330020's sort distance and cull distance like any model.
pub(super) fn collect_particle_casters(
    publication: Res<crate::rendering::bevy_backend::camera_scene::FxPublication>,
    proxies: Query<(
        &crate::rendering::bevy_backend::particle_meshes::ParticleMeshProxy,
        &Mesh3d,
        &super::particle_surface::ParticleSurfaceShadow,
    )>,
    scene: Res<SceneData>,
    cameras: Query<(&Transform, &Projection), With<Camera3d>>,
    mut output: ResMut<RuntimeSurfaceCasters>,
    mut reported: Local<bool>,
    world_models: Option<Res<super::world_models::WorldModels>>,
    materials: Res<ShadowMaterials>,
    frame_count: Res<bevy::diagnostic::FrameCount>,
    model_shader_data: Res<super::model_motion::ModelShaderData>,
) {
    output.current = None;
    let (frame, draws) = publication
        .world_meshes()
        .map_or((frame_count.0, &[][..]), |(frame, draws)| (frame, draws));
    let result = (|| -> Result<Vec<RuntimeSurfaceCaster>, String> {
        if draws.is_empty()
            && world_models
                .as_deref()
                .is_none_or(|models| models.shadow_bounds().next().is_none())
        {
            return Ok(Vec::new());
        }
        let mut proxies_by_material = bevy::platform::collections::HashMap::new();
        if !draws.is_empty() {
            for (proxy, mesh, shadow) in proxies.iter() {
                proxies_by_material
                    .entry((proxy.source.as_str(), &proxy.material))
                    .or_insert_with(|| (mesh.0.clone(), shadow.clone()));
            }
        }
        let (transform, projection) = cameras.single().map_err(|error| error.to_string())?;
        let camera_view = tome::render_query_base_rows(
            Mat4::IDENTITY.to_cols_array_2d(),
            game_pose_from_view_transform(transform),
        );
        let mut inverse_view = [[0.0; 4]; 4];
        if !render_shadow::invert_rows(&camera_view, &mut inverse_view) {
            return Err("particle caster camera view is singular".into());
        }
        let Projection::Custom(custom) = projection else {
            return Err("particle caster camera is unavailable".into());
        };
        let projection = custom
            .get::<camera_projection::GameProjection>()
            .ok_or("particle caster projection type is unavailable")?;
        let camera_clip = render_shadow::multiply_rows(projection.rows(), camera_view);
        let camera_clip: [f32; 16] = std::array::from_fn(|i| camera_clip[i / 4][i % 4]);
        let cull_distance = scene
            .shadow_quality
            .as_ref()
            .ok_or("caster quality is unavailable")?
            .cull_distance;
        let mut systems: Vec<(usize, [[f32; 3]; 2], Vec<RuntimeShadowSurface>)> = Vec::new();
        for draw in draws {
            let Some((mesh, shadow)) =
                proxies_by_material.get(&(draw.source.as_str(), &draw.material))
            else {
                // The surface pass reports publications without a proxy.
                continue;
            };
            let at = match systems
                .iter()
                .position(|(system, _, _)| *system == draw.system)
            {
                Some(at) => at,
                None => {
                    systems.push((draw.system, draw.system_bounds, Vec::new()));
                    systems.len() - 1
                }
            };
            // Renderer surfaces without a shadow program still belong to the
            // system; only admitted ones (material +0x48 bit0) are drawn.
            let Some(material) = &shadow.material else {
                continue;
            };
            let models: Vec<_> = draw
                .instances
                .iter()
                .map(|instance| {
                    render_model::affine_rows(instance.position, instance.axes, [1.0; 3])
                })
                .collect();
            let bounds = models
                .iter()
                .map(|model| {
                    let [low, high] = shadow.bounds;
                    let mut world = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
                    for corner in 0..8 {
                        let local = [
                            if corner & 1 == 0 { low[0] } else { high[0] },
                            if corner & 2 == 0 { low[1] } else { high[1] },
                            if corner & 4 == 0 { low[2] } else { high[2] },
                        ];
                        for axis in 0..3 {
                            let value = model[axis][0] * local[0]
                                + model[axis][1] * local[1]
                                + model[axis][2] * local[2]
                                + model[axis][3];
                            world[0][axis] = world[0][axis].min(value);
                            world[1][axis] = world[1][axis].max(value);
                        }
                    }
                    world
                })
                .collect();
            systems[at].2.push(RuntimeShadowSurface {
                mesh: mesh.clone(),
                material: material.clone(),
                models,
                bounds,
                skin: None,
                clock: None,
            });
        }
        let mut casters = Vec::new();
        for (_, bounds, surfaces) in systems {
            let info = render_model::prepare_model_caster_info(
                bounds,
                1,
                render_model::INITIAL_MODEL_CONTEXT_FLAGS_18BC,
                0,
                false,
                surfaces
                    .iter()
                    .map(|surface| (surface.models.len() as i32, 1)),
            );
            let Some(sphere) = info.sphere else { continue };
            let Some(sort_distance) = render_model::model_caster_sort_distance(
                info.flags,
                sphere,
                &inverse_view,
                cull_distance,
            ) else {
                continue;
            };
            let camera_clip_mask =
                render_model::transformed_aabb_clip_cull(&camera_clip, bounds[0], bounds[1])
                    .output_byte;
            casters.push(RuntimeSurfaceCaster {
                bounds,
                sort_distance,
                camera_clip_mask,
                surfaces,
                dynamic: false,
            });
        }
        if let Some(models) = world_models.as_deref() {
            models.collect_shadow_casters(
                &materials,
                &model_shader_data,
                &inverse_view,
                &camera_clip,
                cull_distance,
                &mut casters,
            )?;
        }
        Ok(casters)
    })();
    match result {
        Ok(casters) => {
            output.error = None;
            if !casters.is_empty() && !*reported {
                info!(target: "dh2::shadows", systems = casters.len(),
                    surfaces = casters.iter().map(|c| c.surfaces.len()).sum::<usize>(),
                    "Particle system shadow casters online");
                *reported = true;
            }
            output.current = Some((frame, Arc::new(casters)));
        }
        Err(error) => {
            if output.error.as_ref() != Some(&error) {
                debug!(target: "dh2::shadows", "Particle shadow casters pending: {error}");
                output.error = Some(error);
            }
        }
    }
}

/// Rigid or current-palette MD6 shadows of admitted runtime surfaces. The
/// caller uses the source model bounds and static/dynamic bucket rules.
/// bevy_backend: one draw per particle instance where the original issues one
/// direct-instanced draw per renderer surface, with the same depth.
pub(super) fn prepare_runtime_surface_shadows<'a>(
    surfaces: impl IntoIterator<Item = &'a RuntimeShadowSurface>,
    clip: render_shadow::ShadowMatrix,
    hardware_bias: [f32; 3],
    margin: f32,
    dimensions: [u32; 2],
    clocks: &game_clock::GameplayViewClocks,
    materials: &ShadowMaterials,
    images: &Assets<Image>,
    vegetation: &VegetationMeshInputs,
    queue: &mut super::scene_queue::ShadowTextureRequests<'_>,
) -> Result<Vec<shadow_pass::ShadowInstance>, String> {
    let flat: [f32; 16] = std::array::from_fn(|i| clip[i / 4][i % 4]);
    let mut instances = Vec::new();
    for surface in surfaces {
        let inputs = materials
            .map
            .get(&surface.material)
            .ok_or("particle surface material has no shadow owner")?
            .as_ref()
            .map_err(Clone::clone)?;
        let program = inputs
            .rigid_base_source
            .as_ref()
            .map_err(Clone::clone)?
            .as_ref()
            .ok_or("particle surface material has no resolved default slot10")?;
        // 25e4d0 supplies the ordinary shared vertex stream and a separate
        // palette. 2bb550 binds both. Only the selected VS determines which
        // attributes it consumes (e.g. door latch VS 2290 reads four weights).
        let skin = surface
            .skin
            .as_ref()
            .filter(|_| program.skin_influences != 0);
        let streams = skin.map_or(0, |skin| skin.influences);
        if program.skin_influences != streams {
            return Err(format!("runtime surface skin stream ({streams}) and selected shadow program ({}) disagree for program {:?}",
                program.skin_influences, inputs.main_program));
        }
        let parameters = inputs
            .parameters
            .as_ref()
            .map_err(Clone::clone)?
            .as_ref()
            .ok_or("particle surface parameter block is absent")?;
        let multiplier = parameters.vector(b"modeldepthhack", None)?[0];
        if !multiplier.is_finite() {
            return Err("particle surface depth multiplier is non-finite".into());
        }
        for (model, bounds) in surface.models.iter().zip(&surface.bounds) {
            // bevy_backend: the original draws every instance of an admitted
            // renderer; an instance outside this view writes no depth, so it is
            // skipped (same output, fewer draws).
            let culled = if margin < 0.0 {
                render_model::transformed_aabb_clip_cull_at_depth(
                    &flat, bounds[0], bounds[1], margin,
                )
            } else {
                render_model::transformed_aabb_clip_cull(&flat, bounds[0], bounds[1])
            };
            if culled.culled {
                continue;
            }
            let raster_model = surface
                .skin
                .as_ref()
                .map_or(model, |skin| &skin.raster_model);
            let raster_mvp = render_shadow::multiply_rows(clip, *raster_model);
            // Host skin palettes already include the model transform. Raw source
            // vertices still require the instance transform, including on MD6.
            let mvp = if skin.is_some() {
                render_shadow::multiply_rows(clip, *model)
            } else {
                raster_mvp
            };
            let state = render_model::selected_shadow_model_draw_state(
                inputs.source.shadow_draw_flags49(),
                inputs
                    .source
                    .main_render_state
                    .ok_or("particle surface MAIN draw state is absent")?,
                hardware_bias,
                margin,
                render_shadow::model_mvp_winding_flipped(&raster_mvp),
            );
            let determinant = raster_model[0][0]
                * (raster_model[1][1] * raster_model[2][2]
                    - raster_model[1][2] * raster_model[2][1])
                - raster_model[0][1]
                    * (raster_model[1][0] * raster_model[2][2]
                        - raster_model[1][2] * raster_model[2][0])
                + raster_model[0][2]
                    * (raster_model[1][0] * raster_model[2][1]
                        - raster_model[1][1] * raster_model[2][0]);
            let (front_face, cull_mode) =
                shadow_pipeline::shadow_mesh_raster(&state, determinant >= 0.0);
            let class = program.class;
            let alpha = shadow_alpha_material(
                inputs,
                class,
                parameters,
                images,
                queue,
                "particle surface",
            )?;
            let rigid = || {
                shadow_pass::ShadowInstanceConstants::Rigid(shadow_pass::shadow_instance_cb(
                    &mvp, multiplier,
                ))
            };
            let (program, constants) = if let Some(skin) = skin {
                (
                    shadow_pass::ShadowProgram::Skinned {
                        influences: skin.influences,
                        alpha: alpha.is_some(),
                        dither: program.alpha_dither,
                    },
                    shadow_pass::ShadowInstanceConstants::Skinned {
                        constants: shadow_pass::skin_shadow_instance_cb(
                            &mvp,
                            skin.matrix_offset,
                            multiplier,
                            alpha.as_ref().map_or([0.; 4], |alpha| alpha.uv_scale_bias),
                        ),
                        palette: skin.palette.clone(),
                    },
                )
            } else {
                match class {
                    shader_cache::CachedRigidShadowClass::Opaque => {
                        (shadow_pass::ShadowProgram::RigidOpaque, rigid())
                    }
                    shader_cache::CachedRigidShadowClass::AlphaTested => {
                        (shadow_pass::ShadowProgram::RigidAlphaTested, rigid())
                    }
                    shader_cache::CachedRigidShadowClass::VistaAlpha => {
                        (shadow_pass::ShadowProgram::RigidVistaAlpha, rigid())
                    }
                    shader_cache::CachedRigidShadowClass::Vegetation => {
                        vegetation
                            .0
                            .get(&surface.mesh.id())
                            .ok_or("particle surface wind channels are absent")?
                            .as_ref()
                            .map_err(Clone::clone)?;
                        // As model surfaces: group 0 with zero model-time offset.
                        let (group, offset) = surface.clock.unwrap_or((0, 0.));
                        let time = clocks
                            .model_local_time(offset, group << 4)
                            .ok_or("runtime surface model clock is unavailable")?;
                        (
                            shadow_pass::ShadowProgram::Vegetation,
                            shadow_pass::ShadowInstanceConstants::Vegetation(
                                shadow_pass::vegetation_shadow_instance_cb(
                                    alpha
                                        .as_ref()
                                        .ok_or("particle surface vegetation program has no cutout")?
                                        .uv_scale_bias,
                                    &parameters.vegetation(None)?,
                                    &mvp,
                                    time,
                                    multiplier,
                                ),
                            ),
                        )
                    }
                }
            };
            instances.push(shadow_pass::ShadowInstance {
                mesh: surface.mesh.clone(),
                per_instance_cb: constants,
                program,
                alpha_material: alpha,
                front_face,
                cull_mode,
                draw_state: state,
                stencil_reference: 0,
                scissor: shadow_pipeline::ShadowScissor {
                    x: 0,
                    y: 0,
                    width: dimensions[0],
                    height: dimensions[1],
                },
            });
        }
    }
    Ok(instances)
}

/// The cutout material of a rigid shadow program: the reference diffuse and
/// its UV selector, or None for opaque programs.
fn shadow_alpha_material(
    inputs: &super::ShadowMaterialInputs,
    class: shader_cache::CachedRigidShadowClass,
    parameters: &super::ShadowMaterialParameters,
    images: &Assets<Image>,
    queue: &mut super::scene_queue::ShadowTextureRequests<'_>,
    owner: &str,
) -> Result<Option<shadow_pass::ShadowAlphaMaterial>, String> {
    if class == shader_cache::CachedRigidShadowClass::Opaque {
        return Ok(None);
    }
    let slot = inputs
        .diffuse_image_slot
        .ok_or_else(|| format!("{owner} cutout has no reference diffuse image"))?;
    queue.request_shadow_diffuse(slot);
    let diffuse = queue
        .diffuse_image_handles
        .get(slot)
        .and_then(Option::as_ref)
        .ok_or_else(|| format!("{owner} shadow diffuse slot {slot} awaits texture streaming"))?;
    if images.get(diffuse).is_none() {
        return Err(format!("{owner} diffuse asset is not resident"));
    }
    let vista = class == shader_cache::CachedRigidShadowClass::VistaAlpha;
    Ok(Some(shadow_pass::ShadowAlphaMaterial {
        diffuse: diffuse.clone(),
        uv_set: if vista {
            0
        } else {
            inputs
                .world_uv_set
                .ok_or_else(|| format!("{owner} Layer0 UV selector is absent"))?
        },
        uv_scale_bias: if vista {
            [1.0, 1.0, 0.0, 0.0]
        } else {
            parameters.vector(b"layer0_scalebias", None)?
        },
    }))
}

#[derive(Resource, Default)]
pub(super) struct ModelCasterFrame {
    pub current: Option<(u32, Arc<Vec<ModelShadowCaster>>)>,
    pub error: Option<String>,
    reported: bool,
}

pub(super) fn collect_model_casters(
    sources: Res<ModelShadowSources>,
    scene: Res<SceneData>,
    queue: Res<SceneRenderQueue>,
    retired: Option<Res<super::interaction_focus::RetiredPlacements>>,
    cameras: Query<(&Transform, &Projection), With<Camera3d>>,
    frame_count: Res<bevy::diagnostic::FrameCount>,
    mut output: ResMut<ModelCasterFrame>,
    profile: Option<Res<frame_profile::CpuFrameProfile>>,
) {
    let _span = profile.as_deref().map(|p| p.measure(26));
    output.current = None;
    let result = (|| -> Result<Vec<ModelShadowCaster>, String> {
        let (transform, projection) = cameras.single().map_err(|error| error.to_string())?;
        let camera_view = tome::render_query_base_rows(
            Mat4::IDENTITY.to_cols_array_2d(),
            game_pose_from_view_transform(transform),
        );
        let mut inverse_view = [[0.0; 4]; 4];
        if !render_shadow::invert_rows(&camera_view, &mut inverse_view) {
            return Err("caster camera view is singular".into());
        }
        let Projection::Custom(custom) = projection else {
            return Err("model caster camera is unavailable".into());
        };
        let projection = custom
            .get::<camera_projection::GameProjection>()
            .ok_or("model caster projection type is unavailable")?;
        let clip = render_shadow::multiply_rows(projection.rows(), camera_view);
        let clip: [f32; 16] = std::array::from_fn(|i| clip[i / 4][i % 4]);
        let cull_distance = scene
            .shadow_quality
            .as_ref()
            .ok_or("caster quality is unavailable")?
            .cull_distance;
        let mut collected = Vec::new();
        // One surface scratch for every source (was a new Vec per source).
        let mut surfaces = Vec::new();
        for (source_index, source) in sources.0.iter().enumerate() {
            if source.flags_18bc & 8 == 0 {
                continue;
            }
            if retired
                .as_ref()
                .is_some_and(|retired| retired.0.contains(&source.placement))
            {
                continue;
            }
            surfaces.clear();
            for &(_, vertices, ref flags) in &source.surfaces {
                surfaces.push(if vertices <= 0 {
                    (vertices, 0)
                } else {
                    (vertices, flags.as_ref().map_err(Clone::clone).copied()?)
                });
            }
            let info = render_model::prepare_model_caster_info(
                source.bounds,
                source.flags_1c30,
                source.flags_18bc,
                source.flags_18bd,
                source.skinned,
                surfaces.iter().copied(),
            );
            let Some(sphere) = info.sphere else {
                continue;
            };
            let Some(sort_distance) = render_model::model_caster_sort_distance(
                info.flags,
                sphere,
                &inverse_view,
                cull_distance,
            ) else {
                continue;
            };
            let mut instances = Vec::new();
            for ((surface, _, _), &(vertices, flags)) in source.surfaces.iter().zip(&surfaces) {
                if vertices <= 0 || flags & 1 == 0 {
                    continue;
                }
                let instance=source.instances.clone().find(|&index|queue.instances.get(index)
                    .and_then(|instance|instance.source).is_some_and(|instance|match instance.surface {
                        RenderModelSurface::Bmodel{placement,surface:actual}
                        |RenderModelSurface::Bmd6{placement,surface:actual,..}=>placement==source.placement && actual==*surface,
                        _=>false,
                    })).ok_or_else(||format!("model caster placement {} surface {surface} lacks an independently retained draw mesh",source.placement))?;
                instances.push(instance);
            }
            if !instances.is_empty() {
                collected.push(ModelShadowCaster {
                    source: source_index,
                    instances,
                    sort_distance,
                    camera_clip_mask: render_model::transformed_aabb_clip_cull(
                        &clip,
                        source.bounds[0],
                        source.bounds[1],
                    )
                    .output_byte,
                    dynamic: render_model::model_is_dynamic_caster(source.flags_18bc),
                });
            }
        }
        Ok(collected)
    })();
    match result {
        Ok(casters) => {
            if output.error.take().is_some() || !output.reported {
                println!(
                    "Model caster collection online: {} owners, {} surfaces",
                    casters.len(),
                    casters
                        .iter()
                        .map(|caster| caster.instances.len())
                        .sum::<usize>()
                );
                output.reported = true;
            }
            output.current = Some((frame_count.0, Arc::new(casters)));
        }
        Err(error) => {
            if output.error.as_ref() != Some(&error) {
                debug!(target: "dh2::shadows", frame = frame_count.0, "Model caster collection pending: {error}");
                output.error = Some(error);
            }
        }
    }
}

#[derive(Resource)]
pub(super) struct ParallelShadowCpu {
    pub prepared: render_shadow::ParallelShadowPrepareState,
    pub current: Option<ParallelCasterFrame>,
    pub adaptive_input: Option<AdaptiveShadowInput>,
    reset_frame: Option<u32>,
    initialized: [bool; 4],
    gather: Vec<GlobalShadowCasterScratch>,
    gather_cache: query_cache::CasterQueryCache,
    projection_cache: Vec<query_cache::ProjectionMaskCache>,
    masks: Option<ShadowInstanceMasks>,
    gather_count: usize,
    /// Last frame's duration of each caster gather job (nanoseconds).
    gather_job_nanos: Vec<u64>,
    /// bevy_backend: the previous frame's published mask buffers, swapped
    /// back into the owner instead of copying its masks for every frame.
    recycled_masks: Vec<Vec<u8>>,
    world_query: Option<Arc<crate::local_caster_query::LocalWorldQuery>>,
    shadow_extent: crate::rendering::environment::EnvironmentScalar,
    last_shadow_extent: Option<f32>,
    static_frames: Vec<Option<Arc<StaticShadowFrame>>>,
    last_error: Option<String>,
}

/// Retain the exact mapped input selected by preparation, not a later mailbox
/// observation. F8 formats it on demand; no extra readback or pixel copy.
pub(super) struct AdaptiveShadowInput {
    pub frame: u32,
    pub snapshot: Arc<coarse_depth::CoarseDepthSnapshot>,
    pub projection: render_shadow::ShadowMatrix,
    pub inverse_projection: render_shadow::ShadowMatrix,
    pub reference_interval: [f32; 2],
    pub effective_far: f32,
}

pub(super) struct ParallelCasterFrame {
    pub frame: u32,
    pub masks: Vec<Vec<u8>>,
    pub slice_plans: Vec<render_shadow::ParallelShadowSlicePlan>,
    pub camera_view: render_shadow::ShadowMatrix,
    pub initialized: [bool; 4],
    pub static_frames: Vec<Option<Arc<StaticShadowFrame>>>,
    pub local_time: [f32; 2],
    pub models: Option<Arc<Vec<ModelShadowCaster>>>,
    pub clocks: game_clock::GameplayViewClocks,
}

pub(super) struct StaticShadowFrame {
    pub frame: u32,
    pub mask: Vec<u8>,
    pub clip: render_shadow::ShadowMatrix,
    pub local_time: [f32; 2],
}

impl Default for ParallelShadowCpu {
    fn default() -> Self {
        Self {
            prepared: render_shadow::ParallelShadowPrepareState::new(),
            current: None,
            adaptive_input: None,
            reset_frame: None,
            initialized: [false; 4],
            gather: Vec::new(),
            gather_job_nanos: Vec::new(),
            recycled_masks: Vec::new(),
            gather_cache: Default::default(),
            projection_cache: Vec::new(),
            masks: None,
            gather_count: 0,
            world_query: None,
            // Registered env/shadow/parallelLightExtend default at +0x50,
            // measured from the original registry; area targets remain authored.
            shadow_extent: crate::rendering::environment::EnvironmentScalar::new(70.0),
            last_shadow_extent: None,
            static_frames: Vec::new(),
            last_error: None,
        }
    }
}

/// Resolved BWM submissions, kept separate from model submissions. These
/// alone cannot authorize receiver sampling: the model collector must finish
/// before the combined scene frame can be published.
#[derive(Resource, Default)]
pub(super) struct ParallelWorldDraws {
    pub current: Option<(u32, Vec<shadow_pass::ShadowLayer>)>,
    matrices: Option<Handle<ShaderBuffer>>,
    static_layers: Vec<Option<(u32, shadow_pass::ShadowLayer)>>,
    uploads: Vec<Vec<super::shadow_preparation::WorldShadowUpload>>,
    static_uploads: Vec<Vec<super::shadow_preparation::WorldShadowUpload>>,
    last_error: Option<String>,
    buffer_writes:
        Option<crate::rendering::bevy_backend::asset_preparation::AssetWrites<ShaderBuffer>>,
}

/// Applies the shader-buffer writes staged by the world and local shadow draw
/// preparations (bevy_backend: see `DeferredAssets`).
pub(super) fn commit_shadow_buffer_writes(
    mut world: ResMut<ParallelWorldDraws>,
    mut local: ResMut<super::local_shadow_updates::LocalShadowDraws>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    if let Some(writes) = world.buffer_writes.take() {
        writes.publish(&mut buffers);
    }
    if let Some(writes) = local.buffer_writes.take() {
        writes.publish(&mut buffers);
    }
}

#[derive(Resource, Default)]
pub(super) struct ParallelModelDraws {
    pub current: Option<(u32, Vec<Vec<shadow_pass::ShadowInstance>>)>,
    last_error: Option<String>,
    reported: bool,
}

#[derive(Resource)]
pub(super) struct ParallelReceiverSource(Result<ParallelReceiverCompile, String>);

struct ParallelReceiverCompile {
    filtering_quality: i32,
    slope_scale: bool,
    slope_bias: bool,
    slope_post_projection: bool,
}

#[derive(Resource)]
pub(super) struct ScreenShadowSource(Result<ScreenShadowParameters, String>);
struct ScreenShadowParameters {
    ambient_occlusion: crate::platform::game_settings::AmbientOcclusion,
    producer: [u32; 9],
    blur: [u32; 9],
    step: f32,
    jitter: bool,
    cloud_motion: Vec4,
    cloud_density: Vec4,
    cloud_enabled: bool,
}

pub(super) fn initialize_screen_shadow_source(
    mut commands: Commands,
    scene: Res<SceneData>,
    mut programs: ResMut<ProgramCacheSource>,
    mut images: ResMut<Assets<Image>>,
    existing: Option<Res<ScreenShadowSource>>,
    resident: Res<super::resident_images::ResidentImages>,
) {
    if existing.is_some() {
        return;
    }
    match prepare_screen_shadow_source(&scene, &mut programs, &mut images, &resident) {
        Ok((frame, source)) => {
            commands.insert_resource(frame);
            commands.insert_resource(source);
        }
        Err(error) if error == "program cache is busy" => (),
        Err(error) => {
            eprintln!("Screen source unavailable: {error}");
            commands.insert_resource(ScreenShadowSource(Err(error)));
        }
    }
}

pub(super) fn prepare_screen_shadow_source(
    scene: &SceneData,
    programs: &mut ProgramCacheSource,
    images: &mut dyn crate::rendering::bevy_backend::asset_preparation::AssetWrite<Image>,
    registry: &super::resident_images::ResidentImages,
) -> Result<(screen_shadow_pass::ScreenShadowFrame, ScreenShadowSource), String> {
    let result =
        (|| -> Result<(ScreenShadowParameters, Handle<Image>, Option<Handle<Image>>), String> {
            let mut source = programs
                .0
                .try_lock()
                .map_err(|_| "program cache is busy".to_owned())?;
            let library = source.as_mut().map_err(|error| error.clone())?;
            let catalog = scene
                .catalog
                .as_ref()
                .ok_or("screen catalog is unavailable")?;
            let environment = scene
                .environment_render_parameters
                .as_ref()
                .ok_or("screen environment is unavailable")?;
            let empty = render_program::SerializedParameterBlock {
                flags: 0,
                parameters: Vec::new(),
            };
            let mut scalar = |name: &str| -> Result<f32, String> {
                if let Some(value) = environment.scalar_parameter(name)? {
                    return Ok(value);
                }
                Ok(f32::from_bits(
                    library.registered_float_vector(catalog, &empty, name.as_bytes(), None)?[0],
                ))
            };
            let cloud_motion = Vec4::new(
                scalar("env/atm/sky/cloudAltitude")?,
                scalar("env/atm/sky/cloudRotation")?,
                scalar("env/atm/sky/cloudSpeedX")?,
                scalar("env/atm/sky/cloudSpeedY")?,
            );
            let cloud_density = Vec4::new(
                scalar("env/atm/sky/cloudTilingX")?,
                scalar("env/atm/sky/cloudTilingY")?,
                scalar("env/atm/sky/cloudDensity")?,
                0.0,
            );
            let step = scalar("screenShadows/stepSize")?;
            let cloud_name = environment
                .parameter("env/atm/sky/cloudShadow")
                .ok_or("cloud texture owner is unavailable")?
                .trim()
                .trim_matches('"');
            // The pass binds its own bilinear-wrap sampler; never mutate the
            // descriptor of an image shared with another resident consumer.
            let resident = registry.consumer();
            let cloud = resident.load(catalog, cloud_name, images)?;
            let material = catalog
                .read("generated/decls/material/screenshadows.material.decl")
                .map_err(|e| e.to_string())?
                .ok_or("game screen material is unavailable")?;
            let overrides = material_option_overrides(library, &material)?;
            let jitter =
                library.option_value(b"screenshadows", &overrides, b"screenshadows/useJitter")?
                    != 0;
            let producer = library
                .definition(b"screenshadows")?
                .ok_or("game screen RPD is unavailable")?
                .render_state();
            let blur = library
                .definition(b"postfx_dwaoblur")?
                .ok_or("game DWAO blur RPD is unavailable")?
                .render_state();
            let ambient_occlusion = crate::platform::game_settings::read_ambient_occlusion()?;
            let hbao_depth_source =
                if ambient_occlusion == crate::platform::game_settings::AmbientOcclusion::Hbao {
                    let empty = crate::entities::EnvironmentRenderParameters { layers: Vec::new() };
                    let defaults = crate::assets::environment::ParameterReader {
                        catalog,
                        parameters: &empty,
                    };
                    let source = defaults.image_source("SSAO/Zbuffer")?;
                    Some(super::texture_streaming::load_resident_2d(
                        catalog, &source, images, &resident,
                    )?)
                } else {
                    None
                };
            Ok((
                ScreenShadowParameters {
                    ambient_occlusion,
                    producer,
                    blur,
                    step,
                    jitter,
                    cloud_motion,
                    cloud_density,
                    cloud_enabled: !cloud_name.eq_ignore_ascii_case("_black"),
                },
                cloud,
                hbao_depth_source,
            ))
        })();
    let (parameters, cloud, hbao_depth_source) = result?;
    Ok((
        screen_shadow_pass::ScreenShadowFrame {
            output: images.add(screen_shadow_pass::visibility_image(1, 1)),
            cloud,
            hbao_depth_source,
            current: None,
            ambient_occlusion: None,
            player_depth_hack: 0.0,
            produced: Default::default(),
            directional_produced: Default::default(),
        },
        ScreenShadowSource(Ok(parameters)),
    ))
}

pub(super) fn prepare_screen_shadow_frame(
    source: Res<ScreenShadowSource>,
    cpu: Res<ParallelShadowCpu>,
    frame: Res<shadow_pass::ShadowSceneFrame>,
    mut screen: Option<ResMut<screen_shadow_pass::ScreenShadowFrame>>,
    cameras: Query<(&Transform, &Projection, &Camera), With<Camera3d>>,
    mut images: ResMut<Assets<Image>>,
    player_view: Option<Res<super::player_arms::PlayerArms>>,
    mut last_error: Local<Option<String>>,
) {
    let Some(ref mut screen) = screen else {
        return;
    };
    screen.current = None;
    screen.ambient_occlusion = None;
    // r_playerDepthHack keeps its cvar default 0 without the body component.
    let player_depth_hack = player_view.map_or(0.0, |view| view.player_depth_hack);
    screen.player_depth_hack = player_depth_hack;
    let result = (|| -> Result<screen_shadow_pass::ScreenShadowView, String> {
        let source = source.0.as_ref().map_err(Clone::clone)?;
        let (transform, projection, camera) = cameras.single().map_err(|e| e.to_string())?;
        let Projection::Custom(custom) = projection else {
            return Err("game screen projection is unavailable".into());
        };
        let projection = custom
            .get::<camera_projection::GameProjection>()
            .ok_or("game screen projection type is unavailable")?
            .rows();
        let mut inverse_projection = [[0.0; 4]; 4];
        if !render_shadow::invert_rows(&projection, &mut inverse_projection) {
            return Err("game screen projection is singular".into());
        }
        let extent = camera
            .physical_viewport_size()
            .filter(|extent| extent.min_element() > 0)
            .ok_or("game screen extent is unavailable")?;
        let size = Extent3d {
            width: extent.x,
            height: extent.y,
            depth_or_array_layers: 1,
        };
        if images
            .get(&screen.output)
            .ok_or("game screen image is unavailable")?
            .texture_descriptor
            .size
            != size
        {
            images
                .insert(
                    screen.output.id(),
                    screen_shadow_pass::visibility_image(extent.x, extent.y),
                )
                .map_err(|e| e.to_string())?;
        }
        use crate::{
            platform::game_settings::AmbientOcclusion,
            rendering::ambient_occlusion::{AmbientOcclusionParameters, HbaoParameters},
        };
        let render_scale = [1.0, 1.0];
        screen.ambient_occlusion = Some(screen_shadow_pass::AmbientOcclusionView {
            extent: [extent.x, extent.y],
            unproject: Vec4::new(
                -inverse_projection[2][3],
                inverse_projection[3][2],
                inverse_projection[3][3],
                0.0,
            ),
            render_scale,
            blur_state: source.blur,
            parameters: match source.ambient_occlusion {
                AmbientOcclusion::Hbao => AmbientOcclusionParameters::Hbao(HbaoParameters::new(
                    [extent.x, extent.y],
                    std::array::from_fn(|i| projection[i % 4][i / 4]),
                    render_scale,
                )?),
                AmbientOcclusion::Disabled => AmbientOcclusionParameters::Disabled,
                AmbientOcclusion::Dwao => AmbientOcclusionParameters::Dwao {
                    extent: [extent.x, extent.y],
                    inverse_projection,
                    render_scale,
                },
            },
        });
        let shadow_pass::ShadowSceneState::Ready { .. } = &frame.state else {
            return Err("game directional atlas pending".into());
        };
        let cpu = cpu.current.as_ref().ok_or("game current view is absent")?;
        let mut inverse = [[0.0; 4]; 4];
        if !render_shadow::invert_rows(
            &render_shadow::multiply_rows(projection, cpu.camera_view),
            &mut inverse,
        ) {
            return Err("game screen view is singular".into());
        }
        let position = view_to_game(transform.translation);
        let world_time = cpu.clocks.view_shader_times(1).world_time[0];
        let parameters = screen_shadow_pipeline::ScreenShadowUniform {
            inverse_view_projection: inverse.map(Vec4::from_array),
            unproject: Vec4::new(
                -inverse_projection[2][3],
                inverse_projection[3][2],
                inverse_projection[3][3],
                0.0,
            ),
            camera_time: Vec4::new(position[0], position[1], position[2], world_time),
            // FUN_14032c7f0's stencil-one draw: r_playerDepthHack, or 1.
            depth_scale_step_hack: Vec4::new(
                1.0,
                1.0,
                source.step,
                if player_depth_hack > 0.0 {
                    player_depth_hack
                } else {
                    1.0
                },
            ),
            target: UVec4::new(extent.x, extent.y, 0, 0),
            blur: Vec4::ZERO,
            cloud_motion: source.cloud_motion,
            cloud_density: source.cloud_density,
            options: UVec4::new(
                u32::from(source.jitter),
                1,
                u32::from(source.cloud_enabled),
                0,
            ),
        };
        parameters.validate()?;
        Ok(screen_shadow_pass::ScreenShadowView {
            revision: frame.revision,
            parameters,
            producer_state: source.producer,
        })
    })();
    match result {
        Ok(value) => {
            screen.current = Some(value);
            *last_error = None;
        }
        Err(error) => {
            if last_error.as_ref() != Some(&error) {
                debug!(target: "dh2::shadows", revision = frame.revision, "Screen frame pending: {error}");
                *last_error = Some(error);
            }
        }
    }
}

pub(super) fn initialize_parallel_receiver_source(
    mut commands: Commands,
    programs: ResMut<ProgramCacheSource>,
) {
    let result = (|| -> Result<ParallelReceiverCompile, String> {
        let mut source = programs
            .0
            .try_lock()
            .map_err(|_| "program cache is busy".to_owned())?;
        let library = source.as_mut().map_err(|error| error.clone())?;
        let empty = render_program::SerializedParameterBlock {
            flags: 0,
            parameters: Vec::new(),
        };
        let mut option = |name: &[u8]| library.option_value(b"screenshadows", &empty, name);
        Ok(ParallelReceiverCompile {
            filtering_quality: option(b"shadowFilteringQuality")?,
            slope_scale: option(b"shadow/useSlopeScale")? != 0,
            slope_bias: option(b"shadow/useSlopeScaleBias")? != 0,
            slope_post_projection: option(b"shadow/slopeScaleIsPostProjection")? != 0,
        })
    })();
    if result
        .as_ref()
        .is_err_and(|error| error == "program cache is busy")
    {
        return;
    }
    commands.insert_resource(ParallelReceiverSource(result));
}

pub(super) fn publish_parallel_shadow_frame(
    owner: Option<Res<ParallelShadowOwner>>,
    cpu: Res<ParallelShadowCpu>,
    mut world: ResMut<ParallelWorldDraws>,
    mut models: ResMut<ParallelModelDraws>,
    receiver_source: Res<ParallelReceiverSource>,
    scene: Res<SceneData>,
    lights: Query<&DirectionalLight>,
    completion: Res<shadow_pass::ShadowSceneCompletion>,
    mut output: ResMut<shadow_pass::ShadowSceneFrame>,
    mut last_error: Local<Option<String>>,
) {
    let Some(owner) = owner else {
        return;
    };
    // Preserve the original independent whole-view stage until its real GPU
    // draw/copy completed. The receiver may not authorize an undefined layer.
    if !completion.whole_view_completed(&owner.target_image, owner.dimensions) {
        return;
    }
    let result = (|| -> Result<shadow_pass::ParallelReceiverVars, String> {
        let frame = cpu
            .current
            .as_ref()
            .ok_or("game CPU frame is unavailable")?;
        let source = receiver_source.0.as_ref().map_err(Clone::clone)?;
        let (world_frame, world) = world
            .current
            .as_ref()
            .ok_or("game world submissions are unavailable")?;
        let (model_frame, models) = models
            .current
            .as_ref()
            .ok_or("game model submissions are unavailable")?;
        if *world_frame != frame.frame || *model_frame != frame.frame || world.len() != models.len()
        {
            return Err("game directional submissions belong to different view frames".into());
        }
        // One directional light has a proven GPU-array index of zero. A
        // multiple-sun view must bind the renderer's actual chosen index.
        if lights.iter().count() != 1 {
            return Err(
                "game sun requires the actual directional GPU-array index in a multiple-light view"
                    .into(),
            );
        }
        let environment = scene
            .environment_lighting
            .ok_or("game receiver environment is unavailable")?;
        let direction = render_shadow::environment_sun_direction(
            environment
                .sun_theta_degrees
                .ok_or("game sun theta is unavailable")?,
            environment
                .sun_phi_degrees
                .ok_or("game sun phi is unavailable")?,
        );
        let count = world.len();
        let mut matrices = cpu.prepared.cascades[..count]
            .iter()
            .map(|cascade| cascade.atlas)
            .collect::<Vec<_>>();
        matrices.push(owner.whole_view.atlas);
        let mut fars = [f32::MAX; 4];
        fars[..count].copy_from_slice(&cpu.prepared.fars[..count]);
        let receiver = shadow_pass::ParallelReceiverVars {
            // This publication owns the screenShadows ComputeParallelShadow
            // call. Its explicit zero-normal path must not enable the direct
            // forward hook before the screen producer finishes.
            path: render_shadow::ParallelShadowReceiverPath::ScreenSpace,
            world_to_shadow: matrices,
            view_row2: frame.camera_view[2],
            cascade_fars: fars,
            shadow_size: [
                owner.dimensions.width as f32,
                owner.dimensions.height as f32,
            ],
            light_quality: 2, // HIGH_QUALITY in installed global.decl/screenshadows.
            filtering_quality: source.filtering_quality,
            directional_light_index: 0,
            offset: shadow_sampling::ShadowOffsetParameters {
                sun_direction: direction,
                use_normal_offset: false,
                use_slope_scale: source.slope_scale,
                use_slope_bias: source.slope_bias,
                slope_post_projection: source.slope_post_projection,
                use_uv_normal_offset: false,
                normal_offset: owner.shader_bias[1],
                bias: owner.shader_bias[0],
                slope_bias: owner.shader_bias[2],
            },
        };
        shadow_sampling::ParallelSamplingUniform::from_owner_receiver(&receiver)?;
        Ok(receiver)
    })();
    match result {
        Ok(receiver) => {
            let Some(revision) = output.revision.checked_add(1) else {
                output.state = shadow_pass::ShadowSceneState::Unavailable(
                    "game frame revision overflow".into(),
                );
                return;
            };
            // Both draw builders publish once before this sole consumer. Move
            // their completed lists only after every fallible check succeeds.
            let mut layers = world.current.take().unwrap().1;
            for (layer, models) in layers.iter_mut().zip(models.current.take().unwrap().1) {
                layer.instances.extend(models);
            }
            layers.push(shadow_pass::ShadowLayer {
                ops: shadow_pass::ShadowLayerOps {
                    depth: shadow_pass::ShadowLoad::Load,
                    stencil: shadow_pass::StencilLoad::Load,
                },
                cache: shadow_pass::ShadowCacheOp::None,
                instances: Vec::new(),
            });
            if last_error.take().is_some()
                || !matches!(output.state, shadow_pass::ShadowSceneState::Ready { .. })
            {
                println!(
                    "Directional atlas frame online: {} layers, {} current draws",
                    layers.len(),
                    layers
                        .iter()
                        .map(|layer| layer.instances.len())
                        .sum::<usize>()
                );
            }
            output.revision = revision;
            output.state = shadow_pass::ShadowSceneState::Ready {
                target_image: owner.target_image.clone(),
                dimensions: owner.dimensions,
                receiver,
                layers: layers.into(),
            };
        }
        Err(error) => {
            if last_error.as_ref() != Some(&error) {
                debug!(target: "dh2::shadows", frame = ?cpu.current.as_ref().map(|frame| frame.frame), "Directional atlas frame pending: {error}");
                *last_error = Some(error.clone());
            }
            output.state = shadow_pass::ShadowSceneState::Unavailable(error);
        }
    }
}

pub(super) fn prepare_model_shadow_instances(
    records: &[(usize, usize)],
    clip: render_shadow::ShadowMatrix,
    hardware_bias: [f32; 3],
    margin: f32,
    dimensions: [u32; 2],
    clocks: &game_clock::GameplayViewClocks,
    sources: &ModelShadowSources,
    placements: &RenderSourcePlacements,
    materials: &ShadowMaterials,
    images: &Assets<Image>,
    vegetation: &VegetationMeshInputs,
    queue: &mut super::scene_queue::ShadowTextureRequests<'_>,
    model_data: Option<&super::model_motion::ModelProbeLighting>,
) -> Result<Vec<shadow_pass::ShadowInstance>, String> {
    let mut instances = Vec::with_capacity(records.len());
    for &(source_id, index) in records {
        let source = &sources.0[source_id];
        if source.flags_18bc & 8 == 0 {
            continue;
        }
        let instance = &queue.instances[index];
        let probe_index = instance.probe_index;
        let mesh = instance.mesh.clone();
        let provenance = instance
            .source
            .ok_or("game model draw lost source provenance")?;
        let inputs = materials
            .map
            .get(&instance.material)
            .ok_or("game model material owner is absent")?
            .as_ref()
            .map_err(Clone::clone)?;
        // CPU declarations9/10 contain skin lanes even when the
        // selected material program does not skin. Bytecode class,
        // not presence of those lanes, owns deformation admission.
        let program = inputs
            .rigid_base_source
            .as_ref()
            .map_err(|error| {
                format!(
                    "game model placement {} ({}): {error}",
                    source.placement,
                    placements
                        .0
                        .get(source.placement)
                        .map(|p| p.resource_path.as_str())
                        .unwrap_or("missing source")
                )
            })?
            .as_ref()
            .ok_or("game admitted model has no resolved default slot10")?;
        let parameters = inputs
            .parameters
            .as_ref()
            .map_err(Clone::clone)?
            .as_ref()
            .ok_or("game model parameter block is absent")?;
        let multiplier = parameters.vector(b"modeldepthhack", None)?[0];
        if !multiplier.is_finite() {
            return Err("game model depth multiplier is non-finite".into());
        }
        let placement = placements
            .0
            .get(source.placement)
            .ok_or("game model placement owner is absent")?;
        let affine =
            render_model::affine_rows(placement.position, placement.rotation, placement.scale);
        let model = [affine[0], affine[1], affine[2], [0.0, 0.0, 0.0, 1.0]];
        let mvp = render_shadow::multiply_rows(clip, model);
        let state = render_model::selected_shadow_model_draw_state(
            inputs.source.shadow_draw_flags49(),
            inputs
                .source
                .main_render_state
                .ok_or("game model MAIN draw state is absent")?,
            hardware_bias,
            margin,
            render_shadow::model_mvp_winding_flipped(&mvp),
        );
        let flipped = if provenance.world_baked {
            placed_direction(placement, Vec3::X)
                .cross(placed_direction(placement, Vec3::Y))
                .dot(placed_direction(placement, Vec3::Z))
                < 0.0
        } else {
            instance.transform.to_matrix().determinant() < 0.0
        };
        let (front_face, cull_mode) = shadow_pipeline::shadow_mesh_raster(&state, !flipped);
        let class = program.class;
        let alpha = if class != shader_cache::CachedRigidShadowClass::Opaque {
            let slot = inputs
                .diffuse_image_slot
                .ok_or("game model cutout has no reference diffuse image")?;
            queue.request_shadow_diffuse(slot);
            let diffuse = queue
                .diffuse_image_handles
                .get(slot)
                .and_then(Option::as_ref)
                .ok_or_else(|| {
                    format!("game model shadow diffuse slot {slot} awaits texture streaming")
                })?;
            if images.get(diffuse).is_none() {
                return Err("game model diffuse asset is not resident".into());
            }
            Some(shadow_pass::ShadowAlphaMaterial {
                diffuse: diffuse.clone(),
                uv_set: if class == shader_cache::CachedRigidShadowClass::VistaAlpha {
                    0
                } else {
                    inputs
                        .world_uv_set
                        .ok_or("game model Layer0 UV selector is absent")?
                },
                uv_scale_bias: if class == shader_cache::CachedRigidShadowClass::VistaAlpha {
                    [1.0, 1.0, 0.0, 0.0]
                } else {
                    parameters.vector(b"layer0_scalebias", None)?
                },
            })
        } else {
            None
        };
        let (program, constants) = if program.skin_influences != 0 {
            let RenderModelSurface::Bmd6 {
                matrix_offset,
                skin_influences,
                ..
            } = provenance.surface
            else {
                return Err("game skin shader has no MD6 vertex source".into());
            };
            if skin_influences != program.skin_influences {
                return Err("game skin stream and selected shader weight counts disagree".into());
            }
            let skinning = source
                .skinning
                .as_ref()
                .ok_or("game skin owner has no palette source")?
                .as_ref()
                .map_err(Clone::clone)?;
            (
                shadow_pass::ShadowProgram::Skinned {
                    influences: program.skin_influences,
                    alpha: alpha.is_some(),
                    dither: program.alpha_dither,
                },
                shadow_pass::ShadowInstanceConstants::Skinned {
                    constants: shadow_pass::skin_shadow_instance_cb(
                        &mvp,
                        matrix_offset,
                        multiplier,
                        alpha.as_ref().map_or([0.0; 4], |alpha| alpha.uv_scale_bias),
                    ),
                    palette: skinning.palette.clone(),
                },
            )
        } else {
            match class {
                shader_cache::CachedRigidShadowClass::Opaque => (
                    shadow_pass::ShadowProgram::RigidOpaque,
                    shadow_pass::ShadowInstanceConstants::Rigid(shadow_pass::shadow_instance_cb(
                        &mvp, multiplier,
                    )),
                ),
                shader_cache::CachedRigidShadowClass::AlphaTested => (
                    shadow_pass::ShadowProgram::RigidAlphaTested,
                    shadow_pass::ShadowInstanceConstants::Rigid(shadow_pass::shadow_instance_cb(
                        &mvp, multiplier,
                    )),
                ),
                shader_cache::CachedRigidShadowClass::VistaAlpha => (
                    shadow_pass::ShadowProgram::RigidVistaAlpha,
                    shadow_pass::ShadowInstanceConstants::Rigid(shadow_pass::shadow_instance_cb(
                        &mvp, multiplier,
                    )),
                ),
                shader_cache::CachedRigidShadowClass::Vegetation => {
                    vegetation
                        .0
                        .get(&mesh.id())
                        .ok_or("game model wind channels are absent")?
                        .as_ref()
                        .map_err(Clone::clone)?;
                    // Initial model constructor selects group0, with
                    // zero model-time offset. Later setter events must
                    // update the actual owner before changing this path.
                    let default_time = clocks
                        .model_local_time(0.0, 4)
                        .ok_or("game initial model clock is unavailable")?;
                    let time = model_data.map_or(default_time, |data| {
                        data.shader_clock(probe_index, default_time)
                    });
                    (
                        shadow_pass::ShadowProgram::Vegetation,
                        shadow_pass::ShadowInstanceConstants::Vegetation(
                            shadow_pass::vegetation_shadow_instance_cb(
                                alpha.as_ref().unwrap().uv_scale_bias,
                                &parameters.vegetation(None)?,
                                &mvp,
                                time,
                                multiplier,
                            ),
                        ),
                    )
                }
            }
        };
        instances.push(shadow_pass::ShadowInstance {
            mesh,
            per_instance_cb: constants,
            program,
            alpha_material: alpha,
            front_face,
            cull_mode,
            draw_state: state,
            stencil_reference: 0,
            scissor: shadow_pipeline::ShadowScissor {
                x: 0,
                y: 0,
                width: dimensions[0],
                height: dimensions[1],
            },
        });
    }
    Ok(instances)
}

/// Preparation reads one immutable frame. Results and texture requests are
/// committed in layer order, retaining the serial first-error boundary.
fn prepare_shadow_layers<T: Send + std::fmt::Debug + PartialEq + 'static>(
    count: usize,
    prepare: impl Fn(usize) -> (Result<T, String>, Vec<usize>) + Sync,
) -> Vec<(Result<T, String>, Vec<usize>)> {
    let parallel = count > 1;
    if !parallel {
        return (0..count).map(prepare).collect();
    }
    let scope_started = std::time::Instant::now();
    let mut jobs = bevy::tasks::ComputeTaskPool::get().scope_with_executor(
        crate::platform::worker_topology::scope_ticks_pool(),
        None,
        |scope| {
            for layer in 0..count {
                let prepare = &prepare;
                scope.spawn(async move {
                    let started = job_times_enabled().then(std::time::Instant::now);
                    if job_times_enabled() {
                        record_job_time("shadow_layer_start_delay", layer, scope_started);
                    }
                    let result = prepare(layer);
                    if let Some(started) = started {
                        record_job_time("shadow_layer", layer, started);
                    }
                    (layer, result)
                });
            }
        },
    );
    jobs.sort_unstable_by_key(|job| job.0);
    jobs.into_iter().map(|(_, result)| result).collect()
}

fn commit_shadow_layers<T>(
    results: Vec<(Result<T, String>, Vec<usize>)>,
    requests: &mut super::scene_queue::ShadowTextureRequests<'_>,
) -> Result<Vec<T>, String> {
    let mut layers = Vec::with_capacity(results.len());
    for (result, slots) in results {
        requests.append_slots(slots);
        layers.push(result?);
    }
    Ok(layers)
}

pub(super) fn prepare_parallel_model_draws(
    cpu: Res<ParallelShadowCpu>,
    owner: Option<Res<ParallelShadowOwner>>,
    sources: Res<ModelShadowSources>,
    placements: Res<RenderSourcePlacements>,
    materials: Res<ShadowMaterials>,
    images: Res<Assets<Image>>,
    vegetation: Res<VegetationMeshInputs>,
    queue: Res<SceneRenderQueue>,
    runtime_surfaces: Res<RuntimeSurfaceCasters>,
    mut commands: Commands,
    mut output: ResMut<ParallelModelDraws>,
    profile: Option<Res<frame_profile::CpuFrameProfile>>,
    model_data: Option<Res<super::model_motion::ModelProbeLighting>>,
) {
    let _span = profile.as_deref().map(|p| p.measure(23));
    output.current = None;
    let (Some(owner), Some(frame)) = (owner, cpu.current.as_ref()) else {
        return;
    };
    let mut shadow_textures = super::scene_queue::ShadowTextureRequests::new(&queue);
    let result = (|| -> Result<Vec<Vec<shadow_pass::ShadowInstance>>, String> {
        let casters = frame
            .models
            .as_ref()
            .ok_or("game model collector has no matching frame")?;
        let count = frame.masks.len();
        if frame.initialized[..count].iter().any(|&ready| !ready) {
            return Err("game model draws await cascade initialization".into());
        }
        let partial = owner.cascade_controls.partial_dynamic_update;
        let preceding = if count >= 2 {
            cpu.prepared.fars[count - 2]
        } else {
            0.0
        };
        let authored = if count >= 2 {
            cpu.prepared.far_state.authored_fars[count - 2]
        } else {
            0.0
        };
        // Native count1 compares BSS zero to a positive subnormal pointer
        // word, so its limited-far predicate is false. For the cutoff, zero
        // is equivalent unless a sort distance is itself positive subnormal.
        if partial
            && count == 1
            && casters.iter().any(|caster| {
                caster.sort_distance > 0.0 && caster.sort_distance < f32::MIN_POSITIVE
            })
        {
            return Err(
                "single-cascade model cutoff is outside the verified normal-distance domain".into(),
            );
        }
        let limited = count > 1 && partial && preceding >= authored;
        let maximum = if partial { authored } else { f32::MAX };
        let results = prepare_shadow_layers(count, |layer| {
            let mut requests = super::scene_queue::ShadowTextureRequests::new(&queue);
            let result = (|| -> Result<Vec<shadow_pass::ShadowInstance>, String> {
                let mut instances = Vec::new();
                if frame.slice_plans[layer].skip
                    || (layer == count - 1 && limited && queue.static_world_model_present)
                {
                    return Ok(instances);
                }
                let cascade = &cpu.prepared.cascades[layer];
                let margin = cascade.depth_offset;
                if !margin.is_finite() {
                    return Err("game directional model clip margin is non-finite".into());
                }
                let clip: [f32; 16] = std::array::from_fn(|i| cascade.clip[i / 4][i % 4]);
                // FUN_140328260 runs separately for both model buckets. Both
                // follow static WORLD cache restoration in the preserve pass;
                // neither model bucket may be saved into the world static cache.
                let runtime_surfaces = runtime_surfaces
                    .current
                    .as_ref()
                    .map(|(_, casters)| casters.as_slice())
                    .unwrap_or(&[]);
                for dynamic in [false, true] {
                    let mut records = Vec::new();
                    let mut keys = Vec::new();
                    // FX systems are static-bucket model casters (201480):
                    // their renderer surfaces sort with the static models.
                    // Their records use the high source range.
                    {
                        for (index, caster) in runtime_surfaces
                            .iter()
                            .enumerate()
                            .filter(|(_, caster)| caster.dynamic == dynamic)
                        {
                            if caster.sort_distance > maximum {
                                continue;
                            }
                            let culled = if margin < 0.0 {
                                render_model::transformed_aabb_clip_cull_at_depth(
                                    &clip,
                                    caster.bounds[0],
                                    caster.bounds[1],
                                    margin,
                                )
                            } else {
                                render_model::transformed_aabb_clip_cull(
                                    &clip,
                                    caster.bounds[0],
                                    caster.bounds[1],
                                )
                            };
                            if culled.culled {
                                continue;
                            }
                            for surface in 0..caster.surfaces.len() {
                                records.push((usize::MAX - index, surface));
                                keys.push(render_model::model_shadow_radial_sort_key(
                                    caster.bounds,
                                    [0.0; 3],
                                ));
                            }
                        }
                    }
                    for caster in casters.iter().filter(|caster| {
                        caster.dynamic == dynamic && caster.sort_distance <= maximum
                    }) {
                        let source = &sources.0[caster.source];
                        let culled = if margin < 0.0 {
                            render_model::transformed_aabb_clip_cull_at_depth(
                                &clip,
                                source.bounds[0],
                                source.bounds[1],
                                margin,
                            )
                        } else {
                            render_model::transformed_aabb_clip_cull(
                                &clip,
                                source.bounds[0],
                                source.bounds[1],
                            )
                        };
                        if culled.culled {
                            continue;
                        }
                        for &index in &caster.instances {
                            records.push((caster.source, index));
                            // Parallel collection passes a null light: the native
                            // fallback DAT_1431af658 is the measured zero vector.
                            keys.push(render_model::model_shadow_radial_sort_key(
                                source.bounds,
                                [0.0; 3],
                            ));
                        }
                    }
                    render_model::sort_model_shadow_records(&mut records, &mut keys)?;
                    let runtime_record =
                        |source: usize| usize::MAX - source < runtime_surfaces.len();
                    let mut at = 0;
                    while at < records.len() {
                        let end = records[at..]
                            .iter()
                            .position(|&(source, _)| {
                                runtime_record(source) != runtime_record(records[at].0)
                            })
                            .map_or(records.len(), |offset| at + offset);
                        if runtime_record(records[at].0) {
                            instances.extend(prepare_runtime_surface_shadows(
                                records[at..end].iter().map(|&(source, surface)| {
                                    &runtime_surfaces[usize::MAX - source].surfaces[surface]
                                }),
                                cascade.clip,
                                owner.hardware_bias,
                                margin,
                                [owner.dimensions.width, owner.dimensions.height],
                                &frame.clocks,
                                &materials,
                                &images,
                                &vegetation,
                                &mut requests,
                            )?);
                        } else {
                            instances.extend(prepare_model_shadow_instances(
                                &records[at..end],
                                cascade.clip,
                                owner.hardware_bias,
                                margin,
                                [owner.dimensions.width, owner.dimensions.height],
                                &frame.clocks,
                                &sources,
                                &placements,
                                &materials,
                                &images,
                                &vegetation,
                                &mut requests,
                                model_data.as_deref(),
                            )?);
                        }
                        at = end;
                    }
                }
                Ok(instances)
            })();
            (result, requests.into_slots())
        });
        commit_shadow_layers(results, &mut shadow_textures)
    })();
    shadow_textures.submit(&mut commands);
    match result {
        Ok(layers) => {
            if output.last_error.take().is_some() || !output.reported {
                info!(target: "dh2::shadows", frame = frame.frame,
                    "Model shadow submissions online: {} draws",
                    layers.iter().map(Vec::len).sum::<usize>()
                );
                output.reported = true;
            }
            output.current = Some((frame.frame, layers));
        }
        Err(error) => {
            if output.last_error.as_ref() != Some(&error) {
                debug!(target: "dh2::shadows", frame = frame.frame, "Model shadow submissions pending: {error}");
                output.last_error = Some(error);
            }
        }
    }
}

pub(super) fn prepare_parallel_world_draws(
    cpu: Res<ParallelShadowCpu>,
    owner: Option<Res<ParallelShadowOwner>>,
    scene: Res<SceneData>,
    sources: Res<WorldShadowMeshSources>,
    materials: Res<ShadowMaterials>,
    meshes: Res<Assets<Mesh>>,
    images: Res<Assets<Image>>,
    queue: Res<SceneRenderQueue>,
    mut commands: Commands,
    live_buffers: Res<Assets<ShaderBuffer>>,
    mut draws: ResMut<ParallelWorldDraws>,
    profile: Option<Res<frame_profile::CpuFrameProfile>>,
    matrix_bank: Res<super::world_instances::WorldMatrices>,
) {
    let _span = profile.as_deref().map(|p| p.measure(22));
    draws.current = None;
    let (Some(owner), Some(frame)) = (owner, cpu.current.as_ref()) else {
        return;
    };
    let mut shadow_textures = super::scene_queue::ShadowTextureRequests::new(&queue);
    // bevy_backend: buffer writes are staged and committed by
    // commit_shadow_buffer_writes, so local shadow preparation can run beside.
    let mut buffers =
        crate::rendering::bevy_backend::asset_preparation::DeferredAssets::new(&live_buffers);
    let admission =
        super::shadow_preparation::WorldShadowAdmission::new(&scene.world, &sources, &materials);

    let result = (|| -> Result<Vec<shadow_pass::ShadowLayer>, String> {
        let count = frame.masks.len();
        if frame.initialized[..count].iter().any(|&ready| !ready) {
            return Err("game world draws await initialized cascade projections".into());
        }
        if draws.static_layers.len() != count {
            draws.static_layers = (0..count).map(|_| None).collect();
        }
        draws.uploads.resize_with(count, Vec::new);
        draws.static_uploads.resize_with(count, Vec::new);
        // The immutable BWM matrix bank is shared; it is recorded below only
        // when every layer resolved.
        let matrices = draws.matrices.clone().or_else(|| matrix_bank.handle());
        let (static_layers, uploads, static_uploads) =
            (&draws.static_layers, &draws.uploads, &draws.static_uploads);
        // bevy_backend: each layer is prepared and then built in its own
        // compute-pool job, with its own staged buffer writes and a copy of its
        // upload cache. Texture requests and errors are committed in layer
        // order below; a failed layer discards every build, so failed
        // preparation still owns no transient GPU buffers.
        type Built = (
            u32,
            shadow_pass::ShadowLayer,
            Option<Vec<super::shadow_preparation::WorldShadowUpload>>,
        );
        let prepare_layer = |layer: usize| {
            let mut requests = super::scene_queue::ShadowTextureRequests::new(&queue);
            let mut writes = crate::rendering::bevy_backend::asset_preparation::DeferredAssets::new(
                &live_buffers,
            );
            let result = (|| -> Result<Option<Built>, String> {
                let plan = frame.slice_plans[layer];
                if plan.skip {
                    return Ok(None);
                }
                let cached = plan.write_static_cache || plan.reuse_static_cache;
                let (mask, clip, time, generation) = if cached {
                    let retained = frame.static_frames[layer].as_ref().ok_or_else(|| {
                        format!("game layer {layer} has no retained static source frame")
                    })?;
                    (
                        &retained.mask,
                        &retained.clip,
                        retained.local_time,
                        Some(retained.frame),
                    )
                } else {
                    (
                        &frame.masks[layer],
                        &cpu.prepared.cascades[layer].clip,
                        frame.local_time,
                        None,
                    )
                };
                if let Some(generation) = generation {
                    if let Some((_, stored)) = static_layers[layer]
                        .as_ref()
                        .filter(|(old, _)| *old == generation)
                    {
                        // A reused layer is the stored entry of this same
                        // generation, whose cache op was set when it was stored.
                        return Ok(Some((generation, stored.clone(), None)));
                    }
                }
                let prepared =
                    super::shadow_preparation::prepare_world_shadow_masks_with_admission(
                        &owner.world_draw_settings(),
                        &admission,
                        &meshes,
                        &images,
                        &mut requests,
                        &[super::shadow_preparation::WorldShadowSelection::Mask(mask)],
                        clip,
                        Some(time),
                        None,
                    )?;
                let build_started = job_times_enabled().then(std::time::Instant::now);
                let mut layer_uploads = if cached {
                    static_uploads[layer].clone()
                } else {
                    uploads[layer].clone()
                };
                let built = super::shadow_preparation::build_world_shadow_layer(
                    prepared,
                    matrices.as_ref(),
                    owner.dimensions,
                    &mut writes,
                    Some(&mut layer_uploads),
                );
                if let Some(started) = build_started {
                    record_job_time("world_build", layer, started);
                }
                Ok(Some((
                    generation.unwrap_or(frame.frame),
                    built,
                    Some(layer_uploads),
                )))
            })();
            (result, requests.into_slots(), writes.into_writes())
        };
        let scope_started = std::time::Instant::now();
        let mut jobs = if count > 1 {
            let prepare_layer = &prepare_layer;
            bevy::tasks::ComputeTaskPool::get().scope_with_executor(
                crate::platform::worker_topology::scope_ticks_pool(),
                None,
                |scope| {
                    for layer in 0..count {
                        scope.spawn(async move {
                            let started = job_times_enabled().then(std::time::Instant::now);
                            if job_times_enabled() {
                                record_job_time("shadow_layer_start_delay", layer, scope_started);
                            }
                            let result = prepare_layer(layer);
                            if let Some(started) = started {
                                record_job_time("shadow_layer", layer, started);
                            }
                            (layer, result)
                        });
                    }
                },
            )
        } else {
            (0..count)
                .map(|layer| (layer, prepare_layer(layer)))
                .collect()
        };
        jobs.sort_unstable_by_key(|job| job.0);
        let mut resolved = Vec::with_capacity(count);
        for (_, (result, slots, writes)) in jobs {
            shadow_textures.append_slots(slots);
            resolved.push((result?, writes));
        }
        draws.matrices = matrices;
        let mut layers = Vec::with_capacity(count);
        for (layer, (built, writes)) in resolved.into_iter().enumerate() {
            let Some((generation, mut built, layer_uploads)) = built else {
                layers.push(shadow_pass::ShadowLayer {
                    ops: shadow_pass::ShadowLayerOps {
                        depth: shadow_pass::ShadowLoad::Load,
                        stencil: shadow_pass::StencilLoad::Load,
                    },
                    cache: shadow_pass::ShadowCacheOp::None,
                    instances: Vec::new(),
                });
                continue;
            };
            buffers.merge(writes);
            let cached = frame.slice_plans[layer].write_static_cache
                || frame.slice_plans[layer].reuse_static_cache;
            if let Some(layer_uploads) = layer_uploads {
                if cached {
                    draws.static_uploads[layer] = layer_uploads;
                } else {
                    draws.uploads[layer] = layer_uploads;
                }
                if cached {
                    built.cache = shadow_pass::ShadowCacheOp::Retained {
                        generation: u64::from(generation),
                        static_instances: built.instances.len(),
                    };
                    draws.static_layers[layer] = Some((generation, built.clone()));
                }
            }
            layers.push(built);
        }
        Ok(layers)
    })();
    shadow_textures.submit(&mut commands);
    draws.buffer_writes = Some(buffers.into_writes());
    match result {
        Ok(layers) => {
            if draws.last_error.take().is_some() {
                info!(target: "dh2::shadows", frame = frame.frame,
                    "Parallel BWM submissions online: {} cascades, {} draws",
                    layers.len(),
                    layers
                        .iter()
                        .map(|layer| layer.instances.len())
                        .sum::<usize>()
                );
            }
            draws.current = Some((frame.frame, layers));
        }
        Err(error) => {
            if draws.last_error.as_ref() != Some(&error) {
                debug!(target: "dh2::shadows", frame = frame.frame, "Parallel BWM submissions pending: {error}");
                draws.last_error = Some(error);
            }
        }
    }
}

pub(super) fn prepare_parallel_shadow_cpu(
    owner: Option<Res<ParallelShadowOwner>>,
    scene: Res<SceneData>,
    queue: Res<SceneRenderQueue>,
    world: Option<Res<TomeWorld>>,
    caster_world: Option<Res<ShadowCasterWorld>>,
    model_bounds: (
        Res<ShadowModelBoundsSources>,
        Option<Res<super::world_models::WorldModelShadowBounds>>,
    ),
    retired: Option<Res<super::interaction_focus::RetiredPlacements>>,
    cameras: Query<(&Camera, &Transform, &Projection), With<Camera3d>>,
    coarse: Res<coarse_depth::CoarseDepthMailbox>,
    frame_count: Res<bevy::diagnostic::FrameCount>,
    settings: Res<ViewSettings>,
    clocks: Res<game_clock_runtime::GameplayViewClock>,
    model_frame: Res<ModelCasterFrame>,
    mut cpu: ResMut<ParallelShadowCpu>,
    profile: Option<Res<frame_profile::CpuFrameProfile>>,
) {
    let _span = profile.as_deref().map(|p| p.measure(21));
    if let Some(previous) = cpu.current.take() {
        cpu.recycled_masks = previous.masks;
    }
    cpu.adaptive_input = None;
    let Some(owner) = owner else {
        return;
    };
    let source_versions = (
        world.as_ref().map_or(0, |world| world.last_changed().get()),
        caster_world
            .as_ref()
            .map_or(0, |world| world.last_changed().get()),
    );
    let result = (|| -> Result<ParallelCasterFrame, String> {
        let world = world
            .as_deref()
            .ok_or("game caster gather has no Tome owner")?;
        let caster_world = caster_world
            .as_deref()
            .ok_or("game caster Tome cache is unavailable")?;
        let (camera, transform, projection) = cameras.single().map_err(|e| e.to_string())?;
        let host_projection = projection;
        let Projection::Custom(custom) = projection else {
            return Err(
                "game cascade fitting requires the reference finite camera projection".into(),
            );
        };
        let projection = custom
            .get::<camera_projection::GameProjection>()
            .ok_or("game gameplay projection type is unavailable")?;
        let camera_projection = projection.rows();
        let mut inverse_projection = [[0.0; 4]; 4];
        if !render_shadow::invert_rows(&camera_projection, &mut inverse_projection) {
            return Err("game gameplay projection is singular".into());
        }
        let pose = game_pose_from_view_transform(transform);
        let authored_shadow_near = cpu.shadow_extent.update(
            scene
                .environment_render_parameters
                .as_ref()
                .ok_or("shadow environment is unavailable")?,
            scene.environment_blend_duration,
            &scene.area_environments,
            view_to_game(transform.translation),
            "env/shadow/parallelLightExtend",
            clocks.view_shader_times(owner.source_flag_04)?.world_time[1],
        )?;
        let shadow_near =
            authored_shadow_near.max(scene.rewrite_shadow_settings.minimum_sun_caster_extent);
        if cpu.last_shadow_extent.map(f32::to_bits) != Some(authored_shadow_near.to_bits()) {
            let position = view_to_game(transform.translation);
            let areas: Vec<_> = scene
                .area_environments
                .iter()
                .filter(|area| area.contains(position))
                .map(|area| area.id.as_str())
                .collect();
            info!(target: "dh2::shadows", frame = frame_count.0, ?position, ?areas,
                previous = ?cpu.last_shadow_extent, authored = authored_shadow_near,
                applied = shadow_near, "Caster extent changed");
            cpu.last_shadow_extent = Some(authored_shadow_near);
        }
        let camera_view = tome::render_query_base_rows(Mat4::IDENTITY.to_cols_array_2d(), pose);
        let count = owner
            .dimensions
            .layers
            .checked_sub(1)
            .filter(|count| (1..=4).contains(count))
            .ok_or("game atlas has no cascade layers")? as usize;
        let controls = owner.cascade_controls;
        let effective_far = if controls.tighten_parallel_shadows {
            let snapshot = coarse
                .latest()?
                .ok_or("game adaptive GPU depth has not mapped yet")?;
            let viewport = camera
                .physical_viewport_size()
                .ok_or("game camera has no viewport")?;
            if snapshot.metadata.source_extent != [viewport.x, viewport.y] {
                return Err("game adaptive GPU depth awaits the resized camera target".into());
            }
            // For count1 the preceding relocated pointer's high word is a
            // positive subnormal. Its projected threshold exceeds every
            // finite D24 sample in [0,1]; zero projects to +infinity and
            // selects exactly the same points. Native probe cases cover both
            // Win64 address-word extremes. Reject inputs outside that domain.
            let previous_reference = if count == 1 {
                if snapshot
                    .pixels
                    .iter()
                    .any(|pixel| !(0.0..=1.0).contains(&pixel[1]))
                {
                    return Err(
                        "single-cascade adaptive depth is outside the verified D24 domain".into(),
                    );
                }
                0.0
            } else {
                cpu.prepared.far_state.authored_fars[count - 2]
            };
            let depths = Box::new(std::array::from_fn(|i| snapshot.pixels[i][1]));
            let reference_interval = [
                previous_reference,
                cpu.prepared.far_state.authored_fars[count - 1],
            ];
            let effective_far = render_shadow::adaptive_directional_far(
                true,
                &camera_projection,
                &inverse_projection,
                reference_interval,
                Some(&depths),
            )?;
            cpu.adaptive_input = Some(AdaptiveShadowInput {
                frame: frame_count.0,
                snapshot,
                projection: camera_projection,
                inverse_projection,
                reference_interval,
                effective_far,
            });
            effective_far
        } else {
            -1.0
        };
        let reset_frame = *cpu.reset_frame.get_or_insert(frame_count.0);
        let far_input = render_shadow::CascadeFarInput {
            parsed_authored_fars: Some(owner.cascade_fars),
            camera_near: projection.near,
            camera_far: projection.far,
            view_translation: [camera_view[0][3], camera_view[1][3], camera_view[2][3]],
            view_flag_3a69: render_shadow::prepared_shadow_view_flag(
                render_shadow::RESET_VIEW_SHADOW_FLAG,
                frame_count.0,
                reset_frame,
            ),
            slice_nears: cpu.prepared.fars,
            count,
            effective_far,
            adaptive: controls.partial_dynamic_update,
            partial_slice_updates: controls.partial_slice_update,
            partial_pass: queue.static_world_model_present,
            frame: frame_count.0,
        };
        let environment = scene
            .environment_lighting
            .ok_or("game shadow sun is unavailable")?;
        let toward_sun = render_shadow::environment_sun_direction(
            environment
                .sun_theta_degrees
                .ok_or("game sun theta is unavailable")?,
            environment
                .sun_phi_degrees
                .ok_or("game sun phi is unavailable")?,
        );
        let previous = cpu.prepared.fars;
        let fit_span = profile.as_deref().map(|p| p.measure(38));
        let refreshed = cpu.prepared.prepare(
            &far_input,
            &render_shadow::DirectionalProjectionInput {
                camera_projection,
                camera_view,
                renderer_sun_direction: toward_sun,
                camera_near: projection.near,
                shadow_near,
                fars: previous,
                authored_fars: owner.cascade_fars,
                count,
                resolution: owner.dimensions.width as i32,
                static_world_model_present: queue.static_world_model_present,
                alternating: controls.partial_slice_update,
                frame_counter: frame_count.0 as i32,
                force_first: controls.tighten_parallel_shadows,
            },
        )?;
        drop(fit_span);
        for (initialized, refreshed) in cpu.initialized.iter_mut().zip(refreshed) {
            *initialized |= refreshed;
        }
        let local_time = clocks.view_shader_times(owner.source_flag_04)?.local_time;
        let model_clocks = *clocks.clocks().map_err(str::to_owned)?;
        let models = model_frame
            .current
            .as_ref()
            .filter(|(frame, _)| *frame == frame_count.0)
            .map(|(_, models)| models.clone());
        let ordinary = queue
            .shadow_ordinary_query
            .as_ref()
            .and_then(|output| output.state.as_ref())
            .ok_or("game receiver has no valid merged ordinary query")?;
        let depth = ordinary
            .depth_grid
            .as_deref()
            .ok_or("game ordinary query has no depth grid")?;
        let viewport = camera
            .physical_viewport_size()
            .ok_or("game camera has no viewport")?;
        let scale = view_distance_scale(host_projection, viewport, Some(&settings))?;
        let distance = (scale != 1.0).then_some(ShadowDistanceDescriptor {
            center: [0.0; 3],
            radius: scale,
            override_center: false,
        });
        let mut dynamic_bounds = model_bounds.0.active_bounds(&queue, retired.as_deref())?;
        if let Some(models) = &model_bounds.1 {
            dynamic_bounds.extend(models.0.iter().copied());
        }
        let ray = toward_sun.map(|value| f32::from_bits(value.to_bits() ^ 0x8000_0000));
        let mut depth_projection = ReceiverDepthProjection {
            receiver_rows: [[0.0; 4]; 4],
            transposed_rows: [[0.0; 4]; 4],
            mask: Box::new([0; 128 * 128]),
        };
        let receiver_span = profile.as_deref().map(|p| p.measure(39));
        let receiver = shadow_receiver::initialize_receiver(
            shadow_receiver::ReceiverInput {
                flags: 0,
                camera_clip_rows: ordinary.render_rows,
                camera_position: ordinary.camera_point,
                ray_direction: ray,
                maximum_depth: Some(ordinary.maximum_depth),
                maximum_distance: cpu.prepared.receiver_maximum_distance(count)?,
                world_bounds: tome::global_bounds(&world.bytes)?,
                dynamic_bounds: &dynamic_bounds,
                ordinary_depth: depth,
            },
            &mut depth_projection,
        )?;
        drop(receiver_span);
        if cpu.masks.is_none() {
            cpu.masks = Some(ShadowInstanceMasks::new(
                scene.world.visibility.len(),
                count,
            ));
            cpu.static_frames = (0..count).map(|_| None).collect();
        }
        cpu.masks.as_mut().unwrap().clear();
        if receiver.status == shadow_receiver::ReceiverStatus::Initialized {
            // An uninitialized, skipped slice cannot contribute a submission.
            // Prune only those independent tests, then restore physical bits.
            let active: Vec<usize> = (0..count).filter(|&index| cpu.initialized[index]).collect();
            if active.is_empty() {
                return Err("game cascade initialization is pending".into());
            }
            let cascades = active
                .iter()
                .map(|&index| {
                    ShadowFrustumQuery::from_projection_rows(
                        cpu.prepared.cascades[index].caster_clip,
                    )
                })
                .collect::<Result<Vec<_>, _>>()?;
            if cpu.gather_count != active.len() {
                cpu.gather = (0..8)
                    .map(|_| {
                        GlobalShadowCasterScratch::new(caster_world.0.object_count(), active.len())
                    })
                    .collect();
                cpu.gather_count = active.len();
            }
            let cascades = cascades
                .iter()
                .map(ShadowFrustumQuery::as_receiver)
                .collect::<Vec<_>>();
            let planes: Vec<usize> = (0..receiver.plane_count).collect();
            let primary =
                ShadowReceiverState::from_planes(&receiver.planes[..receiver.plane_count], &planes);
            let direction = CasterDirection::from_receiver_direction(ray)?;
            // 330c10 dispatches eight gatherCaster jobs (32a690), each with
            // independent TLS scratch. Preserve their exact aligned ranges,
            // then merge in job order before the native parent suppression.
            let object_distance =
                ShadowObjectDistanceQuery::from_descriptor(ordinary.camera_point, distance);
            let gather_span = profile.as_deref().map(|p| p.measure(40));
            let common_input = GlobalShadowCasterInput {
                source: &world.bytes,
                primary,
                cascades: &cascades,
                distance: object_distance,
                direction,
                depth: Some(&depth_projection),
                job: 0,
                jobs: 8,
            };
            let key = query_cache::CasterQueryKey::new(
                common_input,
                source_versions,
                &caster_world.0 as *const _ as usize,
                &active,
            );
            if let Some(cached) = cpu.gather_cache.get(&key) {
                for hits in cached.iter() {
                    cpu.masks
                        .as_mut()
                        .unwrap()
                        .publish(hits, &scene.world.tome_object_instances)?;
                }
            } else {
                let gather_scope_started = std::time::Instant::now();
                // bevy_backend: 330c10 gives each of its eight gatherCaster
                // jobs one contiguous aligned range; spatially clustered
                // casters left them at 0.3-0.9 ms. Here the eight workers
                // (the waiting caller first) pull 32 smaller contiguous
                // aligned ranges from a shared counter, which keeps each
                // range's memory locality and balances the work. Hits are
                // merged in range order and only set mask bytes, so the
                // published masks do not depend on the split.
                const GATHER_CHUNKS: usize = 32;
                // Logical-to-physical cascade bits for every logical mask the
                // active cascades can produce (same fold, evaluated once).
                let remap = |logical: u32| {
                    active
                        .iter()
                        .enumerate()
                        .fold(0, |mask, (index, &physical)| {
                            mask | if logical & (1u32 << index) != 0 {
                                1u32 << physical
                            } else {
                                0
                            }
                        })
                };
                let table: Vec<u32> = if active.len() <= 8 {
                    (0..1u32 << active.len()).map(remap).collect()
                } else {
                    Vec::new()
                };
                let (remap, table) = (&remap, &table);
                let to_physical =
                    move |hits: &mut [crate::tome::shadow_caster::GlobalShadowCasterHit]| {
                        for hit in hits {
                            hit.cascade_mask = table
                                .get(hit.cascade_mask as usize)
                                .copied()
                                .unwrap_or_else(|| remap(hit.cascade_mask));
                        }
                    };
                // bevy_backend: workers remap their own hits and hand each
                // range to the waiting caller, which publishes it into the
                // masks while the others still gather. Publication only sets
                // mask bytes, so arrival order does not change the masks;
                // results and errors are still taken in range order below.
                let next_chunk = std::sync::atomic::AtomicUsize::new(0);
                let (sender, receiver) = std::sync::mpsc::channel::<(
                    usize,
                    Result<Vec<crate::tome::shadow_caster::GlobalShadowCasterHit>, String>,
                )>();
                let tome_object_instances = &scene.world.tome_object_instances;
                let ParallelShadowCpu { gather, masks, .. } = &mut *cpu;
                let masks = masks.as_mut().unwrap();
                let mut receiver = Some(receiver);
                let mut sender = Some(sender);
                let workers = bevy::tasks::ComputeTaskPool::get().scope_with_executor(
                    crate::platform::worker_topology::scope_ticks_pool(),
                    None,
                    |scope| {
                        let mut masks = Some(masks);
                        for (worker, scratch) in gather.iter_mut().enumerate() {
                            let caster_tome = &caster_world.0;
                            let next_chunk = &next_chunk;
                            let to_physical = &to_physical;
                            // The caller publishes and holds no sender, so its
                            // receive loop ends when every other worker is done.
                            let publisher = (worker == 0)
                                .then(|| (masks.take().unwrap(), receiver.take().unwrap()));
                            let sender = (worker != 0).then(|| sender.as_ref().unwrap().clone());
                            let task = async move {
                                let worker_started = std::time::Instant::now();
                                if job_times_enabled() {
                                    record_job_time(
                                        "gather_start_delay",
                                        worker,
                                        gather_scope_started,
                                    );
                                }
                                let mut own = Vec::new();
                                loop {
                                    let chunk = next_chunk
                                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                    if chunk >= GATHER_CHUNKS {
                                        break;
                                    }
                                    let result = scratch
                                        .gather(
                                            caster_tome,
                                            &GlobalShadowCasterInput {
                                                job: chunk as u32,
                                                jobs: GATHER_CHUNKS as u32,
                                                ..common_input
                                            },
                                        )
                                        .map(|hits| {
                                            let mut hits = hits.to_vec();
                                            to_physical(&mut hits);
                                            hits
                                        });
                                    match &sender {
                                        Some(sender) => {
                                            let _ = sender.send((chunk, result));
                                        }
                                        None => own.push((chunk, result)),
                                    }
                                }
                                drop(sender);
                                if job_times_enabled() {
                                    record_job_time("caster_gather", worker, worker_started);
                                }
                                let gathered_nanos = worker_started.elapsed().as_nanos() as u64;
                                // (range, gather result, publication result)
                                let mut published = Vec::new();
                                if let Some((masks, receiver)) = publisher {
                                    let mut publish = |chunk: usize,
                                                       result: Result<
                                        Vec<crate::tome::shadow_caster::GlobalShadowCasterHit>,
                                        String,
                                    >| {
                                        let outcome = match &result {
                                            Ok(hits) => masks.publish(hits, tome_object_instances),
                                            Err(_) => Ok(()),
                                        };
                                        published.push((chunk, result, outcome));
                                    };
                                    for (chunk, result) in own {
                                        publish(chunk, result);
                                    }
                                    for (chunk, result) in receiver.iter() {
                                        publish(chunk, result);
                                    }
                                }
                                (published, gathered_nanos)
                            };
                            if worker == 0 {
                                scope.spawn_on_scope(task);
                            } else {
                                scope.spawn(task);
                            }
                        }
                        drop(sender.take());
                    },
                );
                if job_times_enabled() {
                    record_job_time("gather_scope", 0, gather_scope_started);
                }
                cpu.gather_job_nanos = workers.iter().map(|(_, nanos)| *nanos).collect();
                let mut gathered: Vec<_> =
                    workers.into_iter().flat_map(|(parts, _)| parts).collect();
                gathered.sort_by_key(|(job, _, _)| *job);
                if gathered.len() != GATHER_CHUNKS {
                    return Err("caster gather lost a range result".into());
                }
                let merge_started = job_times_enabled().then(std::time::Instant::now);
                let mut physical_results = Vec::with_capacity(gathered.len());
                for (_, result, published) in gathered {
                    let hits = result?;
                    published?;
                    physical_results.push(hits);
                }
                if let Some(started) = merge_started {
                    record_job_time("gather_merge", 0, started);
                }
                cpu.gather_cache.store(key, Arc::new(physical_results));
            }
            drop(gather_span);
            cpu.masks.as_mut().unwrap().suppress_parents(
                scene
                    .world
                    .visibility_groups
                    .iter()
                    .map(|group| (group.parent, group.children.as_slice())),
            )?;
        }
        if cpu.world_query.is_none() {
            cpu.world_query = Some(scene.world.spatial_query());
            cpu.projection_cache.clear();
        }
        let broad_span = profile.as_deref().map(|p| p.measure(41));
        cpu.projection_cache.resize_with(count, Default::default);
        for layer in 0..count {
            if cpu.initialized[layer] {
                let cascade = &cpu.prepared.cascades[layer];
                let clip = cascade.clip;
                let margin = cascade.depth_offset;
                let ParallelShadowCpu {
                    world_query,
                    projection_cache,
                    ..
                } = &mut *cpu;
                let broad = projection_cache[layer].query(clip, margin, false, || {
                    world_query
                        .as_ref()
                        .unwrap()
                        .query_projection(&clip, margin)
                });
                cpu.masks
                    .as_mut()
                    .unwrap()
                    .intersect_world_query(layer, &broad)?;
            }
        }
        drop(broad_span);
        let slice_plans: Vec<_> = (0..count)
            .map(|layer| {
                render_shadow::parallel_shadow_slice_plan(
                    &render_shadow::ParallelShadowSliceInput {
                        layer,
                        count,
                        camera_near: projection.near,
                        fars: cpu.prepared.fars,
                        // The one-cascade planner never consumes a count-2 prefix:
                        // layer0 always updates and has no static-cache entry.
                        previous_penultimate: if count >= 2 {
                            cpu.prepared.fars[count - 2]
                        } else {
                            0.0
                        },
                        authored_penultimate: if count >= 2 {
                            cpu.prepared.far_state.authored_fars[count - 2]
                        } else {
                            0.0
                        },
                        partial_dynamic: controls.partial_dynamic_update,
                        partial_slices: controls.partial_slice_update,
                        static_world_model_present: queue.static_world_model_present,
                        frame: frame_count.0,
                        preserve_depth_pass: false,
                    },
                )
            })
            .collect();
        for (layer, plan) in slice_plans.iter().enumerate() {
            if plan.write_static_cache && cpu.initialized[layer] {
                cpu.static_frames[layer] = Some(Arc::new(StaticShadowFrame {
                    frame: frame_count.0,
                    mask: cpu.masks.as_ref().unwrap().masks()[layer].clone(),
                    clip: cpu.prepared.cascades[layer].clip,
                    local_time,
                }));
            }
        }
        let recycled = std::mem::take(&mut cpu.recycled_masks);
        let masks = cpu.masks.as_mut().unwrap().publish_masks(recycled);
        Ok(ParallelCasterFrame {
            frame: frame_count.0,
            masks,
            slice_plans,
            camera_view,
            initialized: cpu.initialized,
            static_frames: cpu.static_frames.clone(),
            local_time,
            models,
            clocks: model_clocks,
        })
    })();
    match result {
        Ok(frame) => {
            if cpu.last_error.take().is_some() {
                info!(target: "dh2::shadows", frame = frame.frame,
                    "Parallel CPU frame online: {} cascades, {} world caster selections",
                    frame.masks.len(),
                    frame
                        .masks
                        .iter()
                        .flatten()
                        .filter(|&&mask| mask != 0)
                        .count()
                );
            }
            cpu.current = Some(frame);
        }
        Err(error) => {
            if cpu.last_error.as_ref() != Some(&error) {
                debug!(target: "dh2::shadows", frame = frame_count.0,
                    extent = ?cpu.last_shadow_extent, "Parallel CPU frame pending: {error}");
                cpu.last_error = Some(error);
            }
        }
    }
}

/// debug_: DH2_DEBUG_JOB_TIMES=1 prints the mean duration of each parallel
/// shadow job (per layer / per gather slice) every 300 frames, to expose
/// imbalance between jobs that run in one scope.
fn job_times_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| crate::env_is!("DH2_DEBUG_JOB_TIMES", "1"))
}
fn record_job_time(kind: &'static str, index: usize, started: std::time::Instant) {
    static TIMES: std::sync::Mutex<Option<hashbrown::HashMap<(&'static str, usize), (u64, u64)>>> =
        std::sync::Mutex::new(None);
    let nanos = started.elapsed().as_nanos() as u64;
    let mut times = TIMES.lock().unwrap();
    let times = times.get_or_insert_with(Default::default);
    let entry = times.entry((kind, index)).or_default();
    entry.0 += nanos;
    entry.1 += 1;
    if index == 0 && entry.1 % 300 == 0 {
        let mut rows: Vec<_> = times
            .iter()
            .filter(|((k, _), _)| *k == kind)
            .map(|((_, i), (sum, n))| (*i, *sum as f64 / *n as f64 / 1e6))
            .collect();
        rows.sort_by_key(|row| row.0);
        eprintln!(
            "JOB_TIMES {kind} {}",
            rows.iter()
                .map(|(i, ms)| format!("{i}:{ms:.3}"))
                .collect::<Vec<_>>()
                .join(" ")
        );
        times.retain(|(k, _), _| *k != kind);
    }
}
