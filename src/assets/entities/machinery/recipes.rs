//! Archive-backed physical recipes for constrained ambient assemblies.
use hashbrown::{HashMap, HashSet};

use super::{constraints, ConstraintSettings};
use crate::{
    archive::Catalog,
    entities::{self, Document, PlacedModel},
    physworld::{self, mass::PrincipalMassProperties},
};
pub struct BodyRecipe {
    pub entity_id: String,
    pub placement: usize,
    pub position: [f32; 3],
    pub orientation: [f32; 4],
    pub mass: Option<PrincipalMassProperties>,
    pub angular_damping: f32,
    pub wind: Option<BodyWind>,
    /// `m_startAsleep` (default true): 809d80 adds the body deactivated.
    pub start_asleep: bool,
    /// Bound to this assembly body (`bindInfo`): shares its motion.
    pub attached_to: Option<usize>,
    /// A dynamic body's collision, for the Havok particles' moving-body
    /// collisions.
    pub collision: Option<std::sync::Arc<BodyCollision>>,
}

/// An hknp body's collision as PhysicsCollide queries it: the cooked
/// shape's query geometry, the body material (+0x6a) and filter (+0x6c).
pub struct BodyCollision {
    pub shapes: std::sync::Arc<physworld::query_geometry::QueryShapes>,
    pub material: Option<crate::assets::entities::physics_material::PhysicsMaterial>,
    pub filter: u32,
}

/// A body registered with the wind manager (positive `m_windSpeedFactor`):
/// its factor and its shape's aero faces (14008be50 -> 14008b830).
pub struct BodyWind {
    pub speed_factor: f32,
    pub faces: Vec<crate::gameplay::aerodynamics::AeroFace>,
    /// Body-space convex hulls, for trigger-wind distance.
    pub hulls: Vec<BodyHull>,
    /// The cooked shape convex radius (the shape key radius, 0.01).
    pub convex_radius: f32,
}

/// Body-space hull vertices of the cooked shape (convex radius in the key).
#[derive(Clone)]
pub struct BodyHull {
    pub vertices: Vec<[f32; 3]>,
}
pub struct AssemblyRecipe {
    pub bodies: Vec<BodyRecipe>,
    pub joints: Vec<ConstraintSettings>,
}

/// A dynamic arkCpntPhysicsSystem: the MD6's init `ragdoll` physics system,
/// its skeleton and the arkRagdollResource body-to-joint map (14076abc0).
pub struct SystemRecipe {
    pub entity_id: String,
    pub placement: usize,
    /// Entity spawn transform; 14008e560 places each body cinfo pose by it.
    pub position: [f32; 3],
    pub orientation: [f32; 4],
    pub system: std::sync::Arc<physworld::physics_system::PhysicsSystem>,
    pub skeleton: String,
    pub ragdoll: std::sync::Arc<[physworld::physics_system::RagdollEntry]>,
    pub collision_layer: Option<String>,
}

pub struct MachineryRecipes {
    pub windmills: Vec<super::WindmillSettings>,
    pub assemblies: Vec<AssemblyRecipe>,
    pub systems: Vec<SystemRecipe>,
    pub unsupported: Vec<String>,
}

