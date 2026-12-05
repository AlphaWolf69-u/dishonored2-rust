//! Installed particle definitions and shared material preparation. Both player
//! and world FX use this loader; playback ownership stays with their caller.
use std::sync::{Arc, Weak};

use hashbrown::{HashMap, HashSet};

use super::material::ParticleMaterial;
use crate::{
    archive::Catalog,
    assets::{
        entities::Value,
        fx::{particle_declaration, particle_system},
    },
    gameplay::options::decl::read_edit,
    shader_cache::ProgramLibrary,
};

fn check_active(cancelled: Option<&dyn Fn() -> bool>) -> Result<(), String> {
    if cancelled.is_some_and(|stop| stop()) {
        return Err("particle acquisition cancelled".into());
    }
    Ok(())
}

/// Level-scoped fast lookup table, shared by player and world effects.
/// Catalog resource identities own declaration and PMODEL residency. The
/// original declarations/resources are immutable; only emitters own simulation
/// state. These host caches never share a particle's age, RNG or pool slot.
pub struct ParticleResources {
    images: super::image_resources::ParticleImages,
    quad_materials: HashMap<String, Weak<crate::rendering::screen_quad::ScreenQuadMaterial>>,
    pub(super) decal_resources: crate::assets::decal::DecalResources,
    declarations: HashMap<String, Result<Arc<particle_declaration::ParticleDeclaration>, String>>,
    models: HashMap<String, Arc<crate::assets::particle_model::ParticleModel>>,
    field_images: HashMap<String, Arc<crate::assets::fx::particle_field::FieldPixels>>,
    // The render cache may keep a material alive independently of its FX.
    // Two strong cache entries would each appear to have another consumer.
    materials: HashMap<String, Weak<ParticleMaterial>>,
    world_materials: HashMap<String, Result<bool, String>>,
    pub declaration_requests: usize,
    pub declaration_reads: usize,
    pub model_reads: usize,
    pub field_image_reads: usize,
    pub material_reads: usize,
    shared: bool,
    parameter_blocks: Option<Box<crate::assets::parm_block::ParmBlockSources>>,
}
impl Default for ParticleResources {
    fn default() -> Self {
        Self {
            images: Default::default(),
            quad_materials: Default::default(),
            decal_resources: Default::default(),
            declarations: Default::default(),
            models: Default::default(),
            field_images: Default::default(),
            materials: Default::default(),
            world_materials: Default::default(),
            declaration_requests: 0,
            declaration_reads: 0,
            model_reads: 0,
            field_image_reads: 0,
            material_reads: 0,
            shared: true,
            parameter_blocks: None,
        }
    }
}
impl ParticleResources {
    pub(crate) fn image(
        &mut self,
        catalog: &Catalog,
        source: &str,
    ) -> Result<Arc<super::image_resources::ParticleImage>, String> {
        self.images.image(catalog, source)
    }
    pub(crate) fn quad_material(
        &mut self,
        catalog: &Catalog,
        library: &mut ProgramLibrary,
        name: &str,
    ) -> Result<Arc<crate::rendering::screen_quad::ScreenQuadMaterial>, String> {
        if let Some(material) = self.quad_materials.get(name).and_then(Weak::upgrade) {
            return Ok(material);
        }
        let material = Arc::new(crate::rendering::screen_quad::ScreenQuadMaterial::load(
            catalog, library, self, name,
        )?);
        self.quad_materials
            .insert(name.to_owned(), Arc::downgrade(&material));
        Ok(material)
    }
    pub fn use_scene_images(&mut self) {
        self.images.use_scene_images();
    }
    pub fn scene_image(
        &mut self,
        catalog: &Catalog,
        name: &str,
    ) -> Result<Option<Arc<super::image_resources::ParticleImage>>, String> {
        self.images.scene_image(catalog, name)
    }
    pub fn images(&self) -> impl Iterator<Item = Arc<super::image_resources::ParticleImage>> + '_ {
        self.images.images()
    }

    /// Acquisition caches cannot promote an otherwise unused asset into GPU
    /// residency. Runtime declarations/materials own their required backing.
    pub fn retire_unused(&mut self) {
        let before = (
            self.declarations.len(),
            self.materials.len(),
            self.models.len(),
            self.field_images.len(),
        );
        // 0607f0 reuses registered identities, including failed loads. Do not
        // turn retirement into a retry loop for immutable source failures.
        self.declarations.retain(|_, value| match value {
            Ok(value) => Arc::strong_count(value) > 1,
            Err(_) => true,
        });
        self.materials.retain(|_, value| value.strong_count() != 0);
        self.quad_materials
            .retain(|_, value| value.strong_count() != 0);
        self.models.retain(|_, value| Arc::strong_count(value) > 1);
        self.field_images
            .retain(|_, value| Arc::strong_count(value) > 1);
        let (images, payload_bytes) = self.images.retire_unused();
        if self
            .parameter_blocks
            .as_mut()
            .is_some_and(|blocks| blocks.retire_unused())
        {
            self.parameter_blocks = None;
        }
        if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
            eprintln!("MEMORY particle cache retirement: declarations={} materials={} models={} fields={} images={} acquisition_payload_bytes={}",
                before.0 - self.declarations.len(), before.1 - self.materials.len(),
                before.2 - self.models.len(), before.3 - self.field_images.len(), images, payload_bytes);
        }
    }

    pub fn report_scene_images(&self, paths: &[String]) {
        self.images.report_scene_overlap(paths);
    }

    /// Diagnostic acquisition A/B; production always shares immutable assets.
    pub fn debug_set_sharing(&mut self, shared: bool) {
        self.shared = shared;
    }
    fn model(
        &mut self,
        catalog: &Catalog,
        resource: &str,
        marker: u8,
        cancelled: Option<&dyn Fn() -> bool>,
    ) -> Result<(), String> {
        check_active(cancelled)?;
        if self.models.contains_key(resource) {
            return Ok(());
        }
        let model = crate::assets::fx::particle_resources::model(
            catalog,
            resource,
            marker,
            self.shared,
            cancelled,
            || {
                self.model_reads += 1;
                crate::assets::particle_model::load(catalog, resource, cancelled)?
                    .map(Arc::new)
                    .ok_or_else(|| format!("missing particle model {resource}"))
            },
        )?;
        check_active(cancelled)?;
        self.models.insert(resource.to_owned(), model);
        Ok(())
    }
    fn declaration(
        &mut self,
        catalog: &Catalog,
        path: &str,
        cancelled: Option<&dyn Fn() -> bool>,
    ) -> Result<Arc<particle_declaration::ParticleDeclaration>, String> {
        check_active(cancelled)?;
        self.declaration_requests += 1;
        let key = path.replace('\\', "/").to_ascii_lowercase();
        if self.shared {
            if let Some(loaded) = self.declarations.get(&key) {
                return loaded.clone();
            }
        }
        let loaded = crate::assets::fx::particle_resources::declaration(
            catalog,
            path,
            self.shared,
            cancelled,
            |marker| {
                self.declaration_reads += 1;
                let _tag = crate::platform::allocation_tags::tag("particle definitions");
                // Preserve archive IO failures distinctly from absent declarations.
                let mut read_error = None;
                let mut read = |path: &str| match catalog.read_cancellable(path, cancelled) {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        read_error = Some(format!("{path}: {error}"));
                        None
                    }
                };
                let fields = read_edit(&mut read, "particledt", path);
                if let Some(error) = read_error {
                    return Err(error);
                }
                let fields = fields?;
                check_active(cancelled)?;
                let mut declaration = particle_declaration::declaration(&fields)
                    .map_err(|error| format!("{path}: {error}"))?;
                // Emission meshes are dedicated PMODEL archive resources,
                // independent of the ordinary rendered-prop mesh loader.
                let havok_stages = declaration
                    .havok_stages
                    .iter_mut()
                    .map(|stage| &mut stage.stage);
                for stage in declaration.stages.iter_mut().chain(havok_stages) {
                    check_active(cancelled)?;
                    for field in stage
                        .spawn_fields
                        .iter_mut()
                        .chain(&mut stage.vector_fields)
                        .chain(&mut stage.acceleration_fields)
                    {
                        for texture in &mut field.textures {
                            check_active(cancelled)?;
                            let Some(source) = &texture.source else {
                                continue;
                            };
                            let resource = catalog
                                .image_resource(source)
                                .ok_or_else(|| format!("missing field image alias {source}"))?;
                            if !self.field_images.contains_key(resource) {
                                let pixels = crate::assets::fx::particle_resources::field(
                                    catalog,
                                    resource,
                                    self.shared,
                                    cancelled,
                                    || {
                                        self.field_image_reads += 1;
                                        let bytes = catalog
                                            .read_cancellable(resource, cancelled)
                                            .map_err(|error| format!("{resource}: {error}"))?
                                            .ok_or_else(|| {
                                                format!("missing field image {resource}")
                                            })?;
                                        Ok(Arc::new(
                                            crate::assets::fx::particle_field::FieldPixels::read(
                                                &bytes,
                                            )
                                            .map_err(|error| format!("{resource}: {error}"))?,
                                        ))
                                    },
                                )?;
                                check_active(cancelled)?;
                                self.field_images.insert(resource.to_owned(), pixels);
                            }
                            texture.pixels = Some(self.field_images[resource].clone());
                        }
                    }
                    for (source, model) in [
                        (&stage.spawn_mesh.source, &mut stage.spawn_mesh.model),
                        (&stage.velocity_mesh.source, &mut stage.velocity_mesh.model),
                    ] {
                        let Some(source) = source else { continue };
                        let resource = crate::assets::particle_model::resource_path(source)?;
                        self.model(catalog, &resource, marker, cancelled)?;
                        *model = Some(self.models[&resource].clone());
                    }
                    for mesh in &mut stage.meshes {
                        let Some(source) = &mesh.source else { continue };
                        let resource = crate::assets::particle_model::resource_path(source)?;
                        self.model(catalog, &resource, marker, cancelled)?;
                        mesh.model = Some(self.models[&resource].clone());
                    }
                }
                for stage in &mut declaration.havok_stages {
                    let Some(source) = &stage.collisions.mesh else {
                        continue;
                    };
                    let resource = crate::assets::particle_model::resource_path(source)?;
                    self.model(catalog, &resource, marker, cancelled)?;
                    let hull = crate::assets::fx::particle_havok_stage::CollisionHull::build(
                        &self.models[&resource],
                        stage.collisions.bounding_box,
                    )
                    .map_err(|error| format!("{path}: {source}: {error}"))?;
                    stage.collisions.hull = Some(Arc::new(hull));
                }

                Ok(Arc::new(declaration))
            },
        );
        check_active(cancelled)?;
        self.declarations.insert(key, loaded.clone());
        loaded
    }
}

