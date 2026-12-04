//! Level-owned material identities and shared bindings for runtime effects.
//!
//! The resolver itself borrows asset writers. Keep its existing cache and
//! immutable scene handles so background preparation can reconstruct it with
//! `AssetBatch` writers without creating another material identity owner.
use super::{
    material_loading::{MaterialCache, MaterialGeometry},
    ImageAccess, MaterialResolver,
};
use crate::rendering::bevy_backend::asset_preparation::{AssetBatch, AssetWrite};
use crate::rendering::bevy_backend::fog_material::FogMaterialBindings;
use crate::rendering::particles::{definition::ParticleResources, image_resources::ParticleImage};
use bevy::asset::{Asset, AssetId};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use bevy::render::storage::ShaderBuffer;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

#[path = "equipment_admission.rs"]
pub(super) mod equipment_admission;

/// Temporary worker view of requested existing assets plus newly reserved
/// assets. Snapshots are never published back over the live asset identity.
pub(super) struct MaterialBatch<A: Asset> {
    pub pending: AssetBatch<A>,
    pub existing: HashMap<AssetId<A>, A>,
}
impl<A: Asset> AssetWrite<A> for MaterialBatch<A> {
    fn add(&mut self, value: A) -> Handle<A> {
        self.pending.add(value)
    }
    fn get(&self, handle: &Handle<A>) -> Option<&A> {
        self.pending
            .get(handle)
            .or_else(|| self.existing.get(&handle.id()))
    }
    fn get_mut(&mut self, handle: &Handle<A>) -> Option<&mut A> {
        self.pending.get_mut(handle)
    }
}

#[derive(Clone)]
pub(super) struct MaterialBindings {
    pub fog: FogMaterialBindings,
    pub reflections: Option<Handle<Image>>,
    pub reflection_brdf_lookup: Option<Handle<Image>>,
    pub reflection_planes: Handle<ShaderBuffer>,
    pub material_exposure: Handle<ShaderBuffer>,
    pub anisotropic_sampler_image: Handle<Image>,
    pub linear_clamp_image: Handle<Image>,
    pub vista_sun: [Vec4; 2],
    pub probe_sh_buffer: Handle<ShaderBuffer>,
    pub vertex_probe_buffer: Handle<ShaderBuffer>,
    pub shadow_buffer: Handle<ShaderBuffer>,
    pub local_shadow_buffer: Handle<ShaderBuffer>,
    pub shadow_map: Handle<Image>,
    pub vegetation_slots: Handle<ShaderBuffer>,
    pub vegetation_instances: Handle<ShaderBuffer>,
}

impl MaterialBindings {
    pub fn capture(resolver: &MaterialResolver<'_>) -> Self {
        Self {
            fog: resolver.fog_material.clone(),
            reflections: resolver.reflections.clone(),
            reflection_brdf_lookup: resolver.reflection_brdf_lookup.clone(),
            reflection_planes: resolver.reflection_planes.clone(),
            material_exposure: resolver.material_exposure.clone(),
            anisotropic_sampler_image: resolver.anisotropic_sampler_image.clone(),
            linear_clamp_image: resolver.linear_clamp_image.clone(),
            vista_sun: resolver.vista_sun,
            probe_sh_buffer: resolver.probe_sh_buffer.clone(),
            vertex_probe_buffer: resolver.vertex_probe_buffer.clone(),
            shadow_buffer: resolver.shadow_buffer.clone(),
            local_shadow_buffer: resolver.local_shadow_buffer.clone(),
            shadow_map: resolver.shadow_map.clone(),
            vegetation_slots: resolver.vegetation.slots.clone(),
            vegetation_instances: resolver.vegetation.instances.clone(),
        }
    }
}

/// This is the startup resolver's actual cache, moved rather than cloned. It
/// is level-owned and will also serve on-demand world and decal preparation.
#[derive(Resource)]
pub(super) struct RuntimeMaterialOwner {
    pub bindings: MaterialBindings,
    pub cache: MaterialCache,
}

/// Live ordinary-surface handles grouped by their authored placement. The
/// owner is rebuilt only after a material publication, so effect playback can
/// update existing material uniforms without scanning the whole asset store.
#[derive(Resource, Default)]
pub(super) struct MaterialEffectTargets {
    by_placement: HashMap<usize, Vec<Handle<super::ProbeMaterial>>>,
}

pub(super) fn rebuild_material_effect_targets(world: &mut World) {
    let mut targets = HashMap::<usize, Vec<Handle<super::ProbeMaterial>>>::new();
    let Some(queue) = world.get_resource::<super::SceneRenderQueue>() else {
        return;
    };
    for instance in &queue.instances {
        let Some(source) = instance.source else {
            continue;
        };
        let placement = match source.surface {
            super::RenderModelSurface::Bmodel { placement, .. }
            | super::RenderModelSurface::Bmd6 { placement, .. } => placement,
            _ => continue,
        };
        let super::MaterialHandle::Probe(handle) = &instance.material else {
            continue;
        };
        let handles = targets.entry(placement).or_default();
        if !handles.iter().any(|existing| existing == handle) {
            handles.push(handle.clone());
        }
    }
    if let Some(mut owner) = world.get_resource_mut::<MaterialEffectTargets>() {
        owner.by_placement = targets;
    } else {
        world.insert_resource(MaterialEffectTargets {
            by_placement: targets,
        });
    }
}

pub(super) fn set_material_effect(
    world: &mut World,
    placements: impl IntoIterator<Item = usize>,
    effect: Vec4,
) {
    let handles = {
        let Some(targets) = world.get_resource::<MaterialEffectTargets>() else {
            return;
        };
        placements
            .into_iter()
            .flat_map(|placement| {
                targets
                    .by_placement
                    .get(&placement)
                    .into_iter()
                    .flatten()
                    .cloned()
            })
            .collect::<Vec<_>>()
    };
    let mut materials = world.resource_mut::<Assets<super::ProbeMaterial>>();
    for handle in handles {
        if let Some(material) = materials.get_mut(&handle) {
            material.extension.surface.material_effects = effect;
        }
    }
}

/// Copies only requested live asset values and their referenced image paths.
/// The startup cache remains the identity owner; worker-local indices never
/// replace the scene streamer's indices.
pub(super) struct MaterialSnapshot {
    pub cache: MaterialCache,
    pub image_slots: HashMap<String, usize>,
    pub image_paths: Vec<String>,
    pub probes: HashMap<AssetId<super::ProbeMaterial>, super::ProbeMaterial>,
    pub decals: HashMap<AssetId<super::DecalMaterial>, super::DecalMaterial>,
}

impl MaterialSnapshot {
    pub fn capture(
        owner: &RuntimeMaterialOwner,
        queue: &super::SceneRenderQueue,
        requests: &[(String, MaterialGeometry)],
        probes: &Assets<super::ProbeMaterial>,
        decals: &Assets<super::DecalMaterial>,
    ) -> Result<Self, String> {
        let mut snapshot = Self {
            cache: MaterialCache::default(),
            image_slots: HashMap::new(),
            image_paths: Vec::new(),
            probes: HashMap::new(),
            decals: HashMap::new(),
        };
        let mut remapped = HashMap::<usize, usize>::new();
        for (name, geometry) in requests {
            let Some(cached) = owner.cache.get_for(name, *geometry) else {
                continue;
            };
            let Some(mut cached) = cached.clone() else {
                snapshot.cache.insert(name.clone(), *geometry, None);
                continue;
            };
            let mut remap = |slot: usize| -> Result<usize, String> {
                if let Some(&local) = remapped.get(&slot) {
                    return Ok(local);
                }
                let path = queue
                    .diffuse_image_paths
                    .get(slot)
                    .ok_or("cached material image slot is missing")?;
                let local = if let Some(&local) = snapshot.image_slots.get(path) {
                    local
                } else {
                    let local = snapshot.image_paths.len();
                    snapshot.image_paths.push(path.clone());
                    snapshot.image_slots.insert(path.clone(), local);
                    local
                };
                remapped.insert(slot, local);
                Ok(local)
            };
            for (slot, _) in &mut cached.images {
                *slot = remap(*slot)?;
            }
            cached.diffuse_image_slot = cached.diffuse_image_slot.map(&mut remap).transpose()?;
            match &cached.handle {
                super::MaterialHandle::Probe(handle) => {
                    let asset = probes
                        .get(handle)
                        .ok_or("cached probe material is unavailable")?;
                    snapshot
                        .probes
                        .entry(handle.id())
                        .or_insert_with(|| asset.clone());
                }
                super::MaterialHandle::Decal(handle) => {
                    let asset = decals
                        .get(handle)
                        .ok_or("cached decal material is unavailable")?;
                    snapshot
                        .decals
                        .entry(handle.id())
                        .or_insert_with(|| asset.clone());
                }
                _ => {}
            }
            snapshot.cache.insert(name.clone(), *geometry, Some(cached));
        }
        Ok(snapshot)
    }
}