/// Dynamic physics systems of render-placed MD6 entities.
fn physics_systems(
    catalog: &Catalog,
    document: &Document,
    placements: &[PlacedModel],
    unsupported: &mut Vec<String>,
) -> Vec<SystemRecipe> {
    let edit =
        |declaration: &str, key: &str| {
            document
                .definitions
                .iter()
                .find(|d| d.kind == "component" && d.id == declaration)
                .and_then(|d| d.fields.iter().find(|(k, _)| k == "edit"))
                .and_then(|(_, v)| match v {
                    entities::Value::Scope(fields) => fields
                        .iter()
                        .find(|(k, _)| k == key)
                        .and_then(|(_, v)| match v {
                            entities::Value::Atom(a) => Some(a.trim_matches('"').to_owned()),
                            _ => None,
                        }),
                    _ => None,
                })
        };
    let read = |path: &str| {
        catalog
            .read(path)
            .ok()
            .flatten()
            .map(entities::owned_declaration_text)
    };
    let mut systems = Vec::new();
    for binding in entities::component_bindings(document) {
        if binding.class != "cpntPhysicsSystem" {
            continue;
        }
        if edit(&binding.declaration_id, "m_PhysicsBehavior").as_deref() != Some("BEHAVIOR_DYNAMIC")
        {
            continue;
        }
        let layer = edit(&binding.declaration_id, "m_layer");
        let id = binding.entity_id.as_str();
        // 14076abc0 gives every system body the component layer's filter
        // info (14081a5d0); machinery bodies have no contacts, so only a
        // layer that collides with nothing (HIDDEN) is simulated faithfully.
        let index = layer
            .as_deref()
            .and_then(crate::gameplay::collision_filter::layer_index);
        if index.is_none_or(crate::gameplay::collision_filter::layer_collides) {
            unsupported.push(format!(
                "{id}: physics system on layer {layer:?} needs contacts"
            ));
            continue;
        }
        let load = || -> Result<Option<SystemRecipe>, String> {
            let Some((index, p)) = placements
                .iter()
                .enumerate()
                .find(|(_, p)| p.id == id && p.resource_path.ends_with(".bmd6model"))
            else {
                return Ok(None);
            };
            let Some(binding) = crate::bmd6::resolve_skeleton_binding(&p.resource_path, read)?
            else {
                return Err(format!("{id}: MD6 has no skeleton"));
            };
            let skeleton = binding
                .name
                .ok_or_else(|| format!("{id}: MD6 has no skeleton"))?;
            let ragdoll = binding
                .ragdoll
                .ok_or_else(|| format!("{id}: MD6 init has no ragdoll"))?;
            let stem = ragdoll
                .strip_suffix(".hkt")
                .ok_or_else(|| format!("{id}: unsupported ragdoll {ragdoll}"))?;
            let path = format!("generated/physsystem/{stem}.hkx");
            use physworld::physics_system::{acquire_ragdoll, acquire_system, AcquireError};
            let system = acquire_system(catalog, &path).map_err(|error| match error {
                AcquireError::Missing => format!("{id}: missing {path}"),
                AcquireError::Read(error) => error,
                AcquireError::Parse(error) => format!("{id}: {error}"),
            })?;
            let map = physworld::physics_system::ragdoll_path(&skeleton, &ragdoll);
            let ragdoll = acquire_ragdoll(catalog, &map).map_err(|error| match error {
                AcquireError::Missing => format!("{id}: missing {map}"),
                AcquireError::Read(error) | AcquireError::Parse(error) => error,
            })?;
            if ragdoll.len() != system.bodies.len() {
                return Err(format!("{id}: ragdoll map does not cover every body"));
            }
            let basis = physworld::rigid_body_basis(p.rotation.map(|v| [v[0], v[1], v[2], 0.]));
            Ok(Some(SystemRecipe {
                entity_id: id.to_owned(),
                placement: index,
                position: p.position,
                orientation: physworld::rotation_quaternion(basis),
                system,
                skeleton,
                ragdoll,
                collision_layer: layer.clone(),
            }))
        };
        match load() {
            Ok(Some(system)) => systems.push(system),
            Ok(None) => {}
            Err(error) => unsupported.push(error),
        }
    }
    systems
}

pub fn load(
    catalog: &Catalog,
    document: &Document,
    placements: &[PlacedModel],
) -> Result<MachineryRecipes, String> {
    let mut sources = physworld::source::ShapeSources::new(catalog);
    load_with_sources(
        catalog,
        document,
        placements,
        &mut Default::default(),
        &mut sources,
    )
}