/// Exercise the real declaration owner with a stop after an installed member
/// was read, then reacquire in the same catalog and worker cache.
#[cfg(feature = "game")]
pub(crate) fn observe_cancelled_declaration(
    base: &std::path::Path,
    name: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::open(base)?;
    let path = format!("generated/decls/particledt/{name}.decl");
    if catalog.kind(&path) != Some("particledt") || catalog.has_overlay_file(&path) {
        return Err("expected an installed particle declaration".into());
    }
    let cancelled =
        || crate::loading::catalog_read_recorded(catalog.identity(), "particledt", &path);
    let mut resources = ParticleResources::default();
    let stopped = resources
        .declaration(&catalog, name, Some(&cancelled))
        .is_err_and(|error| error.contains("acquisition cancelled"));
    let reached_source = cancelled();
    let unpublished = resources.declarations.is_empty();
    let reads_before_retry = resources.declaration_reads;
    let first = resources.declaration(&catalog, name, None)?;
    let read_again = resources.declaration_reads == reads_before_retry + 1;
    let second = resources.declaration(&catalog, name, None)?;
    let reused = Arc::ptr_eq(&first, &second);
    let stages = first.stages.len();
    let observed = Arc::downgrade(&first);
    drop((first, second, resources));
    catalog.release_level_resources();
    let retired = observed.upgrade().is_none() && !cancelled();
    eprintln!("PARTICLE_CANCELLED_DECLARATION name={name} stages={stages} stopped={stopped} reached_source={reached_source} unpublished={unpublished} read_again={read_again} reused={reused} retired={retired}");
    Ok(())
}

