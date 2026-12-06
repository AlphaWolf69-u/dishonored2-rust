//! Animator-driven arkCpntPhysicsSystem bodies (14076abc0 and 14076a180).
use super::{level_bodies::PhysicsWorldComponent, *};
use crate::{
    assets::{
        entities::{
            components::{entry_fields, scheduling},
            scene_motion::atom,
        },
        physworld::physics_system::{acquire_ragdoll, acquire_system, ragdoll_path, AcquireError},
    },
    gameplay::{
        collision_filter,
        reference_frame::{compose, quaternion_basis, ReferenceFrame},
    },
};

impl PhysicsScene {
    pub(super) fn prepare_animated_collision(
        &mut self,
        catalog: &archive::Catalog,
        document: &entities::Document,
        models: &[entities::PlacedModel],
        texts: &mut crate::assets::declaration_texts::PhysicsSeed,
        live: &crate::gameplay::entity_lifetime::LiveEntities,
        registry: &mut ComponentRegistry,
    ) -> Result<(), String> {
        let declarations = document
            .definitions
            .iter()
            .filter(|entry| entry.kind == "component")
            .map(|entry| (entry.id.as_str(), entry))
            .collect::<HashMap<_, _>>();
        let mut definitions = HashMap::new();
        let mut bindings = HashMap::new();
        let models = models
            .iter()
            .enumerate()
            .filter(|(_, model)| model.resource_path.ends_with(".bmd6model"))
            .map(|(placement, model)| (model.id.as_str(), (placement, model)))
            .collect::<HashMap<_, _>>();
        let mut read = |path: &str| {
            catalog
                .read(path)
                .map(|data| data.map(entities::owned_declaration_text))
                .map_err(|error| error.to_string())
        };
        for entity in document
            .definitions
            .iter()
            .filter(|entry| entry.kind == "entity")
        {
            let Some(&(placement, model)) = models.get(entity.id.as_str()) else {
                continue;
            };
            let Some(&index) = live
                .find(&entity.id)
                .and_then(|id| self.entity_registry.shared_indices.get(&id))
            else {
                continue;
            };
            let Some(entries) = entities::scope(entities::field(&entity.fields, "edit"))
                .and_then(|edit| entities::scope(entities::field(edit, "m_componentDecls")))
            else {
                continue;
            };
            for (_, value) in entries
                .iter()
                .filter(|(key, _)| key.starts_with("item_add["))
            {
                let Some(entry) = entities::scope(Some(value)) else {
                    continue;
                };
                let Some(fields) = entry_fields(
                    entry,
                    "cpntphysicssystem",
                    &declarations,
                    &mut definitions,
                    &mut read,
                )?
                else {
                    continue;
                };
                // 768ec0 sets declaration+69 = keyframed. 76b6c0 applies
                // that behavior to the system even when its Cinfo is dynamic.
                if !matches!(
                    atom(&fields, "m_PhysicsBehavior"),
                    None | Some("BEHAVIOR_KEYFRAMED")
                ) {
                    continue;
                }
                let binding = match bindings.entry(model.resource_path.as_str()) {
                    hashbrown::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                    hashbrown::hash_map::Entry::Vacant(entry) => entry.insert(
                        crate::bmd6::resolve_skeleton_binding(&model.resource_path, |path| {
                            read(path).ok().flatten()
                        })?,
                    ),
                };
                let Some((skeleton, ragdoll)) = binding
                    .as_ref()
                    .filter(|binding| !binding.has_joint_info)
                    .and_then(|binding| binding.name.as_deref().zip(binding.ragdoll.as_deref()))
                else {
                    continue;
                };
                let Some(stem) = ragdoll.strip_suffix(".hkt") else {
                    continue;
                };
                let path = format!("generated/physsystem/{stem}.hkx");
                let system = match acquire_system(catalog, &path) {
                    Ok(system) => system,
                    Err(AcquireError::Missing | AcquireError::Parse(_)) => continue,
                    Err(AcquireError::Read(error)) => return Err(error),
                };
                let Some(source) = system
                    .collision_source()
                    .filter(|_| system.constraints.is_empty())
                else {
                    continue;
                };
                let mapping = match acquire_ragdoll(catalog, &ragdoll_path(skeleton, ragdoll)) {
                    Ok(mapping) => mapping,
                    Err(AcquireError::Missing | AcquireError::Parse(_)) => continue,
                    Err(AcquireError::Read(error)) => return Err(error),
                };
                let mut creation = source.physics.body_infos(&source.bytes)?;
                if creation.is_empty() || creation.len() != mapping.len() {
                    continue;
                }
                if creation.len() > 1
                    && (creation.len() > 32
                        || crate::physworld::physics_system::self_collision_rows(&source.bytes)
                            .is_none())
                {
                    continue;
                }
                let layer = atom(&fields, "m_layer")
                    .map(|layer| {
                        collision_filter::layer_index(layer)
                            .ok_or_else(|| format!("invalid PhysicsSystem layer {layer}"))
                    })
                    .transpose()?
                    .unwrap_or(collision_filter::layer::NPC_BODY_ANIMATED);
                let material = if let Some(material) = atom(&fields, "m_material") {
                    let mut world = self
                        .physics_queries
                        .world
                        .write()
                        .map_err(|_| "animated physics owner poisoned")?;
                    let owner = &mut world.storage.materials;
                    let handle = owner.declaration_with_texts(catalog, material, texts)?;
                    owner.resolve(handle, |_, _, _, _| {
                        unreachable!("materials are admitted before scene publication")
                    })?
                } else {
                    0
                };
                let frame = self.entity_registry.entities[index].frame.pose;
                for body in &mut creation {
                    let pose = compose(
                        frame,
                        ReferenceFrame {
                            position: body.position[..3].try_into().unwrap(),
                            basis: quaternion_basis(body.orientation),
                        },
                    );
                    body.position = [pose.position[0], pose.position[1], pose.position[2], 0.];
                    body.orientation = crate::physworld::rotation_quaternion(
                        pose.basis.map(|a| [a[0], a[1], a[2], 0.]),
                    );
                    body.filter_info = collision_filter::filter_info(layer);
                    body.material_id = material;
                    body.motion_type = 1;
                    body.flags &= !(0x20000 | 0x4000); // 08e560 defaults: no trigger contacts and all bodies enabled.
                }
                let declaration = self.entity_registry.types.declaration(
                    self.entity_registry.factories[62],
                    0,
                    scheduling(&fields, DeclarationScheduling::from_base_flags(0))?,
                )?;
                let mut component = PhysicsWorldComponent::from_creation(
                    path,
                    source.clone(),
                    Vec::new(),
                    creation,
                );
                component.animation = Some((placement, mapping));
                {
                    let mut world = self
                        .physics_queries
                        .world
                        .write()
                        .map_err(|_| "animated physics owner poisoned")?;
                    if let Err(error) = component.register_shapes(&mut world.geometry) {
                        component.reject_shapes(&mut world.geometry)?;
                        bevy::log::warn!("Animated collision for {}: {error}", entity.id);
                        continue;
                    }
                }
                let handle = ComponentFactory {
                    declaration: &declaration,
                    pool: &mut self.physics_body_state.animated_bodies,
                    registry,
                    grow_one_at_a_time: false,
                }
                .create(
                    &mut self.entity_registry.entities[index].components,
                    declaration.scheduling.starts_on_spawn(),
                    |_, _, _| Ok(component),
                    |_, _, _| Ok(()),
                )?
                .ok_or("animated collision component creation disabled")?;
                self.entity_registry
                    .declarations
                    .insert(handle.packed(), declaration);
                self.physics_body_state
                    .animated_collision
                    .insert(placement, handle);
            }
        }
        Ok(())
    }