/// Asset IDs come from the live world's providers. The worker fills these
/// batches; publication transfers the payloads into those same owners.
pub(super) struct MaterialAssets {
    pub meshes: AssetBatch<Mesh>,
    pub probes: MaterialBatch<super::ProbeMaterial>,
    pub decals: MaterialBatch<super::DecalMaterial>,
    pub skies: AssetBatch<crate::rendering::bevy_backend::sky_mask::SkyMaterial>,
    pub buffers: AssetBatch<ShaderBuffer>,
}
impl MaterialAssets {
    pub fn new(world: &World, snapshot: &mut MaterialSnapshot) -> Self {
        Self {
            meshes: AssetBatch::new(world.resource::<Assets<Mesh>>()),
            probes: MaterialBatch {
                pending: AssetBatch::new(world.resource::<Assets<super::ProbeMaterial>>()),
                existing: std::mem::take(&mut snapshot.probes),
            },
            decals: MaterialBatch {
                pending: AssetBatch::new(world.resource::<Assets<super::DecalMaterial>>()),
                existing: std::mem::take(&mut snapshot.decals),
            },
            skies: AssetBatch::new(
                world.resource::<Assets<crate::rendering::bevy_backend::sky_mask::SkyMaterial>>(),
            ),
            buffers: AssetBatch::new(world.resource::<Assets<ShaderBuffer>>()),
        }
    }

    pub fn publish(self, world: &mut World) {
        self.meshes
            .publish(&mut world.resource_mut::<Assets<Mesh>>());
        self.buffers
            .publish(&mut world.resource_mut::<Assets<ShaderBuffer>>());
        self.probes
            .pending
            .publish(&mut world.resource_mut::<Assets<super::ProbeMaterial>>());
        self.decals
            .pending
            .publish(&mut world.resource_mut::<Assets<super::DecalMaterial>>());
        self.skies.publish(
            &mut world
                .resource_mut::<Assets<crate::rendering::bevy_backend::sky_mask::SkyMaterial>>(),
        );
    }
}

/// CPU results stay private until the current level accepts the batch. The
/// scene image owner and render-world readiness gate are separate consumers.
pub(super) struct PreparedBatch {
    pub assets: MaterialAssets,
    pub equipment: Vec<super::player_arms::PreparedEquipmentModel>,
    pub attachments: Vec<equipment_admission::PreparedAttachment>,
    pub world_models: Vec<super::world_models::Prepared>,
    pub probe_records: Vec<[Vec4; 9]>,
    pub equipment_commands: Option<super::setup_commands::SetupCommands<'static, 'static>>,
    pub surfaces: Vec<super::particle_surface::PreparedSurface>,
    pub surface_images: HashMap<String, RuntimeImages>,
    pub decals: Vec<PreparedDecal>,
    pub cache: MaterialCache,
    pub image_paths: Vec<String>,
    pub all_images: Vec<Arc<ParticleImage>>,
    dependencies: HashMap<MaterialKey, HashSet<MaterialConsumer>>,
    /// Shadow program owners of the batch's resolved materials; particle
    /// surfaces that cast shadows look their material up here.
    shadow_materials: super::ShadowMaterials,
    /// Vegetation shadow inputs of the batch's particle surface meshes.
    vegetation: super::VegetationMeshInputs,
}

pub(super) struct MaterialWork {
    pub bindings: MaterialBindings,
    pub catalog: Arc<crate::archive::Catalog>,
    pub environment: Option<crate::entities::EnvironmentRenderParameters>,
    pub probes: Option<Arc<crate::probe_lighting::ProbeLightingSet>>,
    pub programs: Arc<Mutex<Result<crate::shader_cache::ProgramLibrary, String>>>,
    pub particles: Arc<Mutex<ParticleResources>>,
    pub sources: Arc<crate::rendering::particles::world_sources::WorldFxSources>,
    pub decal_requests: Vec<(String, bool)>,
    pub mesh_requests: HashSet<(String, String)>,
    pub equipment: Vec<equipment_admission::EquipmentRequest>,
    pub equipment_reservations:
        Option<crate::rendering::bevy_backend::entity_preparation::Reservations>,
    pub attachments: Vec<equipment_admission::AttachmentRequest>,
    pub world_models: Vec<super::world_models::Request>,
    pub world_reservations:
        Option<crate::rendering::bevy_backend::entity_preparation::Reservations>,
    pub player_depth_hack: f32,
    pub snapshot: MaterialSnapshot,
    pub assets: MaterialAssets,
    pub cancelled: Arc<AtomicBool>,
    pub superseded: Arc<AtomicBool>,
}