pub(crate) fn load_with_sources(
    catalog: &Catalog,
    document: &Document,
    placements: &[PlacedModel],
    texts: &mut crate::assets::declaration_texts::PhysicsSeed,
    shape_sources: &mut physworld::source::ShapeSources,
) -> Result<MachineryRecipes, String> {
    let read = |path: &str| {
        catalog
            .read(path)
            .map(|b| b.map(|b| entities::declaration_text(&b).into_owned()))
            .map_err(|e| e.to_string())
    };
    let mut constraints = constraints(document, read)?;
    let binds = entities::resolved_entity_binds(document);
    let entity_ids: HashSet<_> = document
        .definitions
        .iter()
        .filter(|d| d.kind == "entity")
        .map(|d| d.id.as_str())
        .collect();
    // 140712da0 initializes each body ID to world(0); an unresolved entity
    // reference leaves it there. Installed vista rotors retain deleted tops.
    for joint in &mut constraints {
        for endpoint in [&mut joint.entity_a, &mut joint.entity_b] {
            if endpoint
                .as_ref()
                .is_some_and(|id| !entity_ids.contains(id.as_str()))
            {
                *endpoint = None;
            }
        }
    }
    let settings = entities::rigid_body_settings(document);
    let bodies: HashMap<_, _> = settings.iter().map(|b| (b.entity_id.as_str(), b)).collect();
    let models: HashMap<_, _> = placements
        .iter()
        .enumerate()
        .map(|(i, p)| (p.id.as_str(), (i, p)))
        .collect();
    let dynamic = |id: &str| {
        bodies
            .get(id)
            .is_some_and(|b| b.physics_behavior.as_deref() == Some("BEHAVIOR_DYNAMIC"))
    };
    let mut visited = HashSet::new();
    let mut unsupported = Vec::new();
    let systems = physics_systems(catalog, document, placements, &mut unsupported);
    let system_ids: HashSet<String> = systems.iter().map(|s| s.entity_id.clone()).collect();
    let is_system = |id: &str| system_ids.contains(id);
    let dynamic = |id: &str| dynamic(id) || is_system(id);
    let mut result = MachineryRecipes {
        windmills: super::windmills(document, read)?,
        assemblies: Vec::new(),
        systems: Vec::new(),
        unsupported,
    };
    // 14008be50 attaches the aerodynamic property to the shared shape.
    // Keep this cache within preparation; mutable overlays retain the old reads.
    let share_shapes = !catalog.has_overlays();
    let mut mass_sources = physworld::mass::MassSources::new(catalog);
    let mut wind_cache =
        HashMap::<String, (Vec<crate::gameplay::aerodynamics::AeroFace>, Vec<BodyHull>)>::new();
    // Assemblies a force drives: motors, or a dynamic body that the wind
    // manager pushes (809d80 registers positive m_windSpeedFactor).
    let windy = |id: &str| {
        dynamic(id)
            && bodies
                .get(id)
                .is_some_and(|b| b.wind_speed_factor.unwrap_or(0.) > 0.)
    };
    // Physics systems simulate from spawn (live Dust cables settle under
    // gravity before their LOD freezes them), so their joints seed too.
    for (seed, joint) in constraints.iter().enumerate().filter(|(_, j)| {
        j.started
            && (j.motor.is_some()
                || [j.entity_a.as_deref(), j.entity_b.as_deref()]
                    .into_iter()
                    .flatten()
                    .any(|id| windy(id) || is_system(id)))
    }) {
        if visited.contains(&seed) {
            continue;
        }
        let mut selected: HashSet<_> = [seed].into_iter().collect();
        let mut ids: HashSet<&str> = [joint.entity_a.as_deref(), joint.entity_b.as_deref()]
            .into_iter()
            .flatten()
            .collect();
        loop {
            let previous = selected.len();
            for (index, j) in constraints.iter().enumerate() {
                if [j.entity_a.as_deref(), j.entity_b.as_deref()]
                    .into_iter()
                    .flatten()
                    .any(|id| ids.contains(id) && dynamic(id))
                {
                    selected.insert(index);
                    ids.extend(
                        [j.entity_a.as_deref(), j.entity_b.as_deref()]
                            .into_iter()
                            .flatten(),
                    );
                }
            }
            if previous == selected.len() {
                break;
            }
        }
        visited.extend(selected.iter().copied());
        let mut selected: Vec<_> = selected.into_iter().collect();
        selected.sort_unstable();
        let mut assemble = || -> Result<AssemblyRecipe, String> {
            let mut joints = Vec::new();
            for index in &selected {
                let j = &constraints[*index];
                for (entity, joint) in [(&j.entity_a, &j.joint_a), (&j.entity_b, &j.joint_b)] {
                    if joint.is_some() && !entity.as_deref().is_some_and(is_system) {
                        return Err(format!(
                            "{}: articulated joint endpoints are not supported",
                            j.constraint_id
                        ));
                    }
                }
                if j.linear_constraint != "LINEAR_CONSTRAINT_FIXED"
                    || !matches!(
                        j.angular_constraint.as_str(),
                        "ANGULAR_CONSTRAINT_HINGE"
                            | "ANGULAR_CONSTRAINT_LIMITED_HINGE"
                            | "ANGULAR_CONSTRAINT_CONE"
                    )
                {
                    return Err(format!(
                        "{}: unsupported constraint {}/{}",
                        j.constraint_id, j.linear_constraint, j.angular_constraint
                    ));
                }
                joints.push(j.clone());
            }
            let mut ids: Vec<_> = ids.iter().copied().collect();
            ids.sort_unstable();
            let mut recipes = Vec::new();
            let mut make = |id: &str| -> Result<BodyRecipe, String> {
                let body = bodies
                    .get(id)
                    .ok_or_else(|| format!("{id}: missing body declaration"))?;
                let &(index, p) = models
                    .get(id)
                    .ok_or_else(|| format!("{id}: missing render placement"))?;
                let basis = physworld::rigid_body_basis(p.rotation.map(|v| [v[0], v[1], v[2], 0.]));
                let orientation = physworld::rotation_quaternion(basis);
                let mut wind = None;
                let mut collision = None;
                let mass = match body.physics_behavior.as_deref() {
                    Some("BEHAVIOR_STATIC") => None,
                    Some("BEHAVIOR_DYNAMIC") => {
                        let source = p
                            .resource_path
                            .strip_prefix("generated/model/")
                            .and_then(|s| s.strip_suffix(".bmodel"))
                            .ok_or_else(|| {
                                format!("{id}: unsupported model {}", p.resource_path)
                            })?;
                        let source = physworld::replace_shape_extension(source, "lwo");
                        let kind = body
                            .shape_type
                            .as_deref()
                            .and_then(entities::rigid_body_shape_kind)
                            .ok_or_else(|| format!("{id}: unknown shape"))?;
                        let key = physworld::physics_shape_key(
                            &source,
                            physworld::physics_shape_kind(
                                ["hkt", "cvx", "msh", "box", "cvd"][kind as usize],
                            ),
                            p.scale,
                            0.01,
                            false,
                        )
                        .ok_or_else(|| format!("{id}: invalid shape scale"))?;
                        let path = format!("generated/{key}.massProps");
                        let mut mass =
                            mass_sources
                                .acquire(catalog, path)
                                .map_err(|error| match error {
                                    physworld::mass::MassSourceError::Missing(path) => {
                                        format!("{id}: missing {path}")
                                    }
                                    physworld::mass::MassSourceError::Failed(error) => error,
                                })?;
                        let target =
                            if let Some(m) = body.descriptor_mass_override {
                                m
                            } else {
                                let name = body.material.as_deref().ok_or_else(|| {
                                    format!("{id}: unresolved model physics material")
                                })?;
                                mass.volume
                                    * entities::physics_material::resources::acquire_with(
                                        catalog,
                                        name,
                                        |path| {
                                            texts.read(catalog, path,
                                    crate::assets::declaration_texts::PhysicsUse::Machinery)
                                        },
                                    )?
                                    .positive_density()?
                            };
                        mass.set_mass(target);
                        // The cooked shape the hknp body is created with.
                        let mut path = physworld::physics_shape_asset_path(&key);
                        let mut factor = 1.;
                        if let Ok(Some(bytes)) = catalog.read(&path) {
                            if let Some((target, scale)) = physworld::standalone_hkx_alias(&bytes) {
                                (path, factor) = (target, scale);
                            }
                        }
                        let shapes = shape_sources
                            .acquire(catalog, &path, physworld::source::ShapeUse::Machinery)
                            .map_err(|error| error.message())
                            .and_then(|source| source.ok_or_else(|| format!("missing {path}")))
                            .and_then(|source| source.physics.query_shapes(&source.bytes, 1))
                            .map(|shapes| {
                                if factor == 1. {
                                    shapes
                                } else {
                                    shapes.scaled(factor)
                                }
                            })
                            .map_err(|error| format!("{path}: {error}"));
                        let material = body.material.as_deref().map(|name| {
                            entities::physics_material::physics_material(name, |path| {
                                texts.read(
                                    catalog,
                                    path,
                                    crate::assets::declaration_texts::PhysicsUse::Machinery,
                                )
                            })
                        });
                        match (shapes, material.transpose(), body.collision_filter()) {
                            (Ok(shapes), Ok(material), Some(filter)) => {
                                collision = Some(std::sync::Arc::new(BodyCollision {
                                    shapes: std::sync::Arc::new(shapes),
                                    material,
                                    filter,
                                }));
                            }
                            (Err(error), ..) | (_, Err(error), _) => {
                                eprintln!("{id}: no particle collision: {error}")
                            }
                            (.., None) => {
                                eprintln!("{id}: no particle collision: unknown collision filter")
                            }
                        }
                        // 140808ea0: a locked axis (decl +0xc4 bits 3..5)
                        // replaces the major-axis space with identity and
                        // zeroes that inertia lane; set-zero reciprocals then
                        // give it no inverse inertia.
                        if body.lock_rotation.into_iter().any(|v| v) {
                            mass.orientation = [0., 0., 0., 1.];
                            for (axis, locked) in body.lock_rotation.into_iter().enumerate() {
                                if locked {
                                    mass.inertia[axis] = 0.;
                                }
                            }
                        }
                        if let Some(speed_factor) =
                            body.wind_speed_factor.filter(|factor| *factor > 0.)
                        {
                            let path = physworld::physics_shape_asset_path(&key);
                            let cached = share_shapes
                                .then(|| wind_cache.get(&path).cloned())
                                .flatten();
                            let (faces, hulls) = if let Some(cached) = cached {
                                cached
                            } else {
                                let geometry = shape_sources
                                    .geometry(
                                        catalog,
                                        &path,
                                        physworld::source::ShapeUse::Machinery,
                                    )?
                                    .ok_or_else(|| format!("{id}: missing {path}"))?;
                                if !geometry.unknown_shapes.is_empty()
                                    || !geometry.compressed_decode_failures.is_empty()
                                {
                                    return Err(format!(
                                        "{id}: unsupported wind shape geometry {:?}",
                                        geometry.unknown_shapes
                                    ));
                                }
                                let faces = crate::gameplay::aerodynamics::aero_faces(
                                    geometry.triangles.iter().map(|t| t.vertices),
                                );
                                let hulls: Vec<BodyHull> = geometry
                                    .convex
                                    .iter()
                                    .map(|hull| BodyHull {
                                        vertices: hull.vertices.clone(),
                                    })
                                    .collect();
                                if share_shapes {
                                    wind_cache.insert(path, (faces.clone(), hulls.clone()));
                                }
                                (faces, hulls)
                            };
                            wind = Some(BodyWind {
                                speed_factor,
                                faces,
                                hulls,
                                convex_radius: 0.01,
                            });
                        }
                        Some(mass)
                    }
                    other => return Err(format!("{id}: unsupported behavior {other:?}")),
                };
                Ok(BodyRecipe {
                    entity_id: id.to_owned(),
                    placement: index,
                    position: p.position,
                    orientation,
                    mass,
                    angular_damping: body
                        .angular_damping
                        .ok_or_else(|| format!("{id}: invalid angular damping"))?,
                    wind,
                    start_asleep: body
                        .start_asleep
                        .ok_or_else(|| format!("{id}: invalid m_startAsleep"))?,
                    attached_to: None,
                    collision,
                })
            };
            for id in ids.into_iter().filter(|id| !is_system(id)) {
                recipes.push(make(id)?);
            }
            // 14080af20 -> 140c8fc00: a dynamic rigid body bound to an assembly
            // body joins that body's motion (attachBodies), so its mass hangs
            // on the parent; children of attached bodies attach transitively.
            let mut pending: Vec<usize> = (0..recipes.len()).collect();
            while let Some(parent) = pending.pop() {
                let parent_id = recipes[parent].entity_id.clone();
                for bind in binds.iter().filter(|b| b.parent == parent_id) {
                    let child = bind.entity_id.as_str();
                    let dynamic = bodies
                        .get(child)
                        .is_some_and(|b| b.physics_behavior.as_deref() == Some("BEHAVIOR_DYNAMIC"));
                    if !dynamic || is_system(child) || recipes.iter().any(|r| r.entity_id == child)
                    {
                        continue;
                    }
                    let mut recipe = make(child)?;
                    recipe.attached_to = Some(parent);
                    recipes.push(recipe);
                    pending.push(recipes.len() - 1);
                }
            }
            Ok(AssemblyRecipe {
                bodies: recipes,
                joints,
            })
        };
        match assemble() {
            Ok(assembly) => result.assemblies.push(assembly),
            Err(error) => result.unsupported.push(error),
        }
    }
    result.systems = systems;
    Ok(result)
}