    pub(in crate::app) fn publish_animated_collision(
        &mut self,
        placement: usize,
        joints: &[[[f32; 4]; 3]],
    ) -> Result<(), String> {
        let Some(&handle) = self.physics_body_state.animated_collision.get(&placement) else {
            return Ok(());
        };
        let component = self
            .physics_body_state
            .animated_bodies
            .get(handle.slot)
            .ok_or("animated collision owner absent")?;
        let index = component
            .owner
            .entity
            .ok_or("animated collision entity absent")?;
        let (_, mapping) = component
            .animation
            .as_ref()
            .ok_or("animated collision has no joint mapping")?;
        let frame = self.entity_registry.entities[index].frame.pose;
        let shared = self.physics_queries.world.clone();
        let mut guard = shared
            .write()
            .map_err(|_| "animated collision world poisoned")?;
        let query = &mut *guard;
        let mut registry = self
            .component_lifecycle
            .registry
            .take()
            .ok_or("animated collision registry absent")?;
        let result = (|| {
            scene_publication_events!(self, &mut registry, publication);
            for (&body, entry) in component.bodies.iter().zip(mapping.iter()) {
                let joint = joints
                    .get(usize::from(entry.joint))
                    .ok_or("animated collision joint is outside the pose")?;
                let joint = ReferenceFrame {
                    position: [joint[0][3], joint[1][3], joint[2][3]],
                    basis: std::array::from_fn(|axis| {
                        [joint[0][axis], joint[1][axis], joint[2][axis]]
                    }),
                };
                // 76a180 -> ae3540 multiplies the world joint by the inverse
                // of the RAG6 body-to-joint transform.
                let pose = compose(frame, joint);
                let inverse_basis = std::array::from_fn(|axis| {
                    std::array::from_fn(|lane| entry.transform[lane][axis])
                });
                let mut pose = compose(
                    pose,
                    ReferenceFrame {
                        position: [0.; 3],
                        basis: inverse_basis,
                    },
                );
                for lane in 0..3 {
                    let [x, y, z, _] = entry.transform[3];
                    pose.position[lane] -=
                        y * pose.basis[1][lane] + x * pose.basis[0][lane] + z * pose.basis[2][lane];
                }
                let transform = std::array::from_fn(|axis| {
                    let [x, y, z] = if axis < 3 {
                        pose.basis[axis]
                    } else {
                        pose.position
                    };
                    [x, y, z, if axis < 3 { 0. } else { 1. }]
                });
                query.storage.set_body_transform(
                    &mut query.geometry,
                    &mut publication,
                    body,
                    transform,
                    0,
                )?;
            }
            Ok(())
        })();
        self.component_lifecycle.registry = Some(registry);
        result
    }
}
