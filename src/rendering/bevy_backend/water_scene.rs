//! Retained water material sources and visible scene allocations. History and
//! effective view/material parameters must be prepared before raster submission.
use std::sync::Arc;

use bevy::prelude::*;
use hashbrown::HashMap;

#[derive(Clone, Debug)]
pub struct WaterMaterialSource {
    pub state: crate::render_state::RenderState,
    /// Colour program defaults, then actual material numeric/image assignments.
    pub parameters: Arc<[crate::render_program::SerializedParameterBlock; 2]>,
    /// 29f890 selects world bank2 slot0, or slot2 when slot12 (SSS) exists.
    /// A serialized variant is not a claim that its GPU stages are implemented.
    pub world_colour:
        Result<Option<Arc<crate::rendering::water::program::WorldWaterColourSource>>, String>,
    /// Slot4 in rigid bank0 and world bank2, independently admitted by actual
    /// resident bytecode. MAIN colour readiness never conceals a depth error.
    pub depth: [Result<Option<Arc<crate::shader_cache::CachedWaterDepthSource>>, String>; 2],
}

impl WaterMaterialSource {
    pub fn settings(
        &self,
        view: &impl crate::assets::environment::ParameterSource,
    ) -> Result<crate::rendering::water::WaterSettings, String> {
        crate::rendering::water::WaterSettings::resolve(
            &crate::render_program::parameters::ParameterScopes {
                view,
                blocks: &[&self.parameters[0], &self.parameters[1]],
            },
        )
    }
}

/// The immutable level registry is shared across main/render worlds. An error
/// remains attached to its material instead of creating a fabricated ready state.
#[derive(Resource, Clone, Default, bevy::render::extract_resource::ExtractResource)]
pub struct WaterMaterials(pub Arc<HashMap<Arc<str>, Result<Arc<WaterMaterialSource>, String>>>);

#[derive(Resource, Clone, Default, bevy::render::extract_resource::ExtractResource)]
pub struct WaterStencilMaterials(
    pub  Arc<
        HashMap<
            Arc<str>,
            [Result<Option<Arc<crate::shader_cache::CachedWaterDepthSource>>, String>; 2],
        >,
    >,
);

/// Bank0 colour selections, independently admitted from world bank2.
#[derive(Resource, Clone, Default, bevy::render::extract_resource::ExtractResource)]
pub struct WaterModelColours(
    pub  Arc<
        HashMap<
            Arc<str>,
            Result<Option<Arc<crate::rendering::water::program::WorldWaterColourSource>>, String>,
        >,
    >,
);

/// The same per-object probe records updated by the model motion owner.
/// Indices follow scene draw order, independently of shared material handles.
#[derive(Resource, Clone, Default, bevy::render::extract_resource::ExtractResource)]
pub struct WaterModelLighting {
    pub records: Handle<bevy::render::storage::ShaderBuffer>,
    pub indices: Arc<[u32]>,
}

/// Shared level lighting allocations. Current draw geometry and view constants
/// are separate; retaining these handles does not make a water draw ready.
#[derive(Clone)]
pub struct WaterProbeResources {
    pub vertex_references: Handle<bevy::render::storage::ShaderBuffer>,
    pub probe_info: Handle<bevy::render::storage::ShaderBuffer>,
    pub cube_indices: Handle<bevy::render::storage::ShaderBuffer>,
    pub cubes: Handle<Image>,
    pub planes: Handle<bevy::render::storage::ShaderBuffer>,
    pub primary_count: u32,
    pub cube_count: u32,
}