#[derive(Clone)]
pub struct ParticleDefinition {
    pub owner: Arc<particle_system::ParticleSystemAsset>,
    /// The immutable authored block is shared; mutable per-instance values
    /// remain with the runtime FX owner (140227cd0, 140228110).
    pub(crate) parameter_block: Option<Arc<crate::assets::parm_block::ParmBlock>>,
    pub declarations: Vec<Option<Arc<particle_declaration::ParticleDeclaration>>>,
    pub materials: HashMap<String, Arc<ParticleMaterial>>,
    /// Mesh materials whose MAIN program is a world program. 1401fbad0 makes
    /// every renderer an ordinary model surface (material = desc+0x278), so
    /// these draw through the world material's own passes, not the FX pass.
    pub world_mesh_materials: HashSet<String>,
    /// Materials drawn as trail strips, whose strip pipelines are prepared
    /// with the level's particle materials.
    pub strip_materials: HashSet<String>,
    /// The catalog's beam noise table, held while a beam with noise exists.
    pub beam_noise: Option<Arc<crate::gameplay::particles::beam_noise::SimplexTable>>,
}
impl ParticleDefinition {
    pub fn load(
        fields: &[(String, Value)],
        catalog: &Catalog,
        library: &mut ProgramLibrary,
        resources: &mut ParticleResources,
    ) -> Result<Self, String> {
        Self::load_cancellable(fields, catalog, library, resources, None)
    }