impl MaterialWork {
    pub fn prepare(mut self) -> Result<PreparedBatch, String> {
        let (cancelled, superseded) = (&self.cancelled, &self.superseded);
        let check_active = || -> Result<(), String> {
            if cancelled.load(Ordering::Acquire) || superseded.load(Ordering::Acquire) {
                return Err("material request cancelled".into());
            }
            Ok(())
        };
        check_active()?;
        // Match the existing FX worker's lock order; no gameplay system waits
        // for either owner while archive reads and material parsing run.
        let mut programs = self
            .programs
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        check_active()?;
        let mut particles = self
            .particles
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        check_active()?;
        self.snapshot.cache.enable_dependency_trace();
        let bindings = &self.bindings;
        let mut resolver = MaterialResolver {
            blended_materials: HashSet::new(),
            fog_material: bindings.fog.clone(),
            reflections: bindings.reflections.clone(),
            reflection_brdf_lookup: bindings.reflection_brdf_lookup.clone(),
            reflection_planes: bindings.reflection_planes.clone(),
            material_exposure: bindings.material_exposure.clone(),
            anisotropic_sampler_image: bindings.anisotropic_sampler_image.clone(),
            linear_clamp_image: bindings.linear_clamp_image.clone(),
            vista_sun: bindings.vista_sun,
            environment: self.environment.as_ref(),
            catalog: Some(&self.catalog),
            programs: Some(&mut *programs),
            probe_materials: &mut self.assets.probes,
            sky_materials: &mut self.assets.skies,
            decal_materials: &mut self.assets.decals,
            probe_sh_buffers: &mut self.assets.buffers,
            probe_sh_buffer: bindings.probe_sh_buffer.clone(),
            vertex_probe_buffer: bindings.vertex_probe_buffer.clone(),
            shadow_buffer: bindings.shadow_buffer.clone(),
            local_shadow_buffer: bindings.local_shadow_buffer.clone(),
            shadow_map: bindings.shadow_map.clone(),
            probe_sh_records: Vec::new(),
            probes: self.probes.as_deref(),
            cache: std::mem::take(&mut self.snapshot.cache),
            shadow_materials: Default::default(),
            vegetation: super::vegetation_wind::VegetationMaterials {
                slots: bindings.vegetation_slots.clone(),
                instances: bindings.vegetation_instances.clone(),
                parameters: HashMap::new(),
            },
            water_materials: Default::default(),
            water_model_colours: Default::default(),
            water_stencil_materials: Default::default(),
            boat_materials: Default::default(),
            diffuse_image_slots: std::mem::take(&mut self.snapshot.image_slots),
            diffuse_image_paths: std::mem::take(&mut self.snapshot.image_paths),
            misses: 0,
            suppressed_transparent: 0,
            cutout: 0,
            blended: 0,
            probe_samples: 0,
            probe_sample_misses: 0,
        };
        let mut equipment = Vec::new();
        let mut equipment_commands = self
            .equipment_reservations
            .take()
            .map(super::setup_commands::SetupCommands::reserved);
        let mut equipment_dependencies = HashMap::new();
        for request in &self.equipment {
            let descriptor = &request.descriptor;
            check_active()?;
            resolver.cache.take_dependencies();
            equipment.push(super::player_arms::prepare_equipment_model(
                request.entity,
                descriptor.clone(),
                self.player_depth_hack,
                &mut resolver,
                &mut self.assets.meshes,
                equipment_commands
                    .as_mut()
                    .ok_or("equipment allocator is absent")?,
            )?);
            for key in resolver.cache.take_dependencies() {
                equipment_dependencies
                    .entry(key)
                    .or_insert_with(HashSet::new)
                    .insert(MaterialConsumer::Equipment(request.entity));
            }
        }
        let mut attachments = Vec::new();
        for request in &self.attachments {
            check_active()?;
            resolver.cache.take_dependencies();
            let model = super::player_arms::attachment::prepare(
                request.descriptor.clone(),
                self.player_depth_hack,
                &mut resolver,
                &mut self.assets.meshes,
                equipment_commands
                    .as_mut()
                    .ok_or("attachment allocator is absent")?,
            )?;
            attachments.push(equipment_admission::PreparedAttachment {
                entity: request.entity,
                model,
            });
            for key in resolver.cache.take_dependencies() {
                equipment_dependencies
                    .entry(key)
                    .or_insert_with(HashSet::new)
                    .insert(MaterialConsumer::Attachment(request.entity));
            }
        }
        let mut world_models = Vec::new();
        let mut world_commands = self
            .world_reservations
            .take()
            .map(super::setup_commands::SetupCommands::discarded);
        for request in &self.world_models {
            check_active()?;
            resolver.cache.take_dependencies();
            let model = super::player_arms::attachment::prepare_template(
                request.descriptor.clone(),
                &mut resolver,
                &mut self.assets.meshes,
                world_commands
                    .as_mut()
                    .ok_or("world model prototype allocator is absent")?,
            )?;
            world_models.push(super::world_models::Prepared {
                key: request.key,
                model,
            });
            for key in resolver.cache.take_dependencies() {
                equipment_dependencies
                    .entry(key)
                    .or_insert_with(HashSet::new)
                    .insert(MaterialConsumer::WorldModel(request.key));
            }
        }
        // No world actor exists during prewarm. The discarded command mode
        // retained reservation ownership while preventing proxy ECS commands;
        // dropping it now returns all unpublished IDs to this world's allocator.
        drop(world_commands);
        let world_meshes: Vec<_> = self
            .sources
            .world_meshes()
            .into_iter()
            .filter(|(source, material, _)| {
                self.mesh_requests
                    .contains(&(source.clone(), material.clone()))
            })
            .collect();
        let expected = world_meshes.len();
        let mut surfaces = Vec::new();
        let mut world_images = hashbrown::HashMap::new();
        let mut dynamic_materials = HashSet::new();
        let mut alpha_routes = super::particle_surface::AlphaRoutes::new();
        let mut dependencies: HashMap<MaterialKey, HashSet<MaterialConsumer>> =
            equipment_dependencies;
        let mut vegetation = super::VegetationMeshInputs::default();
        for (source, material, model) in world_meshes {
            check_active()?;
            let consumer = MaterialConsumer::Mesh((source.clone(), material.clone()));
            resolver.cache.take_dependencies();
            let failures = super::setup::prepare_particle_surfaces(
                vec![(source, material, model)],
                &mut resolver,
                &mut self.assets.meshes,
                &mut particles,
                &mut world_images,
                &mut dynamic_materials,
                &mut vegetation,
                None,
                &mut alpha_routes,
                |surface| surfaces.push(surface),
            );
            if !failures.is_empty() {
                return Err(format!(
                    "runtime world particle preparation failed: {}",
                    failures.join("; ")
                ));
            }
            for key in resolver.cache.take_dependencies() {
                dependencies
                    .entry(key)
                    .or_default()
                    .insert(consumer.clone());
            }
        }
        if surfaces.len() != expected {
            return Err(format!(
                "runtime world particle surfaces prepared {} of {expected}",
                surfaces.len()
            ));
        }
        let mut surface_images = HashMap::new();
        for surface in &surfaces {
            if surface_images.contains_key(&surface.material) {
                continue;
            }
            let identities = world_images.get(&surface.material);
            let images = if surface.images.is_empty() {
                Vec::new()
            } else {
                let identities = identities.ok_or("runtime world particle images are missing")?;
                if identities.len() != surface.images.len() {
                    return Err("runtime world particle image roles differ".into());
                }
                surface
                    .images
                    .iter()
                    .zip(identities)
                    .map(|((_, role), image)| (*role, image.clone()))
                    .collect()
            };
            surface_images.insert(surface.material.clone(), images);
        }
        let mut decals = Vec::with_capacity(self.decal_requests.len());
        for (name, world) in &self.decal_requests {
            check_active()?;
            resolver.cache.take_dependencies();
            decals.push(prepare_decal(&mut resolver, &mut particles, name, *world)?);
            let consumer = MaterialConsumer::Decal((name.clone(), *world));
            for key in resolver.cache.take_dependencies() {
                dependencies
                    .entry(key)
                    .or_default()
                    .insert(consumer.clone());
            }
        }
        check_active()?;
        resolver.cache.retire_staged_source();
        resolver.cache.disable_dependency_trace();
        let cache = std::mem::take(&mut resolver.cache);
        let image_paths = std::mem::take(&mut resolver.diffuse_image_paths);
        let shadow_materials = std::mem::take(&mut resolver.shadow_materials);
        let probe_records = std::mem::take(&mut resolver.probe_sh_records);
        drop(resolver);
        // Only the pending batches publish. Existing assets are resolved from
        // the live world again, so their snapshot handles can retire here.
        let probe_snapshots = std::mem::take(&mut self.assets.probes.existing);
        let decal_snapshots = std::mem::take(&mut self.assets.decals.existing);
        drop((probe_snapshots, decal_snapshots));
        let mut all_images = Vec::with_capacity(image_paths.len());
        for (slot, path) in image_paths.iter().enumerate() {
            check_active()?;
            let image = particles
                .scene_image(&self.catalog, path)?
                .ok_or("runtime material image requires the shared scene owner")?;
            image
                .sampling_priority
                .fetch_max(cache.image_priority(slot), Ordering::Relaxed);
            all_images.push(image);
        }
        check_active()?;
        drop(particles);
        drop(programs);
        Ok(PreparedBatch {
            assets: self.assets,
            equipment,
            attachments,
            world_models,
            equipment_commands,
            probe_records,
            surfaces,
            surface_images,
            decals,
            cache,
            image_paths,
            all_images,
            dependencies,
            shadow_materials,
            vegetation,
        })
    }
}

/// The same ordered roles used by startup, with image identities leased by
/// the particle owner until the runtime proxy and its tails are gone.
pub(super) type RuntimeImages = Vec<(crate::surface_gpu::ImageRole, Arc<ParticleImage>)>;

pub(super) fn acquire_images(
    resolver: &MaterialResolver<'_>,
    resources: &mut ParticleResources,
    images: &[(usize, crate::surface_gpu::ImageRole)],
) -> Result<RuntimeImages, String> {
    let catalog = resolver.catalog.ok_or("runtime material has no catalog")?;
    images
        .iter()
        .map(|&(slot, role)| {
            let name = resolver
                .diffuse_image_paths
                .get(slot)
                .ok_or("runtime material image slot is missing")?;
            let image = resources
                .scene_image(catalog, name)?
                .ok_or("runtime material requires the shared scene image owner")?;
            Ok((role, image))
        })
        .collect()
}

#[derive(Clone)]
pub(super) struct PreparedDecal {
    pub name: String,
    pub world: bool,
    pub handle: Handle<super::DecalMaterial>,
    pub program: Arc<crate::rendering::decals::material::DecalProgram>,
    pub images: RuntimeImages,
}

/// Reuse the ordinary resolver's decal specialization and asset writer. The
/// caller publishes its reserved assets only after background work succeeds.
pub(super) fn prepare_decal(
    resolver: &mut MaterialResolver<'_>,
    resources: &mut ParticleResources,
    name: &str,
    world: bool,
) -> Result<PreparedDecal, String> {
    let (binding, images) = resolver.projected_decal_material(name, world)?;
    let super::MaterialHandle::Decal(handle) = binding else {
        return Err(format!("runtime projected material is not a decal: {name}"));
    };
    let program = resolver
        .decal_materials
        .get(&handle)
        .and_then(|material| material.extension.projection.clone())
        .ok_or("runtime decal projection controls are missing")?;
    let images = acquire_images(resolver, resources, &images)?;
    Ok(PreparedDecal {
        name: name.to_owned(),
        world,
        handle,
        program,
        images,
    })
}

type FxSources = crate::rendering::particles::world_sources::WorldFxSources;
type SourceLease = std::sync::Weak<FxSources>;
type MeshKey = (String, String);
type DecalKey = (String, bool);
type MaterialKey = (String, MaterialGeometry);
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum MaterialConsumer {
    Mesh(MeshKey),
    Decal(DecalKey),
    Equipment(crate::gameplay::entity_lifetime::EntityId),
    Attachment(crate::gameplay::entity_lifetime::EntityId),
    WorldModel(usize),
}

