//! Desktop client composition and application systems.
use std::{
    collections::{BTreeMap, VecDeque},
    env, fs,
    path::PathBuf,
    sync::{
        mpsc::{self, Receiver},
        Arc, Mutex,
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};

// Fixed-seed foldhash maps (Bevy's): std's SipHash was a measurable share
// of per-frame instance and material lookups.
use bevy::platform::collections::{HashMap, HashSet};
use bevy::{
    app::AppExit,
    asset::{AssetId, RenderAssetUsages},
    camera::{primitives::Aabb, visibility::VisibilitySystems, Projection},
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    input::mouse::AccumulatedMouseMotion,
    light::{
        CascadeShadowConfigBuilder, DirectionalLightShadowMap, PointLightShadowMap, RectLight,
    },
    mesh::{Indices, MeshTag, MeshVertexAttribute, MeshVertexBufferLayoutRef},
    pbr::{
        ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
        MaterialPlugin,
    },
    render::{
        render_asset::RenderAssets,
        render_resource::{
            AsBindGroup, Extent3d, PrimitiveTopology, RenderPipelineDescriptor,
            SpecializedMeshPipelineError, TexelCopyBufferLayout, TextureDimension, TextureFormat,
            VertexFormat,
        },
        renderer::{RenderDevice, RenderQueue},
        storage::ShaderBuffer,
        texture::GpuImage,
        view::screenshot::{save_to_disk, Screenshot},
        Render, RenderApp, RenderSystems,
    },
    shader::{Shader, ShaderRef},
    window::{CursorGrabMode, CursorOptions},
};

use crate::{
    archive, auto_exposure, bmd6, bmodel, camera_projection, coarse_depth, edge_skeleton, entities,
    frame_profile, game_clock, game_clock_runtime, game_settings, local_caster_query,
    local_shadow_cache, material, material_surface, navigation, physworld, probe_lighting,
    render_light, render_model, render_program, render_shadow, render_state, screen_shadow_pass,
    screen_shadow_pipeline, shader_cache, shadow_pass, shadow_pipeline, shadow_receiver,
    shadow_sampling, surface_gpu, texture, tiled_lighting, tome, worker_topology, world_mesh,
};

mod area_lights;
mod environment_reflection;
mod faction_component;
mod fog_lights;
mod fx_lifecycle_diagnostics;
mod gameplay_action_diagnostics;
mod graph_materials;
mod joint_frames;
mod load_timing;
mod local_shadow_updates;
pub(crate) mod machinery;
mod model_motion;
mod particle_surface;
mod particle_view;
mod preparation_diagnostics;
mod resident_images;
mod resource_diagnostics;
mod runtime_lifecycle_diagnostics;
mod scene_acquisition_diagnostics;
mod ui_lifecycle_diagnostics;
pub use preparation_diagnostics::{inspect_cpu_preparation, inspect_ui_bitmap_ownership};
pub use runtime_lifecycle_diagnostics::inspect_runtime_lifecycles;
pub use scene_acquisition_diagnostics::{
    inspect_scene_gpu_resources, inspect_scene_preparation, inspect_scene_publication,
};
mod common_model_meshes;
mod level_lifetime;
mod loading_fade;
mod scene_preparation;
mod setup_commands;
pub use loading_screen::request_level;
mod interaction_focus;
mod interactions;
mod journal_movie;
mod physics_scene;
mod physics_skinning;
mod readable_movie;
mod runtime_fx_images;
mod shadow_diagnostics;
mod shadow_updates;
mod skin_publication;
mod state;
mod time_sync;
mod usable_animation;
mod usable_effects;
mod water_objects;
mod water_scene;
mod world_instances;
use state::{
    BenchmarkSeconds, CoordinateOverlay, DecalMaterial, FocusTarget, FocusTargets,
    FrameRateOverlay, LocalLightCull, LocalLightCullEnabled, LocalLightCullStats,
    LocalLightSphereBatch, MaterialHandle, NavigationWorld, ProbeMaterial, RenderInstance,
    RenderInstanceSource, RenderModelSurface, RenderSourcePlacements, ResolvedMaterial, SceneData,
    ShadowCasterWorld, SnapshotPath, StreamingDiagnostics, TomeWorld, ViewSettings,
    VisibilityElapsedTiming, DECAL_SHADER_HANDLE, DEFAULT_FAR, DEFAULT_HORIZONTAL_FOV_DEGREES,
    DEFAULT_NEAR, FILLING_SHADER_HANDLE, INDIRECT_SHADER_HANDLE, LOCAL_LIGHT_MIN_AREA_PIXELS,
    PROBE_PREPASS_SHADER_HANDLE, PROBE_SHADER_HANDLE, SKY_SHADER_HANDLE, SURFACE_SHADER_HANDLE,
    VISTA_SHADER_HANDLE,
};
mod shadow_preparation;
use shadow_preparation::{
    apply_rest_pose, build_world_layer, initialize_parallel_shadow_owner,
    publish_initial_whole_view_depth, rest_skinning, retain_model_shadow_position,
    retain_skin_inputs, shadow_target_dimensions, sync_shadow_target, CachedMaterial,
    ParallelShadowOwner, ProgramCacheSource, ShadowMaterialInputs, ShadowMaterialParameters,
    ShadowMaterials, VegetationMeshInputs, WorldShadowDrawSettings, WorldShadowMeshSources,
};
mod alpha_depth_pass;
mod camera_effects;
mod display_scene;
mod environment_effects;
mod fog_objects;
mod fog_scene;
mod fog_volumes;
mod lens_scene;
mod materials;
mod vegetation_wind;
use materials::{
    DecalExtension, ImageAccess, ProbeExtension, ShadowImageAccess, DH2_BITANGENT, DH2_NORMAL_W,
};
mod decal_pass;
mod scene_queue;
use scene_queue::{
    PlacedModelQueries, PlacedModelQueryGroup, RenderSuppressionGroup, SceneRenderQueue,
    ShadowModelBoundsSource, ShadowModelBoundsSources,
};
mod texture_streaming;
use texture_streaming::{
    report_prepared_diffuse_images, stream_visible_textures, surface_sampler_image,
    DiffuseMipState, PreparedImageMailbox, TextureReadWorker,
};
mod visibility_instances;
use visibility_instances::TomeRenderInstanceMap;
mod view_geometry;
use view_geometry::{
    authored_area_light_transform, authored_light_cosines, authored_world_bounds,
    environment_sun_ray, expanded_model_placements, f8_camera_pose, f8_reference_fov,
    game_affine_to_view, game_to_view, initial_placed_model_query, light_backend_intensity,
    light_distance, light_preset, light_volume_intersects_camera, local_light_clip_to_world,
    mean_game_position, needs_exact_world_mesh, placed_direction, placed_transform, placed_vertex,
    preserved_half_point_angular_scale, reference_fov_from_projection, render_bounds,
    retain_vegetation_channels, transformed, transformed_direction, view_distance_scale, view_of,
    view_to_game, Bounds,
};
mod material_loading;
mod runtime_materials;
use material_loading::{material_option_overrides, MaterialResolver};
mod setup;
use setup::setup;
mod controls;
use controls::{camera_controls, update_coordinate_overlay};
mod diagnostics;
use diagnostics::{collision_report, game_pose_from_view_transform, snapshot_once};
mod visibility_queries;
use visibility_queries::stream_visible_models;
mod light_culling;
use light_culling::{
    cull_small_local_lights, light_projection_bounds, light_proximity_from_cached_bounds,
    local_light_kind_index,
};
mod performance;
use performance::{benchmark_frames, finish_streaming_diagnostics, show_frame_rate};
mod audio;
mod eye_caustics;
mod launch;
#[allow(dead_code, private_interfaces)]
pub(super) fn statistics_save_projection(
    statistics: &player_statistics::PlayerStatistics,
) -> crate::savegame::state::ProfileState {
    crate::savegame::state::ProfileState {
        values: statistics.profile_dictionary().clone(),
    }
}

#[allow(dead_code, private_interfaces)]
pub(super) fn inventory_save_projection(
    inventory: &interaction_focus::DiscoveredDocuments,
) -> crate::savegame::state::InventoryState {
    let (quantities, equipped) = (inventory.quantity_snapshot(), inventory.equipped_snapshot());
    crate::savegame::state::InventoryState {
        quantities: quantities.into_iter().collect(),
        equipped,
    }
}

#[allow(dead_code, private_interfaces)]
pub(super) fn restore_inventory_projection(
    inventory: &mut interaction_focus::DiscoveredDocuments,
    state: &crate::savegame::state::InventoryState,
) {
    for (path, quantity) in &state.quantities {
        let _ = inventory.set_quantity(path, *quantity as i32);
    }
    for (slot, path) in &state.equipped {
        let _ = inventory.equip(path, *slot, true);
    }
}

mod level_coordinator;
mod level_prepare;
mod loading_movie;
mod loading_screen;
mod managed_frames;
mod objective_markers;
mod objectives;
mod offscreen_runtime;
mod oit_parameters;
mod save_coordinator;
mod script_spawner;
pub use audio::audiographs::inspect_audiograph_resources;
mod ai_world;
mod animation_effects;
mod blink;
mod controller_feedback;
mod damage_zones;
mod dark_vision;
mod display_settings;
mod engine_keys;
mod entity_messages;
mod equipment_attachment_admission;
mod equipment_identity;
mod far_reach;
mod flash_surface_movie;
mod flash_surfaces;
mod gameplay_replay;
mod grenade_cooking;
mod heart;
mod heart_context;
mod hud_movie;
mod melee;
mod pause_fx;
mod pause_menu;
mod player;
mod player_actions;
mod player_animation_events;
mod player_arm_capture;
mod player_arms;
mod player_chaos;
mod player_damage;
mod player_lifetime;
mod player_statistics;
mod power_execution;
mod power_wheel;
mod power_wheel_movie;
mod power_world;
mod powers;
mod weapon_throwing;
mod windblast;

/// Run the desktop application with installed game resources.
pub fn main() {
    launch::main();
}

/// Build the renderer in a headless preparation process and materialize every
/// pipeline reached by the production loading path. This is a build tool
/// entry point, so it never starts the interactive client or a gameplay loop.
pub fn prepare_shaders() {
    launch::prepare_shaders();
}

mod projected_decals;

mod rigid_body;

mod entity_graphs;

mod world_models;

mod runtime_entities;

mod throwable;

mod carrying;
mod pickups;
use physics_scene::carrying_resources;

mod projectiles;

mod weapon_firing;

mod explosions;

mod breakables;

mod entity_functions;

mod entity_removal;
mod fx_gameplay;
mod fx_lights;
mod water_impacts;