    pub(super) fn load_cancellable(
        fields: &[(String, Value)],
        catalog: &Catalog,
        library: &mut ProgramLibrary,
        resources: &mut ParticleResources,
        cancelled: Option<&dyn Fn() -> bool>,
    ) -> Result<Self, String> {
        check_active(cancelled)?;
        Self::from_asset_cancellable(
            Arc::new(particle_system::particle_system(fields)?),
            catalog,
            library,
            resources,
            cancelled,
        )
    }

    pub(crate) fn from_asset_cancellable(
        owner: Arc<particle_system::ParticleSystemAsset>,
        catalog: &Catalog,
        library: &mut ProgramLibrary,
        resources: &mut ParticleResources,
        cancelled: Option<&dyn Fn() -> bool>,
    ) -> Result<Self, String> {
        check_active(cancelled)?;
        let parameter_block = owner
            .parameter_block
            .as_deref()
            .map(|name| {
                resources
                    .parameter_blocks
                    .get_or_insert_with(|| {
                        Box::new(crate::assets::parm_block::ParmBlockSources::new(catalog))
                    })
                    .acquire(catalog, name, |parameter| {
                        library.parameter_value_metadata(catalog, parameter)
                    })
            })
            .transpose()?;
        if !resources.shared || catalog.has_overlays() {
            // Existing emitters retain their Arc generation. Mutable source
            // requests must not reuse an earlier decoded payload or failure.
            resources.declarations.clear();
            resources.models.clear();
            resources.field_images.clear();
            resources.materials.clear();
            resources.world_materials.clear();
        }
        let declarations = owner
            .declarations
            .iter()
            .map(|path| {
                path.as_deref()
                    .map(|path| resources.declaration(catalog, path, cancelled))
                    .transpose()
            })
            .collect::<Result<Vec<_>, String>>()?;
        let mut materials = HashMap::new();
        let mut world_mesh_materials = HashSet::new();
        for declaration in declarations.iter().flatten() {
            let havok_stages = declaration.havok_stages.iter().map(|stage| &stage.stage);
            for stage in declaration
                .stages
                .iter()
                .chain(havok_stages)
                .filter(|stage| stage.enabled)
            {
                let world_candidates = stage
                    .meshes
                    .iter()
                    .filter(|mesh| mesh.enabled)
                    .map(|mesh| &mesh.material)
                    .chain(
                        stage
                            .sprites
                            .iter()
                            .filter(|sprite| sprite.enabled)
                            .map(|sprite| &sprite.material),
                    );
                for material in world_candidates {
                    check_active(cancelled)?;
                    if let Some(name) = material {
                        let key = name.replace('\\', "/").to_ascii_lowercase();
                        if *resources
                            .world_materials
                            .entry(key)
                            .or_insert_with(|| super::material::world_program(catalog, name))
                            .as_ref()
                            .map_err(Clone::clone)?
                        {
                            world_mesh_materials.insert(name.clone());
                        }
                    }
                }
                let names = stage
                    .sprites
                    .iter()
                    .filter(|sprite| sprite.enabled)
                    .map(|sprite| &sprite.material)
                    .chain(
                        stage
                            .meshes
                            .iter()
                            .filter(|mesh| mesh.enabled)
                            .map(|mesh| &mesh.material),
                    )
                    .chain(
                        stage
                            .trails
                            .iter()
                            .filter(|trail| trail.enabled)
                            .map(|trail| &trail.material),
                    );
                for material in names {
                    check_active(cancelled)?;
                    let Some(name) = material else {
                        continue;
                    };
                    if world_mesh_materials.contains(name) {
                        continue;
                    }
                    let key = name.replace('\\', "/").to_ascii_lowercase();
                    let cached = resources.materials.get(&key).and_then(Weak::upgrade);
                    let material = if let Some(material) = cached {
                        material
                    } else {
                        resources.material_reads += 1;
                        let material = Arc::new(
                            ParticleMaterial::load_shared(
                                catalog,
                                library,
                                name,
                                &mut resources.images,
                            )
                            .map_err(|error| format!("material {name}: {error}"))?,
                        );
                        resources.materials.insert(key, Arc::downgrade(&material));
                        material
                    };
                    materials.insert(name.clone(), material);
                }
            }
            // Declaration trails (arkTrailDesc +0x2b0) load like the rest.
            for trail in declaration.trails.iter().filter(|trail| trail.enabled) {
                let Some(name) = &trail.trail.material else {
                    continue;
                };
                let key = name.replace('\\', "/").to_ascii_lowercase();
                let cached = resources.materials.get(&key).and_then(Weak::upgrade);
                let material = if let Some(material) = cached {
                    material
                } else {
                    resources.material_reads += 1;
                    let material = Arc::new(
                        ParticleMaterial::load_shared(
                            catalog,
                            library,
                            name,
                            &mut resources.images,
                        )
                        .map_err(|error| format!("material {name}: {error}"))?,
                    );
                    resources.materials.insert(key, Arc::downgrade(&material));
                    material
                };
                materials.insert(name.clone(), material);
            }
        }
        // 140201760 creates an arkBeam for each enabled beam with a material
        // (1401d0ff0); its material loads like the rest.
        let beams: Vec<&crate::assets::fx::particle_beam::ParticleBeamAsset> = declarations
            .iter()
            .flatten()
            .flat_map(|declaration| declaration.beams.iter())
            .filter(|beam| beam.enabled && beam.material.is_some())
            .collect();
        for beam in &beams {
            // No installed beam position names a spawn mesh (1401d0d60).
            if beam.start.spawn_mesh.source.is_some() || beam.end.spawn_mesh.source.is_some() {
                return Err("particle beam spawn meshes are not loaded".into());
            }
            let Some(name) = beam.material.as_ref() else {
                continue;
            };
            let key = name.replace('\\', "/").to_ascii_lowercase();
            let cached = resources.materials.get(&key).and_then(Weak::upgrade);
            let material = if let Some(material) = cached {
                material
            } else {
                resources.material_reads += 1;
                let material = Arc::new(
                    ParticleMaterial::load_shared(catalog, library, name, &mut resources.images)
                        .map_err(|error| format!("material {name}: {error}"))?,
                );
                resources.materials.insert(key, Arc::downgrade(&material));
                material
            };
            materials.insert(name.clone(), material);
        }
        // 140201760 creates an arkHavokParticleStage (simulator 1401dfc20) for
        // each enabled Havok stage; its Havok FX pipeline is not ported yet.
        for declaration in declarations.iter().flatten() {
            for stage in declaration
                .havok_stages
                .iter()
                .filter(|stage| stage.stage.enabled)
            {
                havok_stage_admission(declaration, stage)?;
            }
        }
        // 140201760 creates an arkRibbon for each enabled ribbon with a
        // material (1402042b0).
        let ribbons: Vec<&crate::assets::fx::particle_ribbon::ParticleRibbonAsset> = declarations
            .iter()
            .flatten()
            .flat_map(|declaration| declaration.ribbons.iter())
            .filter(|ribbon| ribbon.enabled && ribbon.material.is_some())
            .collect();
        for ribbon in &ribbons {
            // No installed ribbon spawns from a mesh (140204080).
            if ribbon.spawn.spawn_mesh.source.is_some()
                || ribbon.spawn.velocity_mesh.source.is_some()
            {
                return Err("particle ribbon spawn meshes are not loaded".into());
            }
            let Some(name) = ribbon.material.as_ref() else {
                continue;
            };
            let key = name.replace('\\', "/").to_ascii_lowercase();
            let cached = resources.materials.get(&key).and_then(Weak::upgrade);
            let material = if let Some(material) = cached {
                material
            } else {
                resources.material_reads += 1;
                let material = Arc::new(
                    ParticleMaterial::load_shared(catalog, library, name, &mut resources.images)
                        .map_err(|error| format!("material {name}: {error}"))?,
                );
                resources.materials.insert(key, Arc::downgrade(&material));
                material
            };
            materials.insert(name.clone(), material);
        }
        let noisy = beams
            .iter()
            .any(|beam| f32::from_bits(0x3400_0000) < beam.noise.scale)
            || ribbons
                .iter()
                .any(|ribbon| f32::from_bits(0x3400_0000) < ribbon.noise.scale);
        let beam_noise = noisy
            .then(|| {
                catalog
                    .beam_noise
                    .get_or_init(|| {
                        crate::gameplay::particles::beam_noise::SimplexTable::load(catalog.base())
                            .map(Arc::new)
                    })
                    .clone()
            })
            .transpose()?;
        let beam_materials: Vec<String> = beams
            .iter()
            .filter_map(|beam| beam.material.clone())
            .chain(ribbons.iter().filter_map(|ribbon| ribbon.material.clone()))
            .collect();
        let strip_materials = declarations
            .iter()
            .flatten()
            .flat_map(|declaration| {
                declaration
                    .stages
                    .iter()
                    .chain(declaration.havok_stages.iter().map(|stage| &stage.stage))
                    .filter(|stage| stage.enabled)
            })
            .flat_map(|stage| stage.trails.iter().filter(|trail| trail.enabled))
            .filter_map(|trail| trail.material.clone())
            .chain(
                declarations
                    .iter()
                    .flatten()
                    .flat_map(|declaration| declaration.trails.iter())
                    .filter(|trail| trail.enabled)
                    .filter_map(|trail| trail.trail.material.clone()),
            )
            .chain(beam_materials)
            .collect();
        check_active(cancelled)?;
        Ok(Self {
            strip_materials,
            owner,
            parameter_block,
            declarations,
            materials,
            world_mesh_materials,
            beam_noise,
        })
    }
}