struct SurfaceLease {
    entity: Entity,
    handle: super::MaterialHandle,
    images: RuntimeImages,
}
///Weak/value identity of an actually ACKed binding; never owns GPU assets.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum BindingId {
    Probe(AssetId<super::ProbeMaterial>),
    Sky(AssetId<crate::rendering::bevy_backend::sky_mask::SkyMaterial>),
    Decal(AssetId<super::DecalMaterial>),
    Interior(Arc<str>),
    BoatVolume(Arc<str>),
    Water(Arc<str>),
}
impl BindingId {
    fn of(handle: &super::MaterialHandle) -> Self {
        match handle {
            super::MaterialHandle::Probe(value) => Self::Probe(value.id()),
            super::MaterialHandle::Sky(value) => Self::Sky(value.id()),
            super::MaterialHandle::Decal(value) => Self::Decal(value.id()),
            super::MaterialHandle::Interior(value) => Self::Interior(value.clone()),
            super::MaterialHandle::BoatVolume(value) => Self::BoatVolume(value.clone()),
            super::MaterialHandle::Water(value) => Self::Water(value.clone()),
        }
    }
}
#[derive(Clone, Default)]
pub(super) struct PreparedBindings {
    meshes: HashMap<MeshKey, (Vec<Entity>, Option<(Entity, BindingId)>)>,
    decals: HashMap<DecalKey, AssetId<super::DecalMaterial>>,
    static_decals: HashMap<DecalKey, Vec<(Entity, AssetId<super::DecalMaterial>)>>,
}
struct CacheLease {
    handle: super::MaterialHandle,
    images: Vec<Arc<ParticleImage>>,
    leases: Vec<SourceLease>,
    consumers: HashSet<MaterialConsumer>,
    equipment: Vec<std::sync::Weak<crate::assets::equipment::Descriptor>>,
    attachments: Vec<std::sync::Weak<crate::assets::equipment::attachment::Descriptor>>,
    world_models: Vec<std::sync::Weak<()>>,
}
struct PendingMaterialWork {
    generation: u64,
    superseded: Arc<AtomicBool>,
    task: Mutex<bevy::tasks::Task<Result<PreparedBatch, String>>>,
}
struct WaitingMaterialBatch {
    generation: u64,
    batch: PreparedBatch,
}

#[derive(Resource, Default)]
pub(super) struct RuntimeMaterialCoordinator {
    revision: Option<u64>,
    seen_retired: u64,
    pending_prune: bool,
    leases: Vec<SourceLease>,
    static_meshes: HashMap<MeshKey, Vec<Entity>>,
    source_snapshot: Option<Arc<Vec<SourceLease>>>,
    binding_revision: u64,
    published_binding_revision: u64,
    static_decals: HashSet<DecalKey>,
    static_decal_bindings: HashMap<DecalKey, Vec<(Entity, AssetId<super::DecalMaterial>)>>,
    initialized: bool,
    surfaces: HashMap<MeshKey, SurfaceLease>,
    decals: HashMap<DecalKey, PreparedDecal>,
    cache: HashMap<MaterialKey, CacheLease>,
    owned_bindings: HashSet<super::MaterialHandle>,
    task: Option<PendingMaterialWork>,
    waiting: Option<WaitingMaterialBatch>,
    published_generation: Option<u64>,
    handled_image_failure: Option<u64>,
    equipment: equipment_admission::EquipmentAdmissions,
}
impl Drop for RuntimeMaterialCoordinator {
    fn drop(&mut self) {
        self.cancel_acquisition();
    }
}

impl RuntimeMaterialCoordinator {
    pub(super) fn binding_revision(&self) -> u64 {
        self.binding_revision
    }
    pub(super) fn capture_bindings<'a>(
        &self,
        mesh_keys: impl Iterator<Item = (&'a String, &'a String)>,
        decal_keys: impl Iterator<Item = &'a DecalKey>,
    ) -> PreparedBindings {
        let mut meshes = HashMap::new();
        for (source, material) in mesh_keys {
            let key = &(source.clone(), material.clone());
            if !self.static_meshes.contains_key(key) && !self.surfaces.contains_key(key) {
                continue;
            }
            meshes.entry(key.clone()).or_insert_with(|| {
                (
                    self.static_meshes.get(key).cloned().unwrap_or_default(),
                    self.surfaces
                        .get(key)
                        .map(|surface| (surface.entity, BindingId::of(&surface.handle))),
                )
            });
        }
        let mut decals = HashMap::new();
        let mut static_decals = HashMap::new();
        for key in decal_keys {
            if let Some(value) = self.decals.get(key) {
                decals.insert(key.clone(), value.handle.id());
            }
            if let Some(values) = self.static_decal_bindings.get(key) {
                static_decals.insert(key.clone(), values.clone());
            }
        }
        PreparedBindings {
            meshes,
            decals,
            static_decals,
        }
    }
    pub(super) fn mesh_binding_matches(&self, prepared: &PreparedBindings, key: &MeshKey) -> bool {
        let Some((static_entities, dynamic)) = prepared.meshes.get(key) else {
            return false;
        };
        self.static_meshes
            .get(key)
            .map_or(static_entities.is_empty(), |entities| {
                entities == static_entities
            })
            && match (dynamic, self.surfaces.get(key)) {
                (None, None) => true,
                (Some((entity, binding)), Some(surface)) => {
                    *entity == surface.entity && *binding == BindingId::of(&surface.handle)
                }
                _ => false,
            }
    }
    pub(super) fn decal_binding_matches(
        &self,
        prepared: &PreparedBindings,
        key: &(String, bool),
    ) -> bool {
        prepared
            .static_decals
            .get(key)
            .zip(self.static_decal_bindings.get(key))
            .is_some_and(|(ids, current)| ids == current)
            || prepared
                .decals
                .get(key)
                .zip(self.decals.get(key))
                .is_some_and(|(id, current)| *id == current.handle.id())
    }
    pub(super) fn static_decal_binding(&self, key: &(String, bool)) -> bool {
        self.static_decal_bindings.contains_key(key)
    }
    fn cancel_acquisition(&self) {
        // Dropping a task handle cannot stop synchronous archive or program
        // work already running. Keep the slot until the worker returns.
        if let Some(work) = &self.task {
            work.superseded.store(true, Ordering::Release);
        }
    }

    pub(super) fn retire_acquisition(&mut self) -> bool {
        self.waiting = None;
        self.cancel_acquisition();
        let Some(work) = &mut self.task else {
            return true;
        };
        let task = work
            .task
            .get_mut()
            .unwrap_or_else(|error| error.into_inner());
        if bevy::tasks::block_on(bevy::tasks::futures_lite::future::poll_once(task)).is_none() {
            return false;
        }
        self.task = None;
        true
    }
}

pub(super) fn invalidate_world_models(world: &mut World) {
    if let Some(mut state) = world.get_resource_mut::<RuntimeMaterialCoordinator>() {
        state.cancel_acquisition();
        state.waiting = None;
        state.revision = None;
        state.published_generation = None;
    }
}

fn add_lease(leases: &mut Vec<SourceLease>, lease: &SourceLease) {
    if !leases.iter().any(|old| std::sync::Weak::ptr_eq(old, lease)) {
        leases.push(lease.clone());
    }
}

struct MaterialBinding {
    handle: super::MaterialHandle,
    resident: Vec<(usize, crate::surface_gpu::ImageRole, Handle<Image>)>,
    sort: Option<Result<[u32; 2], String>>,
}

impl MaterialBinding {
    fn prepare(
        world: &World,
        assets: &MaterialAssets,
        handle: super::MaterialHandle,
        images: &[(usize, crate::surface_gpu::ImageRole)],
        sort: Option<Result<[u32; 2], String>>,
    ) -> Result<Self, String> {
        match &handle {
            super::MaterialHandle::Probe(handle)
                if assets.probes.pending.get(handle).is_some()
                    || world
                        .resource::<Assets<super::ProbeMaterial>>()
                        .get(handle)
                        .is_some() => {}
            super::MaterialHandle::Decal(handle)
                if assets.decals.pending.get(handle).is_some()
                    || world
                        .resource::<Assets<super::DecalMaterial>>()
                        .get(handle)
                        .is_some() => {}
            _ => return Err("runtime material binding has no supported asset".into()),
        }
        let queue = world.resource::<super::SceneRenderQueue>();
        let resident = images
            .iter()
            .map(|&(slot, role)| {
                if queue.diffuse_image_materials.get(slot).is_none() {
                    return Err(format!(
                        "runtime material image slot {slot} has no binding list"
                    ));
                }
                queue
                    .diffuse_image_handles
                    .get(slot)
                    .and_then(Option::as_ref)
                    .cloned()
                    .map(|image| (slot, role, image))
                    .ok_or_else(|| {
                        format!("runtime material image slot {slot} has no resident handle")
                    })
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            handle,
            resident,
            sort,
        })
    }