#[derive(Resource, Clone, bevy::render::extract_resource::ExtractResource)]
pub struct WaterLighting(pub Result<Option<WaterProbeResources>, String>);
impl Default for WaterLighting {
    fn default() -> Self {
        Self(Err("water probe inputs have not been published".into()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaterGeometry {
    /// Original object and affine-matrix indices, including host-baked meshes.
    World {
        object: usize,
        matrix: usize,
    },
    Model,
    SkinnedModel,
}

/// Raw world meshes retain local game coordinates even where the forward host
/// mesh has baked shear. These handles share the shadow mesh allocations.
#[derive(Clone)]
pub struct WaterWorldMesh {
    pub mesh: Handle<Mesh>,
    /// World surface state is applied before constructing a pass pipeline.
    pub surface_flags: u8,
    /// Orientation of the imported index data, independent of raster state.
    pub indices_reversed: bool,
}

#[derive(Resource, Clone, Default, bevy::render::extract_resource::ExtractResource)]
pub struct WaterWorldMeshes {
    pub objects: Arc<HashMap<usize, Result<WaterWorldMesh, String>>>,
    pub matrices: Option<Handle<bevy::render::storage::ShaderBuffer>>,
}

#[derive(Component, Clone)]
pub struct WaterMesh {
    pub material: Arc<str>,
    pub order: usize,
    pub geometry: Option<WaterGeometry>,
}

#[derive(Component)]
pub struct WaterInstance {
    pub material: Arc<str>,
    pub mesh: bevy::asset::AssetId<Mesh>,
    pub order: usize,
    pub geometry: Option<WaterGeometry>,
    pub world_from_local: Mat4,
}
impl bevy::render::sync_component::SyncComponent for WaterMesh {
    type Target = WaterInstance;
}
impl bevy::render::extract_component::ExtractComponent for WaterMesh {
    type QueryData = (
        &'static Mesh3d,
        &'static GlobalTransform,
        &'static ViewVisibility,
        &'static WaterMesh,
    );
    type QueryFilter = ();
    type Out = WaterInstance;
    fn extract_component(
        (mesh, transform, visible, source): bevy::ecs::query::QueryItem<'_, '_, Self::QueryData>,
    ) -> Option<Self::Out> {
        visible.get().then(|| WaterInstance {
            mesh: mesh.0.id(),
            material: source.material.clone(),
            order: source.order,
            geometry: source.geometry,
            world_from_local: transform.to_matrix(),
        })
    }
}

/// Immutable archive-backed water images. Named aliases share resident chains;
/// the drawing owner uploads only the images it actually consumes.
#[derive(Resource, Clone, Default, bevy::render::extract_resource::ExtractResource)]
pub struct WaterImageSources {
    pub noise: Arc<super::noise_textures::NoiseTextureSource>,
    pub skies: Arc<HashMap<String, Arc<super::layered_images::LayeredImageSource>>>,
    pub caustics: Arc<HashMap<String, Arc<super::layered_images::LayeredImageSource>>>,
    pub ocean: Arc<HashMap<String, Handle<Image>>>,
}
#[derive(Clone)]
pub struct WaterFrame {
    pub camera: Entity,
    /// Camera/head contact with started water triggers; not fog's expanded
    /// wave-amplitude admission region. Swimming controller 88a8c0 compares
    /// the head against this surface, optionally replaced by completed waves.
    pub head_water_surface: Option<f32>,
    /// 88b360 submits waves only for contact with an authored ocean component.
    pub head_wave_points: Option<[[f32; 2]; 5]>,
    pub delta_seconds: f32,
    pub near_far: [f32; 2],
    /// Same prepared environment sun used by the view and atmosphere owners.
    pub parallel: Option<([f32; 3], [f32; 3])>,
    pub ocean_render_settings: crate::platform::game_settings::OceanRenderSettings,
    /// The ocean cull pass's query flag and the ordinary query descriptor
    /// (rendering::ocean::OceanPatchCulling). None selects the frustum path;
    /// Some(None) is the query path with an invalid descriptor.
    pub ocean_query: Option<Option<Arc<crate::tome::RenderQueryState>>>,
    pub values: crate::rendering::water::parameters::WaterViewParameters,
    /// Ordinary environment inputs; the ordered render-view water-contact override
    /// and retained OceanViewState must still be applied by the ocean owner.
    pub ocean_environment: crate::rendering::ocean::OceanSettings,
    /// Current and previous logical rows in game coordinates, published with
    /// the actual main-world frame marker rather than per-draw observations.
    pub matrices: crate::rendering::view_history::ViewMatrixFrame,
    /// 358ad9..358af6: `time` always uses view group1, independently of
    /// definition byte4's selection of the `localTime` clock below.
    pub shader_time: f32,
    pub local_time: [f32; 2],
}
#[derive(Resource, Clone, Default, bevy::render::extract_resource::ExtractResource)]
pub struct WaterSceneFrame(pub Option<WaterFrame>);

/// Completed CPU ocean-height data, shared back to gameplay. Publication uses
/// a short mailbox lock and copies at most five float4 samples; it owns no GPU
/// resources. Contact/owner changes and level teardown clear stale samples.
#[derive(Clone, Copy, Debug)]
pub struct SwimmingSurface {
    pub frame: u32,
    pub plane: Option<f32>,
    pub ocean_level: Option<f32>,
    pub head: Option<f32>,
    pub body: Option<f32>,
    pub samples: Option<[[f32; 4]; 5]>,
}

/// A successfully prepared ocean view, distinct from asynchronous head
/// samples and from the upcoming view's CPU prediction.
#[derive(Clone, Copy, Debug)]
pub struct PreparedOceanView {
    pub frame: u32,
    pub level: f32,
}

#[derive(Default)]
struct WaterSamples {
    swimming: Option<SwimmingSurface>,
    prepared_ocean: Option<PreparedOceanView>,
}
#[derive(Resource, Clone, Default, bevy::render::extract_resource::ExtractResource)]
pub struct SwimmingSurfaceMailbox(Arc<std::sync::Mutex<WaterSamples>>);
impl SwimmingSurfaceMailbox {
    pub(super) fn identity(&self) -> usize {
        Arc::as_ptr(&self.0) as usize
    }
    pub fn latest(&self) -> Option<SwimmingSurface> {
        self.0.lock().ok().and_then(|value| value.swimming)
    }
    pub fn prepared_ocean(&self) -> Option<PreparedOceanView> {
        self.0.lock().ok().and_then(|value| value.prepared_ocean)
    }
    pub(super) fn fx_inputs(&self) -> (Option<SwimmingSurface>, Option<PreparedOceanView>) {
        self.0
            .lock()
            .map(|value| (value.swimming, value.prepared_ocean))
            .unwrap_or((None, None))
    }
    pub(super) fn publish(&self, value: Option<SwimmingSurface>) {
        if let Ok(mut current) = self.0.lock() {
            current.swimming = value;
        }
    }
    pub(super) fn publish_frame(
        &self,
        swimming: Option<Option<SwimmingSurface>>,
        ocean: Option<Option<PreparedOceanView>>,
    ) {
        if swimming.is_none() && ocean.is_none() {
            return;
        }
        if let Ok(mut current) = self.0.lock() {
            if let Some(value) = swimming {
                current.swimming = value;
            }
            if let Some(value) = ocean {
                current.prepared_ocean = value;
            }
        }
    }
}

/// Selected by the view's completed environment contact query. Absence is a
/// pending/invalid query, rather than a fabricated completed empty hit list.
#[derive(Resource, Clone, Default, bevy::render::extract_resource::ExtractResource)]
pub struct WaterViewSelection(
    pub Option<crate::rendering::environment_contacts::WaterViewPublication>,
);

pub struct WaterPlugin;
impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WaterMaterials>();
        app.init_resource::<WaterStencilMaterials>();
        app.init_resource::<WaterModelColours>();
        app.init_resource::<WaterModelLighting>();
        app.init_resource::<WaterLighting>();
        app.init_resource::<WaterWorldMeshes>();
        app.init_resource::<WaterImageSources>();
        app.init_resource::<WaterSceneFrame>();
        app.init_resource::<SwimmingSurfaceMailbox>();
        app.init_resource::<WaterViewSelection>();
        app.init_resource::<super::ocean_scene::OceanSources>();
        app.init_resource::<super::boat_scene::BoatMaterials>();
        app.add_plugins(
            (
                bevy::render::extract_component::ExtractComponentPlugin::<
                    super::boat_scene::BoatMesh,
                >::default(),
                bevy::render::extract_resource::ExtractResourcePlugin::<
                    super::boat_scene::BoatMaterials,
                >::default(),
                bevy::render::extract_component::ExtractComponentPlugin::<WaterMesh>::default(),
                bevy::render::extract_resource::ExtractResourcePlugin::<WaterMaterials>::default(),
                bevy::render::extract_resource::ExtractResourcePlugin::<WaterStencilMaterials>::default(),
                bevy::render::extract_resource::ExtractResourcePlugin::<WaterModelLighting>::default(),
                bevy::render::extract_resource::ExtractResourcePlugin::<WaterModelColours>::default(
                ),
                bevy::render::extract_resource::ExtractResourcePlugin::<WaterLighting>::default(),
                bevy::render::extract_resource::ExtractResourcePlugin::<WaterWorldMeshes>::default(
                ),
                bevy::render::extract_resource::ExtractResourcePlugin::<WaterImageSources>::default(
                ),
                bevy::render::extract_resource::ExtractResourcePlugin::<WaterSceneFrame>::default(),
                bevy::render::extract_resource::ExtractResourcePlugin::<SwimmingSurfaceMailbox>::default(),
                bevy::render::extract_resource::ExtractResourcePlugin::<WaterViewSelection>::default(),
                bevy::render::extract_resource::ExtractResourcePlugin::<
                    super::ocean_scene::OceanSources,
                >::default(),
            ),
        );
    }
}