/// The parts of an arkHavokParticleStageSimulator (1401dfc20) this port runs
/// so far: emission, Integrate and the sprite/mesh renderers. The effects and
/// producers below are refused until ported.
fn havok_stage_admission(
    declaration: &particle_declaration::ParticleDeclaration,
    stage: &crate::assets::fx::particle_havok_stage::ParticleHavokStageAsset,
) -> Result<(), String> {
    let asset = &stage.stage;
    if stage.enable_collisions {
        if stage.collisions.mesh.is_some() {
            if stage.collisions.hull.is_none() {
                return Err("Havok particle collision hull was not built".into());
            }
        }
        // m_selfCollisions adds SolveSelfContacts (140fd2620), whose
        // constraints come only from the SpatialPartition's new pairs. The
        // simulator's partition keeps computeNewPairs off (140fd6a00, never
        // changed by 1401dfc20), so no constraint is ever created; without
        // contacts its sleep flags never reach 6 and ProcessDeactivation
        // changes nothing. The stage therefore moves as without it.
    }
    if asset
        .spawn_fields
        .iter()
        .chain(&asset.vector_fields)
        .chain(&asset.acceleration_fields)
        .any(|field| field.target_position || field.cycle_reset)
    {
        return Err("Havok particle vector fields at the system target or with cycle resets are not connected".into());
    }
    if asset.enable_wind && declaration.wind.enabled {
        return Err("Havok particle wind (arkWindHavokEffect) is not ported".into());
    }
    // 1401e6420 subscribes a Havok stage to events naming its burst event;
    // its event-driven emission is not ported.
    if asset.burst && !asset.burst_event.is_empty() {
        return Err("Havok particle event bursts are not connected".into());
    }
    Ok(())
}