    fn publish(self, world: &mut World, state: &mut RuntimeMaterialCoordinator) {
        let Self {
            handle,
            resident,
            sort,
        } = self;
        match &handle {
            super::MaterialHandle::Probe(handle) => {
                let mut assets = world.resource_mut::<Assets<super::ProbeMaterial>>();
                let material = assets
                    .get_mut(handle)
                    .expect("validated runtime probe material");
                for (_, role, image) in &resident {
                    if *role == crate::surface_gpu::ImageRole::occlusion() {
                        material.base.occlusion_texture = Some(image.clone());
                    } else {
                        *material.extension.image_mut(*role) = Some(image.clone());
                        if role.0 == 0 {
                            material.base.base_color_texture = Some(image.clone());
                        }
                    }
                }
            }
            super::MaterialHandle::Decal(handle) => {
                let mut assets = world.resource_mut::<Assets<super::DecalMaterial>>();
                let material = assets
                    .get_mut(handle)
                    .expect("validated runtime decal material");
                for (_, role, image) in &resident {
                    if *role == crate::surface_gpu::ImageRole::occlusion() {
                        material.base.occlusion_texture = Some(image.clone());
                    } else {
                        *material.extension.image_mut(*role) = Some(image.clone());
                        if role.0 == 0 {
                            material.base.base_color_texture = Some(image.clone());
                        }
                    }
                }
            }
            _ => unreachable!("validated runtime material binding type"),
        }
        {
            let mut queue = world.resource_mut::<super::SceneRenderQueue>();
            if !queue.material_images.contains_key(&handle) {
                state.owned_bindings.insert(handle.clone());
            }
            queue
                .material_images
                .entry(handle.clone())
                .or_insert_with(|| resident.iter().map(|(slot, _, _)| *slot).collect());
            if let Some(sort) = sort {
                queue
                    .material_stage_sorts
                    .entry(handle.clone())
                    .or_insert(sort);
            }
            for (slot, role, _) in &resident {
                let binding = (handle.clone(), *role);
                if !queue.diffuse_image_materials[*slot].contains(&binding) {
                    queue.diffuse_image_materials[*slot].push(binding);
                }
            }
        }
    }
}

fn refresh_images(world: &mut World, state: &RuntimeMaterialCoordinator) {
    let mut surfaces = hashbrown::HashMap::new();
    let mut images = Vec::new();
    for ((_, material), surface) in &state.surfaces {
        surfaces
            .entry(material.clone())
            .or_insert_with(|| surface.images.clone());
        images.extend(surface.images.iter().map(|(_, image)| image.clone()));
    }
    for decal in state.decals.values() {
        images.extend(decal.images.iter().map(|(_, image)| image.clone()));
    }
    for cached in state.cache.values() {
        images.extend(cached.images.iter().cloned());
    }
    if let Some(waiting) = &state.waiting {
        images.extend(waiting.batch.all_images.iter().cloned());
    }
    let mut seen = HashSet::new();
    images.retain(|image| seen.insert(image.path.clone()));
    let mut request = world.resource_mut::<super::usable_effects::DynamicWorldMaterials>();
    request.images = surfaces;
    request.extra_images = images;
    request.image_revision = request.image_revision.wrapping_add(1);
}

fn release_bindings(world: &mut World, state: &mut RuntimeMaterialCoordinator) {
    let mut used = HashSet::new();
    used.extend(state.surfaces.values().map(|item| item.handle.clone()));
    used.extend(
        state
            .decals
            .values()
            .map(|item| super::MaterialHandle::Decal(item.handle.clone())),
    );
    used.extend(state.cache.values().map(|item| item.handle.clone()));
    let retired: Vec<_> = state
        .owned_bindings
        .iter()
        .filter(|handle| !used.contains(*handle))
        .cloned()
        .collect();
    if retired.is_empty() {
        return;
    }
    let mut queue = world.resource_mut::<super::SceneRenderQueue>();
    for handle in retired {
        if let Some(slots) = queue.material_images.remove(&handle) {
            for slot in slots {
                queue.diffuse_image_materials[slot].retain(|(candidate, _)| candidate != &handle);
            }
        }
        queue.material_stage_sorts.remove(&handle);
        state.owned_bindings.remove(&handle);
    }
}

/// Do not enter the exclusive publication system on settled frames.
pub(super) fn needs_update(
    state: Option<Res<RuntimeMaterialCoordinator>>,
    request: Option<Res<super::usable_effects::DynamicWorldMaterials>>,
    decal: Option<Res<super::usable_effects::DynamicDecalMaterials>>,
    images: Option<Res<super::runtime_fx_images::RuntimeFxImages>>,
    prewarm: Res<crate::rendering::bevy_backend::world_effects::DynamicMaterialPrewarm>,
) -> bool {
    let (Some(state), Some(request), Some(decal)) = (state, request, decal) else {
        return false;
    };
    let generation = request.generation;
    if generation != decal.generation {
        return false;
    }
    if images
        .as_deref()
        .and_then(|images| images.failure.as_ref())
        .is_some_and(|(failed, _)| *failed == generation)
        && state.handled_image_failure != Some(generation)
    {
        return true;
    }
    if !state.initialized
        || state.revision != Some(generation)
        || state
            .source_snapshot
            .as_ref()
            .is_none_or(|old| !Arc::ptr_eq(old, &request.leases))
        || state.seen_retired != prewarm.retired_signal.load(Ordering::Acquire)
        || (state.pending_prune && state.leases.iter().any(|lease| lease.strong_count() == 0))
        || equipment_admission::needs_update(&state)
        || state.task.is_some()
        || state.waiting.is_some()
        || state.published_generation != Some(generation)
    {
        return true;
    }
    if request.images_ready != request.image_revision {
        return false;
    }
    (request.completed.load(Ordering::Acquire) != generation
        && request.gpu_completed.load(Ordering::Acquire) == generation)
        || (decal.completed.load(Ordering::Acquire) != generation
            && decal.gpu_completed.load(Ordering::Acquire) == generation)
}

/// Advance a single level-owned material preparation batch. All archive and
/// program decoding is on IO workers; only asset/slot publication runs here.
pub(super) fn coordinate(world: &mut World) {
    let Some(mut state) = world.remove_resource::<RuntimeMaterialCoordinator>() else {
        return;
    };
    let result = coordinate_inner(world, &mut state);
    if let Err(error) = result {
        equipment_admission::failed(world, &mut state, &error);
        super::world_models::failed(world, &error);
        let generation = world
            .get_resource::<super::usable_effects::DynamicWorldMaterials>()
            .map_or(0, |request| request.generation);
        if generation != 0 {
            bevy::log::warn!("Runtime FX material preparation failed: {error}");
            if let Some(request) =
                world.get_resource::<super::usable_effects::DynamicWorldMaterials>()
            {
                request.failed.store(generation, Ordering::Release);
            }
            if let Some(request) =
                world.get_resource::<super::usable_effects::DynamicDecalMaterials>()
            {
                request.failed.store(generation, Ordering::Release);
            }
        }
        state.cancel_acquisition();
        state.waiting = None;
        if world
            .get_resource::<super::runtime_fx_images::RuntimeFxImages>()
            .and_then(|images| images.failure.as_ref())
            .is_some_and(|(failed, _)| *failed == generation)
        {
            state.handled_image_failure = Some(generation);
        }
        refresh_images(world, &state);
        state.published_generation = Some(generation);
    }
    world.insert_resource(state);
}

fn coordinate_inner(
    world: &mut World,
    state: &mut RuntimeMaterialCoordinator,
) -> Result<(), String> {
    use crate::rendering::bevy_backend::{
        particle_meshes::ParticleMeshProxy,
        projected_decals::{DynamicProxyReadiness, ProjectedDecalProxy, ProxyReadinessBatch},
        world_effects::DynamicMaterialPrewarm,
    };
    let Some(request) = world.get_resource::<super::usable_effects::DynamicWorldMaterials>() else {
        return Ok(());
    };
    let generation = request.generation;
    let Some(decal_request) = world.get_resource::<super::usable_effects::DynamicDecalMaterials>()
    else {
        return Ok(());
    };
    if generation != decal_request.generation {
        return Ok(());
    }
    if state.handled_image_failure != Some(generation) {
        if let Some((_, error)) = world
            .get_resource::<super::runtime_fx_images::RuntimeFxImages>()
            .and_then(|images| images.failure.as_ref())
            .filter(|(failed, _)| *failed == generation)
        {
            return Err(error.clone());
        }
    }
    let retired = world
        .resource::<DynamicMaterialPrewarm>()
        .retired_signal
        .load(Ordering::Acquire);
    equipment_admission::retire_expired(state);
    //An actor can change its source lease without changing any immutable
    //material input. Refresh ownership independently of GPU generation.
    if state
        .source_snapshot
        .as_ref()
        .is_none_or(|old| !Arc::ptr_eq(old, &request.leases))
    {
        if state.revision == Some(generation) {
            for lease in request.leases.iter() {
                add_lease(&mut state.leases, lease);
                let Some(source) = lease.upgrade() else {
                    continue;
                };
                let meshes = source.world_meshes();
                let decals = source.decal_materials();
                for cached in state.cache.values_mut() {
                    let owns = cached.consumers.iter().any(|consumer| match consumer {
                        MaterialConsumer::Mesh((name, material)) => meshes
                            .iter()
                            .any(|(source, path, _)| source == name && path == material),
                        MaterialConsumer::Decal(key) => decals.contains(key),
                        _ => false,
                    });
                    if owns {
                        add_lease(&mut cached.leases, lease);
                    }
                }
            }
            //Keep real older tails represented until their weak owner dies.
            //Existing expiry/prune uses the SAME generation and real keys.
            state.pending_prune |= state.leases.iter().any(|old| {
                !request
                    .leases
                    .iter()
                    .any(|current| std::sync::Weak::ptr_eq(old, current))
            });
        }
        state.source_snapshot = Some(request.leases.clone());
    }
    let expired = state.pending_prune && state.leases.iter().any(|lease| lease.strong_count() == 0);
    if state.initialized
        && state.revision == Some(generation)
        && state.seen_retired == retired
        && !expired
        && state.task.is_none()
        && state.waiting.is_none()
        && state.published_generation == Some(generation)
    {
        if request.images_ready == request.image_revision {
            if request.gpu_completed.load(Ordering::Acquire) == generation {
                request.completed.store(generation, Ordering::Release);
            }
            if decal_request.gpu_completed.load(Ordering::Acquire) == generation {
                decal_request.completed.store(generation, Ordering::Release);
            }
        }
        return Ok(());
    }
    let leases = request.leases.clone();
    let world_gpu = request.gpu_completed.clone();
    let world_completed = request.completed.clone();
    let world_failed = request.failed.clone();
    let decal_gpu = decal_request.gpu_completed.clone();
    let decal_completed = decal_request.completed.clone();
    if !state.initialized {
        let mut query = world.query::<(Entity, &ParticleMeshProxy)>();
        for (entity, proxy) in query.iter(world) {
            state
                .static_meshes
                .entry((proxy.source.clone(), proxy.material.clone()))
                .or_default()
                .push(entity);
        }
        let mut query = world.query::<(
            Entity,
            &ProjectedDecalProxy,
            Option<&MeshMaterial3d<super::DecalMaterial>>,
        )>();
        state.static_decals.extend(
            query
                .iter(world)
                .map(|(_, proxy, _)| (proxy.material.clone(), proxy.world)),
        );
        for (entity, proxy, material) in query.iter(world) {
            if let Some(material) = material {
                state
                    .static_decal_bindings
                    .entry((proxy.material.clone(), proxy.world))
                    .or_default()
                    .push((entity, material.0.id()));
            }
        }
        state.initialized = true;
    }
    let retirement_changed = state.seen_retired != retired;
    if retirement_changed {
        state.pending_prune = true;
    }
    let expired = state.pending_prune && state.leases.iter().any(|lease| lease.strong_count() == 0);
    let changed = state.revision != Some(generation) || retirement_changed || expired;
    if changed {
        state.cancel_acquisition();
        state.waiting = None;
        state.published_generation = None;
        for lease in leases.iter() {
            add_lease(&mut state.leases, lease);
        }
        state.leases.retain(|lease| lease.strong_count() != 0);
        state.pending_prune = state.leases.iter().any(|old| {
            !leases
                .iter()
                .any(|active| std::sync::Weak::ptr_eq(old, active))
        });
        let mut mesh_leases: HashMap<MeshKey, Vec<SourceLease>> = HashMap::new();
        let mut decal_leases: HashMap<DecalKey, Vec<SourceLease>> = HashMap::new();
        for lease in &state.leases {
            let Some(source) = lease.upgrade() else {
                continue;
            };
            for (mesh, material, _) in source.world_meshes() {
                add_lease(mesh_leases.entry((mesh, material)).or_default(), lease);
            }
            for key in source.decal_materials() {
                add_lease(decal_leases.entry(key).or_default(), lease);
            }
        }
        let obsolete: Vec<_> = state
            .surfaces
            .keys()
            .filter(|key| !mesh_leases.contains_key(*key))
            .cloned()
            .collect();
        for key in obsolete {
            if let Some(surface) = state.surfaces.remove(&key) {
                state.binding_revision = state.binding_revision.wrapping_add(1);
                world.despawn(surface.entity);
            }
        }
        let previous_decals = state.decals.len();
        state.decals.retain(|key, _| decal_leases.contains_key(key));
        if state.decals.len() != previous_decals {
            state.binding_revision = state.binding_revision.wrapping_add(1);
        }
        {
            let mut publication =
                world.resource_mut::<super::usable_effects::DynamicDecalMaterials>();
            publication.prepared_generation = None;
            if state.decals.len() != previous_decals {
                // Withdraw dead leases independently of replacement readiness.
                // This snapshot can only lose entries until publication below.
                Arc::make_mut(&mut publication.prepared)
                    .retain(|item| state.decals.contains_key(&(item.name.clone(), item.world)));
                publication.prepared_revision = publication.prepared_revision.wrapping_add(1);
            }
        }
        for cached in state.cache.values_mut() {
            cached.leases.retain(|lease| lease.strong_count() != 0);
            cached.equipment.retain(|lease| lease.strong_count() != 0);
            cached.attachments.retain(|lease| lease.strong_count() != 0);
            cached
                .world_models
                .retain(|lease| lease.strong_count() != 0);
            for consumer in &cached.consumers {
                let owners = match consumer {
                    MaterialConsumer::Mesh(key) => mesh_leases.get(key),
                    MaterialConsumer::Decal(key) => decal_leases.get(key),
                    MaterialConsumer::Equipment(_)
                    | MaterialConsumer::Attachment(_)
                    | MaterialConsumer::WorldModel(_) => None,
                };
                if let Some(owners) = owners {
                    for lease in owners {
                        add_lease(&mut cached.leases, lease);
                    }
                }
            }
        }
        let old_cache: Vec<_> = state
            .cache
            .iter()
            .filter(|(_, cached)| {
                cached.leases.is_empty()
                    && cached.equipment.is_empty()
                    && cached.attachments.is_empty()
                    && cached.world_models.is_empty()
            })
            .map(|(key, _)| key.clone())
            .collect();
        for (name, geometry) in old_cache {
            world
                .resource_mut::<RuntimeMaterialOwner>()
                .cache
                .remove_dynamic(&name, geometry);
            state.cache.remove(&(name, geometry));
        }
        release_bindings(world, state);
        refresh_images(world, state);
        // Released bindings may remove the ProbeMaterial handles used by
        // authored material effects. Rebuild the placement map before the
        // next frame can evaluate a burning effect against stale targets.
        rebuild_material_effect_targets(world);
        state.revision = Some(generation);
        state.seen_retired = retired;
    }
    if let Some(work) = &mut state.task {
        let task = work
            .task
            .get_mut()
            .unwrap_or_else(|error| error.into_inner());
        if let Some(result) =
            bevy::tasks::block_on(bevy::tasks::futures_lite::future::poll_once(task))
        {
            let task_generation = work.generation;
            let superseded = work.superseded.load(Ordering::Acquire);
            state.task = None;
            if !superseded && task_generation == generation {
                state.waiting = Some(WaitingMaterialBatch {
                    generation,
                    batch: result?,
                });
                refresh_images(world, state);
            }
        }
    }
    if state.waiting.is_some() {
        let request = world.resource::<super::usable_effects::DynamicWorldMaterials>();
        if request.images_ready == request.image_revision {
            let mapping = {
                let images = world.resource::<super::runtime_fx_images::RuntimeFxImages>();
                state
                    .waiting
                    .as_ref()
                    .unwrap()
                    .batch
                    .image_paths
                    .iter()
                    .map(|path| {
                        images.slot(path).ok_or_else(|| {
                            format!("runtime image {path} has no registered scene slot")
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?
            };
            let waiting = state.waiting.take().unwrap();
            if waiting.generation == generation {
                publish_batch(world, state, waiting.batch, &mapping)?;
            }
            refresh_images(world, state);
            state.published_generation = None;
        }
    }
    if state.task.is_some() || state.waiting.is_some() {
        return Ok(());
    }
    if state.published_generation == Some(generation) && !changed {
        let images = world.resource::<super::usable_effects::DynamicWorldMaterials>();
        if images.images_ready == images.image_revision {
            if world_gpu.load(Ordering::Acquire) == generation {
                world_completed.store(generation, Ordering::Release);
            }
            if decal_gpu.load(Ordering::Acquire) == generation {
                decal_completed.store(generation, Ordering::Release);
            }
        }
        return Ok(());
    }
    let live: Vec<_> = state
        .leases
        .iter()
        .filter_map(SourceLease::upgrade)
        .collect();
    let sources = Arc::new(FxSources::with_additions(
        &FxSources::default(),
        live.iter().map(Arc::as_ref),
    ));
    let meshes: HashSet<_> = sources
        .world_meshes()
        .into_iter()
        .map(|(source, material, _)| (source, material))
        .filter(|key| !state.static_meshes.contains_key(key) && !state.surfaces.contains_key(key))
        .collect();
    let decals: Vec<_> = sources
        .decal_materials()
        .into_iter()
        .filter(|key| !state.static_decals.contains(key) && !state.decals.contains_key(key))
        .collect();
    let equipment = equipment_admission::requested(world, state);
    let attachments = equipment_admission::requested_attachments(world, state);
    let world_models = super::world_models::requested(world);
    if !meshes.is_empty()
        || !decals.is_empty()
        || !equipment.is_empty()
        || !attachments.is_empty()
        || !world_models.is_empty()
    {
        let mut requests: Vec<_> = meshes
            .iter()
            .map(|(_, material)| (material.clone(), MaterialGeometry::Model))
            .collect();
        requests.extend(
            equipment
                .iter()
                .flat_map(|request| {
                    request
                        .descriptor
                        .visual
                        .iter()
                        .flat_map(|visual| visual.geometry.surfaces.iter())
                })
                .filter(|surface| !crate::material::is_null_material(&surface.material_path))
                .map(|surface| (surface.material_path.clone(), MaterialGeometry::Model)),
        );
        requests.extend(attachments.iter().flat_map(|request| {
            request
                .descriptor
                .material_requests()
                .into_iter()
                .map(|path| (path, MaterialGeometry::Model))
        }));
        requests.extend(world_models.iter().flat_map(|request| {
            request
                .descriptor
                .material_requests()
                .into_iter()
                .map(|path| (path, MaterialGeometry::Model))
        }));
        requests.extend(decals.iter().map(|(name, world)| {
            (
                name.clone(),
                if *world {
                    MaterialGeometry::World
                } else {
                    MaterialGeometry::Model
                },
            )
        }));
        let mut snapshot = MaterialSnapshot::capture(
            world.resource::<RuntimeMaterialOwner>(),
            world.resource::<super::SceneRenderQueue>(),
            &requests,
            world.resource::<Assets<super::ProbeMaterial>>(),
            world.resource::<Assets<super::DecalMaterial>>(),
        )?;
        let assets = MaterialAssets::new(world, &mut snapshot);
        let scene = world.resource::<super::SceneData>();
        let catalog = scene
            .catalog
            .clone()
            .ok_or("runtime material catalog is absent")?;
        let environment = scene.environment_render_parameters.clone();
        let probes = scene.environment_probes.clone();
        let programs = world.resource::<super::ProgramCacheSource>().0.clone();
        let particles = world
            .resource::<super::usable_effects::ParticleResourceOwner>()
            .0
            .clone();
        let cancelled = world
            .resource::<super::usable_effects::UsableEffects>()
            .cancellation_token();
        let superseded = Arc::new(AtomicBool::new(false));
        let work = MaterialWork {
            bindings: world.resource::<RuntimeMaterialOwner>().bindings.clone(),
            catalog,
            environment,
            probes,
            programs,
            particles,
            sources,
            decal_requests: decals,
            mesh_requests: meshes,
            snapshot,
            assets,
            cancelled,
            superseded: superseded.clone(),
            equipment_reservations: (!equipment.is_empty() || !attachments.is_empty()).then(|| {
                crate::rendering::bevy_backend::entity_preparation::Reservations::new(world)
            }),
            world_reservations: (!world_models.is_empty()).then(|| {
                crate::rendering::bevy_backend::entity_preparation::Reservations::new(world)
            }),
            player_depth_hack: if equipment.is_empty() && attachments.is_empty() {
                0.0
            } else {
                world
                    .get_resource::<super::player_arms::PlayerArms>()
                    .ok_or("equipment render owner is absent")?
                    .player_depth_hack
            },
            equipment,
            attachments,
            world_models,
        };
        state.task = Some(PendingMaterialWork {
            generation,
            superseded,
            task: Mutex::new(bevy::tasks::IoTaskPool::get().spawn(async move { work.prepare() })),
        });
        return Ok(());
    }
    if state.published_generation != Some(generation) || changed {
        if state.published_binding_revision != state.binding_revision {
            //A replacement binding needs its OWN render acknowledgement,
            //even if source/material input generation is unchanged.
            world_gpu.store(0, Ordering::Release);
            world_completed.store(0, Ordering::Release);
            state.published_binding_revision = state.binding_revision;
        }
        let desired: HashSet<_> = sources
            .world_meshes()
            .into_iter()
            .map(|(source, material, _)| (source, material))
            .collect();
        let mut proxies = Vec::new();
        for key in desired {
            if let Some(entities) = state.static_meshes.get(&key) {
                proxies.extend(entities.iter().copied());
            }
            if let Some(surface) = state.surfaces.get(&key) {
                proxies.push(surface.entity);
            }
        }
        let alpha = proxies
            .iter()
            .filter_map(|&entity| {
                let surface = &world
                    .get::<super::particle_surface::ParticleSurfaceAlpha>(entity)?
                    .0;
                (surface.depth.is_ok() && surface.lit.is_ok()).then(|| (entity, surface.clone()))
            })
            .collect();
        let mut ready = world.resource_mut::<DynamicProxyReadiness>();
        ready.world_meshes = ProxyReadinessBatch {
            generation,
            proxies: Arc::new(proxies),
            alpha: Arc::new(alpha),
            completed: world_gpu.clone(),
            failed: world_failed.clone(),
        };
        drop(ready);
        let mut decal = world.resource_mut::<super::usable_effects::DynamicDecalMaterials>();
        decal.prepared = Arc::new(state.decals.values().cloned().collect());
        decal.prepared_generation = Some(generation);
        decal.prepared_revision = decal.prepared_revision.wrapping_add(1);
        state.published_generation = Some(generation);
    }
    let image_ready = {
        let request = world.resource::<super::usable_effects::DynamicWorldMaterials>();
        request.images_ready == request.image_revision
    };
    if image_ready && world_gpu.load(Ordering::Acquire) == generation {
        world_completed.store(generation, Ordering::Release);
    }
    if image_ready && decal_gpu.load(Ordering::Acquire) == generation {
        decal_completed.store(generation, Ordering::Release);
    }
    Ok(())
}

fn publish_batch(
    world: &mut World,
    state: &mut RuntimeMaterialCoordinator,
    batch: PreparedBatch,
    slots: &[usize],
) -> Result<(), String> {
    let PreparedBatch {
        assets,
        mut equipment,
        mut attachments,
        world_models,
        mut equipment_commands,
        probe_records,
        surfaces,
        surface_images,
        decals,
        cache,
        image_paths: _,
        all_images,
        dependencies,
        shadow_materials,
        vegetation,
    } = batch;
    if all_images.len() != slots.len() {
        return Err("runtime material slot mapping has the wrong length".into());
    }
    let images_by_slot: HashMap<_, _> = slots
        .iter()
        .copied()
        .zip(all_images.iter().cloned())
        .collect();
    let mapped = world
        .resource::<RuntimeMaterialOwner>()
        .cache
        .map_dynamic(cache, slots)?;
    let mapped = mapped
        .into_iter()
        .map(|(name, geometry, material)| {
            let key = (name, geometry);
            if !dependencies.contains_key(&key) {
                return Err("runtime cached material has no traced request owner".into());
            }
            let binding = MaterialBinding::prepare(
                world,
                &assets,
                material.handle.clone(),
                &material.images,
                Some(material.stage_sort.clone()),
            )?;
            Ok((key, material, binding))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let surfaces = surfaces
        .into_iter()
        .map(|surface| {
            let roles = surface
                .images
                .iter()
                .map(|(slot, role)| {
                    slots
                        .get(*slot)
                        .copied()
                        .map(|slot| (slot, *role))
                        .ok_or("runtime surface image mapping is incomplete")
                })
                .collect::<Result<Vec<_>, _>>()?;
            let binding = MaterialBinding::prepare(
                world,
                &assets,
                super::MaterialHandle::Probe(surface.handle.clone()),
                &roles,
                None,
            )?;
            Ok((surface, binding))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let image_owner = world.resource::<super::runtime_fx_images::RuntimeFxImages>();
    let decals = decals
        .into_iter()
        .map(|decal| {
            let roles = decal
                .images
                .iter()
                .map(|(role, image)| {
                    image_owner
                        .slot(&image.path)
                        .map(|slot| (slot, *role))
                        .ok_or_else(|| {
                            format!("runtime decal image {} is not registered", image.path)
                        })
                })
                .collect::<Result<Vec<_>, _>>()?;
            let binding = MaterialBinding::prepare(
                world,
                &assets,
                super::MaterialHandle::Decal(decal.handle.clone()),
                &roles,
                None,
            )?;
            Ok((decal, binding))
        })
        .collect::<Result<Vec<_>, String>>()?;

    // Nothing in the exclusive world can replace these resolved dependencies
    // between validation and publication. Unpublished batches drop normally.
    let lease_for = |consumer: &MaterialConsumer, source: &FxSources| match consumer {
        MaterialConsumer::Mesh(key) => source
            .world_meshes()
            .iter()
            .any(|(mesh, material, _)| mesh == &key.0 && material == &key.1),
        MaterialConsumer::Decal(key) => source.decal_materials().contains(key),
        MaterialConsumer::Equipment(_)
        | MaterialConsumer::Attachment(_)
        | MaterialConsumer::WorldModel(_) => false,
    };
    for (key, consumers) in &dependencies {
        if let Some(cached) = state.cache.get_mut(key) {
            cached.consumers.extend(consumers.iter().cloned());
            equipment_admission::add_material_leases(
                &state.equipment,
                consumers,
                &mut cached.equipment,
            );
            equipment_admission::add_attachment_leases(
                &state.equipment,
                consumers,
                &mut cached.attachments,
            );
            super::world_models::add_leases(
                world,
                consumers.iter().filter_map(|consumer| {
                    if let MaterialConsumer::WorldModel(id) = consumer {
                        Some(*id)
                    } else {
                        None
                    }
                }),
                &mut cached.world_models,
            );
            for lease in &state.leases {
                if let Some(source) = lease.upgrade() {
                    if consumers
                        .iter()
                        .any(|consumer| lease_for(consumer, &source))
                    {
                        add_lease(&mut cached.leases, lease);
                    }
                }
            }
        }
    }
    let equipment_entities =
        equipment_admission::model_entities(world, &state.equipment, &equipment)?;
    for attachment in &attachments {
        super::equipment_attachment_admission::validate(
            world,
            attachment.entity,
            &attachment.model,
        )?;
    }
    for model in &world_models {
        super::world_models::validate(world, model)?;
    }
    // Reserved identities become live before any proxy entity is spawned.
    assets.publish(world);
    {
        let mut owners = world.resource_mut::<super::ShadowMaterials>();
        for (handle, inputs) in shadow_materials.map {
            owners.map.entry(handle).or_insert(inputs);
        }
        let mut meshes = world.resource_mut::<super::VegetationMeshInputs>();
        for (mesh, inputs) in vegetation.0 {
            meshes.0.entry(mesh).or_insert(inputs);
        }
    }
    for (key, material, binding) in mapped {
        world.resource_mut::<RuntimeMaterialOwner>().cache.insert(
            key.0.clone(),
            key.1,
            Some(material.clone()),
        );
        binding.publish(world, state);
        let images = material
            .images
            .iter()
            .filter_map(|(slot, _)| images_by_slot.get(slot).cloned())
            .collect();
        let consumers = &dependencies[&key];
        let mut leases = Vec::new();
        for lease in &state.leases {
            if let Some(source) = lease.upgrade() {
                if consumers
                    .iter()
                    .any(|consumer| lease_for(consumer, &source))
                {
                    add_lease(&mut leases, lease);
                }
            }
        }
        let mut equipment_leases = Vec::new();
        equipment_admission::add_material_leases(
            &state.equipment,
            consumers,
            &mut equipment_leases,
        );
        let mut attachment_leases = Vec::new();
        equipment_admission::add_attachment_leases(
            &state.equipment,
            consumers,
            &mut attachment_leases,
        );
        let mut world_model_leases = Vec::new();
        super::world_models::add_leases(
            world,
            consumers.iter().filter_map(|consumer| {
                if let MaterialConsumer::WorldModel(id) = consumer {
                    Some(*id)
                } else {
                    None
                }
            }),
            &mut world_model_leases,
        );
        state.cache.insert(
            key,
            CacheLease {
                handle: material.handle,
                images,
                leases,
                consumers: consumers.clone(),
                equipment: equipment_leases,
                attachments: attachment_leases,
                world_models: world_model_leases,
            },
        );
    }
    if let Some(commands) = &mut equipment_commands {
        for model in &mut equipment {
            model.assign_probe_slots(&probe_records, world, commands)?;
        }
        for attachment in &mut attachments {
            attachment
                .model
                .assign_probe_slots(Some(&probe_records), world, commands)?;
        }
    }
    if let Some(commands) = equipment_commands {
        commands.publish(world);
    }
    if !equipment.is_empty() {
        for model in equipment {
            let id = model.entity();
            let surfaces = model.pipeline_surfaces();
            world
                .resource_mut::<super::player_arms::PlayerArms>()
                .publish_equipment_model(model)?;
            super::world_models::register_pipelines(world, id, surfaces)?;
        }
    }
    for entity in equipment_entities {
        super::equipment_identity::mark_rendered(world, entity)?;
    }
    for attachment in attachments {
        super::equipment_attachment_admission::publish(world, attachment.entity, attachment.model)?;
    }
    for model in world_models {
        super::world_models::publish(world, model)?;
    }
    for (surface, binding) in surfaces {
        let key = (surface.source.clone(), surface.material.clone());
        let images = surface_images
            .get(&surface.material)
            .cloned()
            .unwrap_or_default();
        let handle = binding.handle.clone();
        binding.publish(world, state);
        let entity = surface.publish(world);
        state.surfaces.insert(
            key,
            SurfaceLease {
                entity,
                handle,
                images,
            },
        );
        state.binding_revision = state.binding_revision.wrapping_add(1);
    }
    for (decal, binding) in decals {
        binding.publish(world, state);
        state
            .decals
            .insert((decal.name.clone(), decal.world), decal);
        state.binding_revision = state.binding_revision.wrapping_add(1);
    }
    rebuild_material_effect_targets(world);
    Ok(())
}

/// Source-owned read-only worker/publication state for opt-in admission logs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CoordinatorSnapshot {
    pub initialized: bool,
    pub revision: Option<u64>,
    pub published_generation: Option<u64>,
    pub task_generation: Option<u64>,
    pub waiting_generation: Option<u64>,
    pub handled_image_failure: Option<u64>,
    pub image_failure: Option<(u64, String)>,
}
pub(super) fn observe_coordinator(world: &World) -> Result<CoordinatorSnapshot, String> {
    let state = world
        .get_resource::<RuntimeMaterialCoordinator>()
        .ok_or("FX admission has no material coordinator")?;
    let images = world
        .get_resource::<super::runtime_fx_images::RuntimeFxImages>()
        .ok_or("FX admission has no runtime image owner")?;
    Ok(CoordinatorSnapshot {
        initialized: state.initialized,
        revision: state.revision,
        published_generation: state.published_generation,
        task_generation: state.task.as_ref().map(|task| task.generation),
        waiting_generation: state.waiting.as_ref().map(|waiting| waiting.generation),
        handled_image_failure: state.handled_image_failure,
        image_failure: images.failure.clone(),
    })
}
