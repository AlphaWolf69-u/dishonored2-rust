//! Level-owned trigger bodies and component lifecycle. Render views borrow this
//! world; they do not build a second collision world for environment queries.
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, RwLock,
};

use bevy::prelude::{default, Resource};
use hashbrown::HashMap;

use crate::{
    archive,
    assets::entities::triggers::TriggerAssets,
    entities,
    gameplay::{
        collision_queries::CollisionQueries,
        component_state::{
            declaration::DeclarationScheduling,
            entity::{ComponentDeclaration, ComponentFactory, ComponentHandle, EntityComponents},
            lifecycle::ComponentLifecycleWorld,
            pool::ComponentPool,
            types::ComponentTypes,
            ComponentOwner, ComponentRegistry,
        },
        physics_actor::{ActorBody, PhysicsActor, PhysicsActorLinks},
        physics_world::{
            storage::WorldStorage, ComponentPublicationEvents, PublicationSignals, WorldInfo,
        },
        shape_point_query::ShapePointContact,
        trigger_body::{DeferredPhysicsState, TriggerComponent, TriggerComponentStore},
        water_component::WaterComponent,
        world_point_query::{
            level::LevelPointQueries, WorldPointQuery, WorldPointRequest, WorldQueryShape,
        },
    },
    rendering::environment_contacts::{ContactEntity, EnvironmentViewContacts},
};
#[macro_use]
mod publication;
mod entity_registry;
use entity_registry::EntityRegistry;
mod physics_queries;
use physics_queries::PhysicsQueries;
mod component_lifecycle;
use component_lifecycle::ComponentLifecycle;
mod persistent_world;
use persistent_world::PersistentWorldState;
mod physics_body_state;
use physics_body_state::PhysicsBodyState;
#[macro_use]
mod rigid_family;
mod ai_cue_components;
mod ai_cue_events;
pub(super) mod ai_managers;
pub(super) mod ai_sections;
mod ai_smart_objects;
mod ai_startup;
mod ai_world;
mod animated_collision;
mod audio;
pub(super) mod breakable;
pub(super) mod carrying_host;
pub(super) mod carrying_resources;
mod constraint;
mod constraint_removal;
mod contact_damage;
mod crew;
mod crew_collectors;
mod crew_modules;
pub(super) mod damage;
pub(super) mod damage_zone;
pub(super) mod document_hierarchy;
mod document_pickup;
mod document_rigid;
mod entity_activation;
mod entity_messages;
mod entity_removal;
mod equipment_reference;
pub(super) mod explosion_effects;
pub(super) mod explosions;
pub(super) mod flammable;
mod flash_surfaces;
pub(in crate::app) mod fx_component;
pub(super) mod grapple_catch;
pub(in crate::app) mod grapple_release;
mod grenade_cooking;
pub(super) mod grenades;
mod heart_context;
mod heart_sensor;
mod interaction_components;
pub(super) mod interaction_queries;
pub(super) mod level_bodies;
mod loot;
pub(super) mod melee;
pub(in crate::app) mod occluded_sensor;
pub(super) mod openable;
mod player_queries;
pub(super) mod player_reference;
pub(super) mod preparation;
pub(super) mod projectiles;
mod retargeting;
pub(super) mod rigid_actor;
mod rigid_diagnostics;
pub(super) mod runtime_animation;
pub(super) mod runtime_entities;
pub(super) mod simulation;
pub(super) mod sound_volumes;
mod startup;
pub(super) mod throwable;
pub(super) mod trigger_events;
mod usable_static;
mod water_bodies;
mod water_impacts;
pub(super) mod water_publication;
pub(super) mod water_simulation;
mod wind_bodies;
pub(super) mod windblast;
use interaction_components::UsableComponent;
pub(super) mod lifetime;
pub(super) mod whale_oil_tank;

struct PhysicsEntity {
    /// Host slot reuse starts only after all native consumer acknowledgements.
    retired: bool,
    /// The actual Player owns its identity; the scene hosts its reference actor.
    external: bool,
    name: String,
    shared: crate::gameplay::entity_lifetime::EntityId,
    components: EntityComponents,
    class: usize,
    environment: Option<(usize, bool)>,
    flags: u8,
    entity_flags: u32,
    entity_flags_d7: u8,
    priority: i32,
    frame: crate::gameplay::reference_frame::PublishedFrame,
    timespace: u32,
    /// bevy_backend: the live identity whose name/class already matched this
    /// entity (`u64::MAX` none). Both are fixed for an identity's generation,
    /// so `entity_frame` compares them once instead of every frame.
    verified: std::sync::atomic::AtomicU64,
}

#[derive(Resource)]
pub(super) struct PhysicsScene {
    pub(in crate::app) controller_feedback: Option<Arc<super::controller_feedback::Shared>>,
    owner_id: usize,
    contact_unbent_duration: Option<f32>,
    entity_flags_d4: Vec<u8>,
    /// Source component presence for the AITampering lookup in 876ff0.
    /// One compact lane per actual header; None is never assumed absent.
    removal_tampering: Vec<Option<bool>>,
    grapple_dependency_ranges: [Option<[i32; 2]>; 5],
    entity_registry: EntityRegistry,
    triggers: ComponentPool<TriggerComponent>,
    /// Wind payloads already live in the existing wind owner; these are their
    /// common component reference/lifecycle headers, not another wind field.
    winds: ComponentPool<ComponentOwner>,
    audios: ComponentPool<crate::gameplay::sound::component::AudioComponent>,
    usables: ComponentPool<UsableComponent>,
    static_usables: ComponentPool<UsableComponent>,
    usable_uses: std::collections::VecDeque<usable_static::AcceptedUse>,
    pickables: ComponentPool<crate::gameplay::pickable_component::PickableComponent>,
    charm_pickables: ComponentPool<crate::gameplay::pickable_component::PickableComponent>,
    charm_assignments: Vec<crate::gameplay::pickable_component::CheckedComponent>,
    pickable_class_range: [i32; 2],
    readable_components: HashMap<String, crate::gameplay::pickable_component::CheckedComponent>,
    loots: ComponentPool<crate::gameplay::loot_component::LootComponent>,
    // Concrete subtype factories retain their own handles and generations.
    pub(in crate::app) throw_observation: Option<throwable::ThrowObservation>,
    /// Dynamic breakable poses captured immediately before the owner rigid
    /// body is stopped.  StopRigid removes the canonical body before the
    /// later ReleaseChunk effect runs, so the release path cannot reconstruct
    /// the speaker/debris pose from the ordinary entity publication cache.
    breakable_dynamic_snapshots: HashMap<
        usize,
        (
            crate::gameplay::reference_frame::ReferenceFrame,
            [[f32; 3]; 2],
        ),
    >,
    grenades: ComponentPool<crate::gameplay::grenade::Component>,
    ///Host callback retry position in the actual clock's1/2/3 stage frame.
    grenade_resources: HashMap<(u64, u32), grenades::Resources>,
    grenade_actions: std::collections::VecDeque<grenades::Action>,
    grenades_prepared: bool,
    projectiles: ComponentPool<super::projectiles::Component>,
    pub(super) damage_feedback: [Option<super::hud_movie::DamageHit>; 10],
    pub(super) flash_feedback: bool,
    audio_bindings: Vec<entities::audio::AudioBinding>,
    audio_handles: Vec<ComponentHandle>,
    component_lifecycle: ComponentLifecycle,
    trigger_material: u16,
    trigger_range: [i32; 2],
    area_range: [i32; 2],
    dependency_ranges: [[i32; 2]; 2],
    physics_queries: PhysicsQueries,
    ai_crew: AiCrewState,
    water: WaterState,
    persistent_world: PersistentWorldState,
    physics_body_state: PhysicsBodyState,
}

impl PhysicsScene {
    pub(crate) fn persistent_save_projection(
        &self,
    ) -> Vec<crate::savegame::state::PersistentEntityState> {
        self.entity_registry
            .entities
            .iter()
            .filter(|entity| !entity.retired)
            .map(|entity| crate::savegame::state::PersistentEntityState {
                id: entity.shared.raw(),
                name: entity.name.clone(),
                position: entity.frame.pose.position,
                basis: entity.frame.pose.basis,
                velocities: entity.frame.velocities,
            })
            .collect()
    }

    pub(in crate::app) fn contact_unbent_duration(&self) -> Option<f32> {
        self.contact_unbent_duration
    }

    pub(in crate::app) fn publish_entity_timespace(
        &mut self,
        live: &crate::gameplay::entity_lifetime::LiveEntities,
        id: crate::gameplay::entity_lifetime::EntityId,
        space: u32,
    ) -> Result<(), String> {
        self.entity_time_binding(live, id)?;
        if space > 1 {
            return Err("entity time transition selector is outside world/unbent".into());
        }
        let index = self.entity_registry.shared_indices[&id];
        self.entity_registry.entities[index].timespace = space;
        Ok(())
    }

    /// Raw entityD1 bit2 is the source's explicit time-sync exclusion.
    pub(in crate::app) fn entity_time_binding(
        &self,
        live: &crate::gameplay::entity_lifetime::LiveEntities,
        id: crate::gameplay::entity_lifetime::EntityId,
    ) -> Result<(u32, bool), String> {
        if live.get(id).is_none() {
            return Err("time-sync entity generation is stale".into());
        }
        let &index = self
            .entity_registry
            .shared_indices
            .get(&id)
            .ok_or("time-sync entity has no canonical scene owner")?;
        let entity = self
            .entity_registry
            .entities
            .get(index)
            .ok_or("time-sync entity slot is absent")?;
        if entity.retired || entity.shared != id {
            return Err("time-sync entity owner is retired".into());
        }
        Ok((entity.timespace, entity.entity_flags & 0x400 != 0))
    }

    pub(super) fn entity_frame(
        &self,
        live: &crate::gameplay::entity_lifetime::LiveEntities,
        id: crate::gameplay::entity_lifetime::EntityId,
    ) -> Result<Option<crate::gameplay::reference_frame::ReferenceFrame>, String> {
        let Some((name, class)) = live.get(id) else {
            return Err("entity frame identity is stale".into());
        };
        let Some(&index) = self.entity_registry.shared_indices.get(&id) else {
            return Ok(None);
        };
        let entity = self
            .entity_registry
            .entities
            .get(index)
            .ok_or("entity frame index is stale")?;
        use std::sync::atomic::Ordering::Relaxed;
        if entity.verified.load(Relaxed) != id.raw() {
            // Exact equality implies the case-insensitive match and is a plain
            // memory compare; the byte-wise lowercase compare runs only otherwise.
            let same_name = entity.name == name || entity.name.eq_ignore_ascii_case(name);
            if entity.class != class || !same_name {
                return Err("entity frame owner differs".into());
            }
            entity.verified.store(id.raw(), Relaxed);
        }
        if live.stage(id) != Some(crate::gameplay::entity_lifetime::Stage::Spawned) {
            return Ok(None);
        }
        if let Some(handle) = entity.components.reference_actor {
            let actor = self
                .physics_body_state
                .actors
                .actors
                .get(handle.slot)
                .ok_or("entity reference actor absent")?;
            // The reference actor owns the current physics transform. No render
            // placement frame is substituted for an absent actor.
            return Ok(Some(actor.frame.current));
        }
        Ok(Some(entity.frame.pose))
    }

    pub(super) fn audio_component_live(&self, packed: u64, generation: u32) -> bool {
        let Ok(handle) = ComponentHandle::from_packed(packed) else {
            return false;
        };
        handle.class_id == self.entity_registry.classes[4]
            && self.audios.get(handle.slot).is_some_and(|audio| {
                audio.started
                    && audio.owner.entity.is_some()
                    && audio.owner.generation == generation
            })
    }

    pub(super) fn audio_owner_timespace(&self, packed: u64, generation: u32) -> Option<u32> {
        let handle = ComponentHandle::from_packed(packed).ok()?;
        if handle.class_id != self.entity_registry.classes[4] {
            return None;
        }
        let audio = self.audios.get(handle.slot)?;
        if !audio.started || audio.owner.generation != generation {
            return None;
        }
        self.entity_registry
            .entities
            .get(audio.owner.entity?)
            .map(|entity| entity.timespace)
    }

    pub(super) fn visit_audio(
        &mut self,
        mut visit: impl FnMut(
            ComponentHandle,
            &entities::audio::AudioBinding,
            &mut crate::gameplay::sound::component::AudioComponent,
        ) -> Result<(), String>,
    ) -> Result<(), String> {
        for index in 0..self.audios.chunk_count() * self.audios.items_per_chunk {
            let Some(audio) = self.audios.get_at(index) else {
                continue;
            };
            let handle = ComponentHandle {
                class_id: self.entity_registry.classes[4],
                slot: u16::try_from(index).map_err(|_| "audio slot exceeds pool identity")?,
            };
            let runtime = audio.runtime_definition.clone();
            let declaration = audio.owner.declaration;
            let binding = match runtime.as_deref() {
                Some(binding) => binding,
                None => self
                    .audio_bindings
                    .get(declaration.ok_or("audio instance declaration is absent")?)
                    .ok_or("audio instance definition is absent")?,
            };
            let audio = self
                .audios
                .get_at_mut(index)
                .ok_or("audio instance disappeared")?;
            visit(handle, binding, audio)?;
        }
        Ok(())
    }

    pub(super) fn point_queries(&self) -> Result<Arc<RwLock<LevelPointQueries>>, String> {
        let query_owner = self
            .physics_queries
            .world
            .read()
            .map_err(|_| "level physics query owner is poisoned".to_owned())?;
        query_owner.ready().map_err(str::to_owned)?;
        drop(query_owner);
        Ok(self.physics_queries.world.clone())
    }

    fn finish_point_queries(&mut self) -> Result<(), String> {
        let shared_world = self.physics_queries.world.clone();
        let world = shared_world
            .read()
            .map_err(|_| "level physics query owner is poisoned")?;
        let owners = world.resolve_wind_owners(|body| {
            let data =
                crate::gameplay::collision_user_data::CollisionUserData::decode(body.user_data)?;
            let entity = data.entity(|handle| self.owner(handle).ok())?;
            let entity = self
                .entity_registry
                .entities
                .get(entity)
                .ok_or("wind collision entity absent")?;
            let class = self
                .entity_registry
                .types
                .classes()
                .hierarchy()
                .type_id(entity.class)?;
            if !(self.trigger_range[0]..=self.trigger_range[1]).contains(&class) {
                return Ok(None);
            }
            if data.component.class_id != self.entity_registry.classes[0] {
                return Err("wind query trigger body has incompatible component owner".into());
            }
            let trigger = self
                .triggers
                .get(data.component.slot)
                .ok_or("wind collision trigger component absent")?;
            let Some(wind) = trigger.wind else {
                return Ok(None);
            };
            let entity = self
                .owner(wind)?
                .entity
                .ok_or("trigger wind has no entity")?;
            Ok(Some(
                self.entity_registry
                    .entities
                    .get(entity)
                    .ok_or("trigger wind entity absent")?
                    .name
                    .clone(),
            ))
        });
        drop(world);
        // Publish through the existing owner after all component startup writes.
        // Once published, render/FX leases share the same immutable geometry.
        let mut query_owner = self
            .physics_queries
            .world
            .write()
            .map_err(|_| "level physics query owner is poisoned")?;
        let world = &mut *query_owner;
        world.geometry.release_immutable_sources();
        world.publish_wind_owners(owners);
        Ok(())
    }

    pub(super) fn load(
        catalog: &archive::Catalog,
        document: &entities::Document,
        map: &str,
        volumes: &[crate::rendering::environment::RuntimeEnvironmentVolume],
        texts: &mut crate::assets::declaration_texts::PhysicsSeed,
        shape_sources: &mut crate::physworld::source::ShapeSources,
        live: &mut crate::gameplay::entity_lifetime::LiveEntities,
        interactions: Option<&super::interactions::Interactions>,
        entity_events: &mut crate::gameplay::entity_events::EntityEvents,
        models: &[entities::PlacedModel],
        joint_frames: &super::joint_frames::JointFrames,
        level_bodies: Option<&level_bodies::PreparedLevelBodies>,
        constraint_admission: &super::machinery::ConstraintAdmission,
    ) -> Result<Self, String> {
        let types = ComponentTypes::acquire(catalog)?;
        let constructor_tag = types.intern_name(Some(b"MAIN"))?;
        let factory = |name: &[u8]| {
            types
                .factories()
                .iter()
                .find(|p| {
                    types
                        .classes()
                        .metadata(p.class)
                        .and_then(|class| types.classes().name_text(class.name))
                        == Some(name)
                })
                .map(|p| p.pool_index)
                .ok_or_else(|| {
                    format!(
                        "physics component factory absent: {}",
                        String::from_utf8_lossy(name)
                    )
                })
        };
        // Pool32 is the installed reference-frame actor factory, audited with
        // the same executable metadata as its constructor and body interfaces.
        let factories = [
            factory(b"arkCpntTrigger")?,
            factory(b"arkCpntWater")?,
            factory(b"arkCpntWind")?,
            32,
            factory(b"arkCpntAudio")?,
            factory(b"arkCpntUsableWithStateList")?,
            factory(b"arkCpntPickable_Simple")?,
            factory(b"arkCpntLoot")?,
            factory(b"arkCpntRigidBody")?,
            factory(b"arkCpntFaction")?,
            factory(b"arkCpntHealth")?,
            factory(b"arkCpntBreakable")?,
            factory(b"arkCpntRigidBodyThrowable")?,
            factory(b"arkCpntProjectile")?,
            factory(b"arkCpntPhysicsWorld")?,
            factory(b"arkCpntAnimBase")?,
            factory(b"arkCpntHealthDoor")?,
            factory(b"arkCpntSoundVolumeControl")?,
            factory(b"arkCpntDamageZone")?,
            factory(b"arkCpntGrenade")?,
            factory(b"arkCpntAIDangerZone")?,
            factory(b"arkCpntAIStatistics")?,
            factory(b"arkCpntTimersManager")?,
            factory(b"arkCpntAIManager_Cues")?,
            factory(b"arkCpntAICrewDispatch")?,
            factory(b"arkCpntDSM")?,
            factory(b"arkCpntFleeManager")?,
            factory(b"arkCpntAIWorldCoordinationBB")?,
            factory(b"arkCpntAIVisionManager")?,
            factory(b"arkCpntAICrewCore")?,
            factory(b"arkCpntAICrewKnowledgeBB")?,
            factory(b"arkCpntAICrewCoordinationBB")?,
            factory(b"arkCpntAICrewDecision")?,
            factory(b"arkCpntAICrewCollector_Area")?,
            factory(b"arkCpntAICrewCollector_Combat")?,
            factory(b"arkCpntAICrewCollector_Notification")?,
            factory(b"arkCpntAICrewCollector_Search")?,
            factory(b"arkCpntAICrewCollector_Herd")?,
            factory(b"arkCpntAICrewModule_CombatChase")?,
            factory(b"arkCpntAICrewModule_CombatMelee")?,
            factory(b"arkCpntAICrewModule_Search")?,
            factory(b"arkCpntAICrewModule_Spot_Link")?,
            factory(b"arkCpntAICrewModule_CombatRanged")?,
            factory(b"arkCpntAICrewModule_CombatFake")?,
            factory(b"arkCpntAICrewModule_CombatFlank")?,
            factory(b"arkCpntAICrewModule_Spot_Hideout")?,
            factory(b"arkCpntAICrewModule_CombatTether")?,
            factory(b"arkCpntAICrewModule_CombatAlarm")?,
            factory(b"arkCpntObservable")?,
            factory(b"arkCpntAIAttentionSource")?,
            factory(b"arkCpntAIInvestigateSpot")?,
            factory(b"arkCpntAISearchSpot_Dynamic")?,
            factory(b"arkCpntFlashSurface")?,
            factory(b"arkCpntInteractiveMap")?,
            factory(b"arkCpntGrenadeCooking")?,
            factory(b"arkCpntOpenable")?,
            factory(b"arkCpntRetargeting")?,
            factory(b"arkCpntFX")?,
            factory(b"arkCpntUsableStatic")?,
            factory(b"arkCpntConstraint")?,
            factory(b"arkCpntWhaleOilTank")?,
            factory(b"arkCpntPickable_BoneCharm")?,
            factory(b"arkCpntPhysicsSystem")?,
            factory(b"arkCpntFlammable")?,
        ];
        let names = types
            .classes()
            .hierarchy()
            .registration_order()
            .iter()
            .map(|&index| {
                let class = types
                    .classes()
                    .metadata(index)
                    .ok_or("physics class metadata absent")?;
                let name = types
                    .classes()
                    .name_text(class.name)
                    .ok_or("physics class name absent")?;
                Ok((name.to_vec(), index))
            })
            .collect::<Result<HashMap<_, _>, String>>()?;
        let hierarchy = types.classes().hierarchy();
        let entity_range = |name: &[u8]| {
            hierarchy.type_range(*names.get(name).ok_or("physics entity class absent")?)
        };
        let grapple_dependency_ranges = [
            b"arkCpntInteractable".as_slice(),
            b"arkCpntNavigation".as_slice(),
            b"arkMovable".as_slice(),
            b"arkCpntAIPhysicsReaction".as_slice(),
            b"arkCpntPhysicsSystemEvolved".as_slice(),
        ]
        .map(|name| {
            names
                .get(name)
                .map(|&index| hierarchy.type_range(index))
                .transpose()
        });
        let [interactable_range, navigation_range, movable_range, reaction_range, evolved_range] =
            grapple_dependency_ranges;
        let grapple_dependency_ranges = [
            interactable_range?,
            navigation_range?,
            movable_range?,
            reaction_range?,
            evolved_range?,
        ];
        let trigger_range = entity_range(b"arkTrigger")?;
        let area_range = entity_range(b"arkAreaVolume")?;
        let mut classes = [0; 64];
        for i in 0..factories.len() {
            classes[i] = hierarchy.type_id(types.factory(factories[i])?.class)?;
        }
        let pickable_class_range = hierarchy.type_range(types.factory(factories[6])?.class)?;
        let dependency_ranges = [
            hierarchy.type_range(types.factory(factories[1])?.class)?,
            hierarchy.type_range(types.factory(factories[2])?.class)?,
        ];
        let geometry = TriggerAssets::load_with_sources(document, map, catalog, shape_sources)?;
        let read = |name: &str| {
            catalog
                .read(name)
                .map(|v| v.map(|b| entities::declaration_text(&b).into_owned()))
                .map_err(|e| e.to_string())
        };
        let water_bindings = entities::water::water_bindings(document, read)?;
        let audio_bindings = entities::audio::audio_bindings(document, catalog, read)?;
        let wind_scheduling = entities::component_scheduling(
            document,
            "cpntwind",
            DeclarationScheduling::from_base_flags(0),
            read,
        )?;
        let definitions = document
            .definitions
            .iter()
            .filter(|d| d.kind == "entity")
            .map(|d| (d.id.as_str(), d))
            .collect::<HashMap<_, _>>();
        let volume_indices = volumes
            .iter()
            .enumerate()
            .map(|(i, v)| (v.id.as_str(), (i, v.is_water_volume)))
            .collect::<HashMap<_, _>>();
        let constants = crate::assets::physics_material::MaterialConstants::acquire(catalog)?;
        let mut materials = crate::gameplay::materials::MaterialOwner::new(constants, 16)?;
        //0932d0 writes08b6d0's code-resource declaration into preset0+60.
        //The registered descriptor142283fc8 names default_preset; ordinary
        //surfaces with no physics override legitimately keep material ID0.
        let default_preset = materials.declaration_with_texts(catalog, "default_preset", texts)?;
        materials.bind_default_preset(default_preset)?;
        let declaration =
            materials.declaration_with_texts(catalog, "narrow_phase_trigger", texts)?;
        let trigger_material = materials.resolve(declaration, |_, _, _, _| {
            panic!("material subscriber before level initialization")
        })?;
        let water_declarations = water_bindings
            .iter()
            .map(|binding| {
                binding.startup(|name| materials.declaration_with_texts(catalog, name, texts))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let bounds = entities::physics::world_physics_bounds(document)?
            .ok_or("physics worldspawn bounds absent")?;
        static NEXT_WORLD: AtomicUsize = AtomicUsize::new(1);
        let owner_id = NEXT_WORLD.fetch_add(1, Ordering::Relaxed);
        let mut world = WorldStorage::new(WorldInfo::game_settings(bounds), owner_id, materials)?;
        //093a40: these actual userdata vtables all use06d040(null matrix)
        // at+20. Other body families must publish their real matrix policy.
        for index in [0, 8, 12, 14] {
            world.register_collision_class_without_matrix(classes[index]);
        }
        // 76abc0 -> 768fe0 constructs matrix-bearing userdata for each system.
        world.register_collision_class_with_matrix(classes[62]);
        world.initialize_game_timespaces()?;
        let faction_session =
            crate::gameplay::faction_registry::SessionFactionRegistry::acquire(catalog)?;
        faction_session.acquire_all_registered(catalog)?;
        let faction_manager = Some(faction_session.snapshot()?.into_manager()?);
        let cvars = crate::platform::console::shared().read();
        let mut scene = Self {
            controller_feedback: None,
            owner_id,
            contact_unbent_duration: entities::physics::world_contact_unbent_duration(document)?,
            entity_flags_d4: Vec::new(),
            removal_tampering: Vec::new(),
            physics_body_state: PhysicsBodyState {
                post_updates: Default::default(),
                post_frame: 0,
                pre_updates: Default::default(),
                pre_frame: 0,
                rigid_pre_started: false,
                rigid_post_started: false,
                rigid_post_publication_cursor: [0; 2],
                simulation: Some(simulation::PhysicsFrameDriver::new()),
                pre_path: Vec::new(),
                body_commands: crate::gameplay::physics_world::commands::PhysicsCommands::new()?,
                body_activation_events: Default::default(),
                constraints: types.create_pool(factories[59], &cvars.cvars)?,
                constraints_pending_enable: false,
                static_usable_updates_pending: false,
                rigid_bodies: types.create_pool(factories[8], &cvars.cvars)?,
                throwables: types.create_pool(factories[12], &cvars.cvars)?,
                level_bodies: types.create_pool(factories[14], &cvars.cvars)?,
                animated_bodies: types.create_pool(factories[62], &cvars.cvars)?,
                animated_collision: HashMap::new(),
                animations: types.create_pool(factories[15], &cvars.cvars)?,
                animation_audio_pending: false,
                free_rigid_movement: Vec::new(),
                rigid_wind_bodies: Vec::new(),
                rigid_post_path: Vec::new(),
                rigid_placements: HashMap::new(),
                initial_rigid_frames: HashMap::new(),
                actors: PhysicsActorLinks {
                    actors: types.create_pool(factories[3], &cvars.cvars)?,
                    bodies: Vec::new(),
                },
            },
            physics_queries: PhysicsQueries {
                world: Arc::new(RwLock::new(LevelPointQueries::new(world, geometry))),
                queries: CollisionQueries::default(),
                sensor_queries: Some(occluded_sensor::SensorQueries::default()),
                executor: WorldPointQuery::new(u32::MAX)?,
            },
            triggers: types.create_pool(factories[0], &cvars.cvars)?,
            water: WaterState {
                water_bindings,
                water_declarations,
                waters: types.create_pool(factories[1], &cvars.cvars)?,
                contacts: crate::gameplay::water_contacts::WaterContactManager::new()?,
                water_simulation: Default::default(),
                water_notifications: Default::default(),
                water_impacts: Default::default(),
            },
            winds: types.create_pool(factories[2], &cvars.cvars)?,
            audios: types.create_pool(factories[4], &cvars.cvars)?,
            usables: types.create_pool(factories[5], &cvars.cvars)?,
            static_usables: types.create_pool(factories[58], &cvars.cvars)?,
            usable_uses: Default::default(),
            pickables: types.create_pool(factories[6], &cvars.cvars)?,
            charm_pickables: types.create_pool(factories[61], &cvars.cvars)?,
            charm_assignments: Vec::new(),
            pickable_class_range,
            readable_components: HashMap::new(),
            loots: types.create_pool(factories[7], &cvars.cvars)?,
            persistent_world: PersistentWorldState {
                breakables: types.create_pool(factories[11], &cvars.cvars)?,
                pending_breakable_journals: Default::default(),
                prepared_breakables: Vec::new(),
                prepared_sound_volumes: Vec::new(),
                prepared_openables: Vec::new(),
                openable_uses_pending: false,
                openable_updates_pending: false,
                sound_volumes: types.create_pool(factories[17], &cvars.cvars)?,
                damage_zones: types.create_pool(factories[18], &cvars.cvars)?,
                flammables: types.create_pool(factories[63], &cvars.cvars)?,
                ignitions: Default::default(),
                trigger_notices: Vec::new(),
                player_triggers: None,
                flash_surfaces: types.create_pool(factories[52], &cvars.cvars)?,
                interactive_maps: types.create_pool(factories[53], &cvars.cvars)?,
                cooking_surfaces: types.create_pool(factories[54], &cvars.cvars)?,
                openables: types.create_pool(factories[55], &cvars.cvars)?,
                retargeters: types.create_pool(factories[56], &cvars.cvars)?,
                fx_components: types.create_pool(factories[57], &cvars.cvars)?,
                whale_oil_tanks: types.create_pool(factories[60], &cvars.cvars)?,
                prepared_whale_oil_tanks: Vec::new(),
                whale_oil_tank_updates_pending: false,
                fx_publications: Vec::new(),
                damage_zone_effects: HashMap::new(),
                document_hierarchy: Default::default(),
                health: types.create_pool(factories[10], &cvars.cvars)?,
                health_doors: types.create_pool(factories[16], &cvars.cvars)?,
                damage_player: None,
                contact_damage: HashMap::new(),
            },
            throw_observation: None,
            breakable_dynamic_snapshots: HashMap::new(),
            grenades: types.create_pool(factories[19], &cvars.cvars)?,
            ai_crew: AiCrewState {
                ai_danger_zones: types.create_pool(factories[20], &cvars.cvars)?,
                statistics: types.create_pool(factories[21], &cvars.cvars)?,
                timers: types.create_pool(factories[22], &cvars.cvars)?,
                ai_cues: types.create_pool(factories[23], &cvars.cvars)?,
                ai_crews: types.create_pool(factories[24], &cvars.cvars)?,
                ai_dsm: types.create_pool(factories[25], &cvars.cvars)?,
                ai_flee: types.create_pool(factories[26], &cvars.cvars)?,
                ai_coordination: types.create_pool(factories[27], &cvars.cvars)?,
                ai_vision: types.create_pool(factories[28], &cvars.cvars)?,
                crew_cores: types.create_pool(factories[29], &cvars.cvars)?,
                crew_knowledge: types.create_pool(factories[30], &cvars.cvars)?,
                crew_coordination: types.create_pool(factories[31], &cvars.cvars)?,
                crew_decisions: types.create_pool(factories[32], &cvars.cvars)?,
                ai_crew_area: types.create_pool(factories[33], &cvars.cvars)?,
                ai_crew_combat: types.create_pool(factories[34], &cvars.cvars)?,
                ai_crew_notification: types.create_pool(factories[35], &cvars.cvars)?,
                ai_crew_search: types.create_pool(factories[36], &cvars.cvars)?,
                ai_crew_herd: types.create_pool(factories[37], &cvars.cvars)?,
                crew_chase: types.create_pool(factories[38], &cvars.cvars)?,
                crew_melee: types.create_pool(factories[39], &cvars.cvars)?,
                crew_search_module: types.create_pool(factories[40], &cvars.cvars)?,
                crew_link: types.create_pool(factories[41], &cvars.cvars)?,
                crew_ranged: types.create_pool(factories[42], &cvars.cvars)?,
                crew_fake: types.create_pool(factories[43], &cvars.cvars)?,
                crew_flank: types.create_pool(factories[44], &cvars.cvars)?,
                crew_hideout: types.create_pool(factories[45], &cvars.cvars)?,
                crew_tether: types.create_pool(factories[46], &cvars.cvars)?,
                crew_alarm: types.create_pool(factories[47], &cvars.cvars)?,
                observables: types.create_pool(factories[48], &cvars.cvars)?,
                attention_sources: types.create_pool(factories[49], &cvars.cvars)?,
                investigate_spots: types.create_pool(factories[50], &cvars.cvars)?,
                dynamic_search_spots: types.create_pool(factories[51], &cvars.cvars)?,
                cue_actions: Default::default(),
                cue_update_marker: None,
                ai_stage_frame: None,
                factions: types.create_pool(factories[9], &cvars.cvars)?,
                faction_session,
                faction_manager,
            },
            grenade_resources: Default::default(),
            grenade_actions: Default::default(),
            grenades_prepared: false,
            projectiles: types.create_pool(factories[13], &cvars.cvars)?,
            damage_feedback: [None; 10],
            flash_feedback: false,
            audio_bindings,
            audio_handles: Vec::new(),
            grapple_dependency_ranges,
            entity_registry: EntityRegistry {
                types,
                factories,
                classes,
                entities: Vec::new(),
                free_entities: Vec::new(),
                shared_indices: HashMap::new(),
                declarations: HashMap::new(),
            },
            component_lifecycle: ComponentLifecycle {
                registry: Some(ComponentRegistry::new()?),
                deferred: DeferredPhysicsState {
                    world_flags: [0; 2],
                    component_flag: 0,
                },
                signals: default(),
                retirement: None,
                gameplay_component_drain: None,
            },
            trigger_material,
            trigger_range,
            area_range,
            dependency_ranges,
        };
        drop(cvars);
        startup::install_activation_observers(&mut scene.component_lifecycle.signals, owner_id);
        scene.physics_queries.queries.set_submission_allowed(true);
        let mut registry = scene
            .component_lifecycle
            .registry
            .take()
            .ok_or("physics component registry absent")?;
        let preparation = (|| -> Result<(), String> {
            let mut entity_indices = HashMap::<String, usize>::new();
            let query_owner = scene.physics_queries.world.clone();
            let query_world = query_owner
                .read()
                .map_err(|_| "level physics query owner is poisoned")?;
            for index in 0..query_world.geometry.placements.len() {
                let placement = query_world.geometry.placements[index]
                    .as_ref()
                    .ok_or("prepared trigger placement absent")?;
                let existing = entity_indices.get(&placement.binding.entity_id).copied();
                let entity_index = existing.unwrap_or(scene.entity_registry.entities.len());
                let definition = definitions
                    .get(placement.binding.entity_id.as_str())
                    .ok_or("trigger entity declaration absent")?;
                let class = definition
                    .fields
                    .iter()
                    .find_map(|(k, v)| {
                        if k == "class" {
                            if let entities::Value::Atom(v) = v {
                                Some(v.trim_matches('"'))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    })
                    .ok_or("trigger entity class name absent")?;
                let class = *names
                    .get(class.as_bytes())
                    .ok_or_else(|| format!("trigger entity class unsupported: {class}"))?;
                if existing.is_none() {
                    let shared = live.allocate_managed(
                        Arc::from(placement.binding.entity_id.as_str()),
                        class,
                        None,
                        0,
                        constructor_tag,
                    )?;
                    let entity = PhysicsEntity {
                        retired: false,
                        external: false,
                        name: placement.binding.entity_id.clone(),
                        shared,
                        components: EntityComponents::new(entity_index),
                        class,
                        environment: volume_indices
                            .get(placement.binding.entity_id.as_str())
                            .copied(),
                        flags: 0,
                        entity_flags: 0x001e_8008,
                        entity_flags_d7: 0,
                        priority: 0,
                        frame: crate::gameplay::reference_frame::PublishedFrame {
                            pose: crate::gameplay::reference_frame::ReferenceFrame {
                                position: placement.position,
                                basis: placement.shape.basis,
                            },
                            ..crate::gameplay::reference_frame::ReferenceFrameCache::default()
                                .published()
                        },
                        timespace: 0,
                        verified: std::sync::atomic::AtomicU64::new(u64::MAX),
                    };
                    // Publish the allocation to its sole scene owner before any
                    // fallible factory callback, so cancellation can find it.
                    scene.entity_registry.entities.push(entity);
                    scene.entity_flags_d4.push(0);
                    let entity = &mut scene.entity_registry.entities[entity_index];
                    for (binding_index, binding) in scene
                        .water
                        .water_bindings
                        .iter()
                        .enumerate()
                        .filter(|(_, b)| b.entity_id == placement.binding.entity_id)
                    {
                        let declaration = scene.entity_registry.types.declaration(
                            factories[1],
                            binding_index,
                            binding.scheduling.clone(),
                        )?;
                        let handle = ComponentFactory {
                            declaration: &declaration,
                            pool: &mut scene.water.waters,
                            registry: &mut registry,
                            grow_one_at_a_time: false,
                        }
                        .create(
                            &mut entity.components,
                            declaration.scheduling.starts_on_spawn(),
                            |_, _, _| Ok(WaterComponent::default()),
                            |_, _, _| Ok(()),
                        )?
                        .ok_or("water component creation disabled during level load")?;
                        scene
                            .entity_registry
                            .declarations
                            .insert(handle.packed(), declaration);
                    }
                    for (_, _, scheduling) in wind_scheduling
                        .iter()
                        .filter(|(id, _, _)| id == &placement.binding.entity_id)
                    {
                        let declaration = scene.entity_registry.types.declaration(
                            factories[2],
                            index,
                            scheduling.clone(),
                        )?;
                        // Trigger dependency lookup only reads this common header.
                        let handle = ComponentFactory {
                            declaration: &declaration,
                            pool: &mut scene.winds,
                            registry: &mut registry,
                            grow_one_at_a_time: false,
                        }
                        .create(
                            &mut entity.components,
                            false,
                            |_, _, _| Ok(ComponentOwner::default()),
                            |_, _, _| Ok(()),
                        )?
                        .ok_or("wind reference creation disabled during level load")?;
                        scene
                            .entity_registry
                            .declarations
                            .insert(handle.packed(), declaration);
                    }
                    entity_indices.insert(placement.binding.entity_id.clone(), entity_index);
                }
                let entity = &mut scene.entity_registry.entities[entity_index];
                let declaration = scene.entity_registry.types.declaration(
                    factories[0],
                    index,
                    placement.binding.scheduling.clone(),
                )?;
                let handle = ComponentFactory {
                    declaration: &declaration,
                    pool: &mut scene.triggers,
                    registry: &mut registry,
                    grow_one_at_a_time: false,
                }
                .create(
                    &mut entity.components,
                    declaration.scheduling.starts_on_spawn(),
                    |_, _, _| TriggerComponent::new(&mut scene.physics_body_state.actors.bodies),
                    |_, _, _| Ok(()),
                )?
                .ok_or("trigger component creation disabled during level load")?;
                scene
                    .entity_registry
                    .declarations
                    .insert(handle.packed(), declaration);
            }
            // Audio components share the same entity headers, class metadata,
            // generation allocator and ordered lifecycle batch as physics owners.
            for index in 0..scene.audio_bindings.len() {
                let binding = &scene.audio_bindings[index];
                let entity_index = match entity_indices.get(&binding.entity_id).copied() {
                    Some(index) => index,
                    None => {
                        let definition = definitions
                            .get(binding.entity_id.as_str())
                            .ok_or("audio entity definition absent")?;
                        let class = definition
                            .fields
                            .iter()
                            .find_map(|(key, value)| {
                                if key != "class" {
                                    return None;
                                }
                                if let entities::Value::Atom(value) = value {
                                    Some(value.trim_matches('"'))
                                } else {
                                    None
                                }
                            })
                            .ok_or("audio entity class name absent")?;
                        let class = *names
                            .get(class.as_bytes())
                            .ok_or_else(|| format!("audio entity class unsupported: {class}"))?;
                        let index = scene.entity_registry.entities.len();
                        let shared = live.allocate_managed(
                            Arc::from(binding.entity_id.as_str()),
                            class,
                            None,
                            0,
                            constructor_tag,
                        )?;
                        scene.entity_registry.entities.push(PhysicsEntity {
                            retired: false,
                            external: false,
                            name: binding.entity_id.clone(),
                            shared,
                            components: EntityComponents::new(index),
                            class,
                            environment: volume_indices.get(binding.entity_id.as_str()).copied(),
                            flags: 0,
                            entity_flags: 0x001e_8008,
                            entity_flags_d7: 0,
                            priority: 0,
                            frame: crate::gameplay::reference_frame::PublishedFrame {
                                pose: binding.frame,
                                ..crate::gameplay::reference_frame::ReferenceFrameCache::default()
                                    .published()
                            },
                            timespace: 0,
                            verified: std::sync::atomic::AtomicU64::new(u64::MAX),
                        });
                        scene.entity_flags_d4.push(0);
                        entity_indices.insert(binding.entity_id.clone(), index);
                        index
                    }
                };
                let declaration = scene.entity_registry.types.declaration(
                    factories[4],
                    index,
                    binding.scheduling.clone(),
                )?;
                let handle = ComponentFactory {
                    declaration: &declaration,
                    pool: &mut scene.audios,
                    registry: &mut registry,
                    grow_one_at_a_time: false,
                }
                .create(
                    &mut scene.entity_registry.entities[entity_index].components,
                    declaration.scheduling.starts_on_spawn(),
                    |_, _, _| Ok(crate::gameplay::sound::component::AudioComponent::default()),
                    |_, _, _| Ok(()),
                )?
                .ok_or("audio component creation disabled during level load")?;
                scene
                    .entity_registry
                    .declarations
                    .insert(handle.packed(), declaration);
                scene.audio_handles.push(handle);
            }
            drop(query_world);
            scene.admit_placed_flash_components(
                catalog,
                document,
                live,
                &mut registry,
                constructor_tag,
            )?;
            if let Some(interactions) = interactions {
                scene.admit_interaction_components(
                    document,
                    interactions,
                    live,
                    &mut registry,
                    constructor_tag,
                )?;
                scene.prepare_document_rigids(
                    catalog,
                    document,
                    interactions,
                    models,
                    texts,
                    shape_sources,
                    &mut registry,
                    live,
                    constructor_tag,
                )?;
                scene.prepare_document_hierarchy(
                    document,
                    interactions,
                    models,
                    live,
                    &mut registry,
                    constructor_tag,
                    joint_frames,
                )?;
            }
            scene.admit_health_components(catalog, document, &mut registry)?;
            scene.prepare_contact_damage(catalog, document)?;
            scene.prepare_placed_sound_volumes(catalog, document, models)?;
            scene.prepare_placed_breakables(catalog, document, models)?;
            scene.prepare_placed_openables(catalog, document, models, live, &mut registry)?;
            scene.prepare_placed_whale_oil_tanks(catalog, document, models, live)?;
            if let Some(prepared) = level_bodies {
                scene.admit_level_bodies(
                    document,
                    prepared,
                    live,
                    &mut registry,
                    constructor_tag,
                )?;
            }
            //The source reference lookup can resolve every constructed map
            //header before shared component Initialize. Publish this existing
            //identity index before constraints resolve their actual endpoints;
            //initialized/Spawn callbacks retain their subsequent order.
            for (index, entity) in scene.entity_registry.entities.iter().enumerate() {
                if scene
                    .entity_registry
                    .shared_indices
                    .insert(entity.shared, index)
                    .is_some_and(|previous| previous != index)
                {
                    return Err("placed scene managed identity has multiple actual headers".into());
                }
            }
            scene.admit_flammables(catalog, document, live, &mut registry)?;
            scene.prepare_animated_collision(
                catalog,
                document,
                models,
                texts,
                live,
                &mut registry,
            )?;
            scene.admit_placed_constraints(
                catalog,
                document,
                models,
                constraint_admission,
                live,
                &mut registry,
            )?;
            // 8aa107/8aa152 finish the entity reflection/Spawn pass before the
            // later game-local shared component initialization/Start drain.
            for entity in &scene.entity_registry.entities {
                live.initialized(entity.shared)?;
                live.spawned(entity.shared)?;
                live.publish_spawn_tag(entity.shared, "MAIN")?;
            }
            registry.initialize_and_start(&mut interaction_components::Startup {
                world: None,
                scene: &mut scene,
                live,
                events: entity_events,
            })?;
            registry.drain_update_changes(&mut interaction_components::Startup {
                world: None,
                scene: &mut scene,
                live,
                events: entity_events,
            })?;
            if !scene.finish_constraint_admission(&mut registry, entity_events)? {
                return Err("placed constraint awaits actual endpoint body publication".into());
            }
            Ok(())
        })();
        // The registry owns the in-flight callback cursor even when startup
        // fails. Restore it before invoking the canonical release owner.
        scene.component_lifecycle.registry = Some(registry);
        let preparation = preparation
            .and_then(|()| scene.finish_point_queries())
            .and_then(|()| scene.capture_removal_components(catalog, document));
        if let Err(error) = preparation {
            return Err(
                match preparation::rollback(&mut scene, live, entity_events) {
                    Ok(()) => error,
                    Err(rollback) => {
                        format!("{error}; unpublished physics rollback incomplete: {rollback}")
                    }
                },
            );
        }
        Ok(scene)
    }

    /// Demand admission of actual componentless idEntity targets: objective
    /// markers and entity-qualified program variables share this base owner.
    /// Uses the same874c50/8a6180 identity and retirement roster as other
    /// admitted entity headers. Derived actors keep their real class owner;
    /// a reference to an unimplemented NPC/spawner never fabricates that actor.
    pub(super) fn admit_base_targets(
        &mut self,
        document: &entities::Document,
        requested: &hashbrown::HashSet<String>,
        live: &mut crate::gameplay::entity_lifetime::LiveEntities,
    ) -> Result<(), String> {
        let tag = self.entity_registry.types.intern_name(Some(b"MAIN"))?;
        let class = self
            .entity_registry
            .types
            .classes()
            .hierarchy()
            .registration_order()
            .iter()
            .copied()
            .find(|&index| {
                self.entity_registry
                    .types
                    .classes()
                    .metadata(index)
                    .is_some_and(|metadata| {
                        self.entity_registry
                            .types
                            .classes()
                            .name_text(metadata.name)
                            == Some(b"idEntity".as_slice())
                    })
            })
            .ok_or("base entity class metadata absent")?;
        let mut count = 0;
        for definition in document.definitions.iter().filter(|definition| {
            definition.kind == "entity" && requested.contains(&definition.id.to_ascii_lowercase())
        }) {
            if live.find(&definition.id).is_some() {
                continue;
            }
            let actual =
                definition
                    .fields
                    .iter()
                    .find_map(|(key, value)| match (key.as_str(), value) {
                        ("class", entities::Value::Atom(value)) => Some(value.trim_matches('"')),
                        _ => None,
                    });
            if actual != Some("idEntity") {
                continue;
            }
            let edit =
                crate::gameplay::options::decl::scope(&definition.fields, "edit").unwrap_or(&[]);
            if crate::gameplay::options::decl::scope(edit, "m_componentDecls").is_some_and(
                |fields| {
                    fields
                        .iter()
                        .any(|(key, _)| key.starts_with("item_add[") || key.starts_with("item["))
                },
            ) {
                continue;
            }
            let pose = entities::spawn_frame(definition)?;
            let index = self.entity_registry.entities.len();
            let shared =
                live.allocate_managed(Arc::from(definition.id.as_str()), class, None, 0, tag)?;
            self.entity_registry.entities.push(PhysicsEntity {
                retired: false,
                external: false,
                name: definition.id.clone(),
                shared,
                components: EntityComponents::new(index),
                class,
                environment: None,
                flags: 0,
                entity_flags: 0x001e_8008,
                entity_flags_d7: 0,
                priority: 0,
                frame: crate::gameplay::reference_frame::PublishedFrame {
                    pose,
                    ..crate::gameplay::reference_frame::ReferenceFrameCache::default().published()
                },
                timespace: 0,
                verified: std::sync::atomic::AtomicU64::new(u64::MAX),
            });
            self.entity_flags_d4.push(0);
            live.initialized(shared)?;
            live.spawned(shared)?;
            live.publish_spawn_tag(shared, "MAIN")?;
            self.entity_registry.shared_indices.insert(shared, index);
            count += 1;
        }
        eprintln!("BASE_ENTITY_DEMAND_LIFETIME admitted_base_entities={count}");
        Ok(())
    }

    fn water_component(&self, index: usize) -> Result<Option<ComponentHandle>, String> {
        let entity = self
            .entity_registry
            .entities
            .get(index)
            .ok_or("water query entity absent")?;
        entity
            .components
            .find_component(self.dependency_ranges[0], [0x20, 0], |handle| {
                Ok(
                    crate::gameplay::component_state::entity_lookup::ComponentLookupState {
                        flags: self
                            .water
                            .waters
                            .get(handle.slot)
                            .ok_or("water query component absent")?
                            .owner
                            .flags,
                        start_phases: Some(
                            self.entity_registry
                                .declarations
                                .get(&handle.packed())
                                .ok_or("water query declaration absent")?
                                .scheduling
                                .start_phases,
                        ),
                    },
                )
            })
    }

    /// 852ff0 / 8a7d30's Boolean projection for FX group eligibility.
    /// Any unstarted water component makes the native query return 0xff;
    /// the caller accepts only 1. Otherwise any started water contact admits
    /// the group. This Boolean result is independent of the distance sort.
    pub(super) fn water_at(&mut self, position: [f32; 3]) -> Result<bool, String> {
        let shared_world = self.physics_queries.world.clone();
        let world = shared_world
            .read()
            .map_err(|_| "level physics query owner is poisoned")?;
        let mut contacts = Vec::new();
        world.storage.point_query(
            &mut self.physics_queries.executor,
            &WorldPointRequest::water(position),
            |shape| {
                Ok(WorldQueryShape {
                    shapes: &world
                        .geometry
                        .shapes
                        .get(shape)
                        .and_then(Option::as_ref)
                        .ok_or("water query shape absent")?
                        .query_shapes,
                    materials: None,
                })
            },
            &mut contacts,
        )?;
        let mut found = false;
        for contact in contacts {
            let entity = crate::gameplay::collision_user_data::CollisionUserData::decode(
                contact.target.user_data,
            )?
            .entity(|handle| self.owner(handle).ok())?;
            if let Some(handle) = self.water_component(entity)? {
                let water = self
                    .water
                    .waters
                    .get(handle.slot)
                    .ok_or("water query component absent")?;
                if water.owner.flags & 0xc < 8 {
                    return Ok(false);
                }
                found = true;
            }
        }
        Ok(found)
    }

    pub(super) fn resolve_view(
        &mut self,
        view: &mut EnvironmentViewContacts,
        position: [f32; 3],
    ) -> Result<bool, String> {
        view.query
            .submit(&mut self.physics_queries.queries, true, true, position)
            .map_err(|e| e.to_string())?;
        let hierarchy = self.entity_registry.types.classes().hierarchy();
        let mut head_water_surface: Option<f32> = None;
        let mut head_water_is_ocean = false;
        let mut head_water_current = None;
        let shared_world = self.physics_queries.world.clone();
        let world = shared_world
            .read()
            .map_err(|_| "level physics query owner is poisoned")?;
        let completed = view.resolve(
            &world.storage,
            &mut self.physics_queries.executor,
            &mut self.physics_queries.queries,
            |shape| {
                Ok(WorldQueryShape {
                    shapes: &world
                        .geometry
                        .shapes
                        .get(shape)
                        .and_then(Option::as_ref)
                        .ok_or("environment shape absent")?
                        .query_shapes,
                    materials: None,
                })
            },
            |handle| {
                (handle.class_id == self.entity_registry.classes[0])
                    .then(|| self.triggers.get(handle.slot).map(|v| &v.owner))
                    .flatten()
            },
            |index| {
                let entity = self
                    .entity_registry
                    .entities
                    .get(index)
                    .ok_or("environment hit entity absent")?;
                let class = hierarchy.type_id(entity.class)?;
                let water = entity.components.find_component(
                    self.dependency_ranges[0],
                    [0x20, 0],
                    |h| {
                        Ok(
                            crate::gameplay::component_state::entity_lookup::ComponentLookupState {
                                flags: self
                                    .water
                                    .waters
                                    .get(h.slot)
                                    .ok_or("environment water component absent")?
                                    .owner
                                    .flags,
                                start_phases: Some(
                                    self.entity_registry
                                        .declarations
                                        .get(&h.packed())
                                        .ok_or("environment water declaration absent")?
                                        .scheduling
                                        .start_phases,
                                ),
                            },
                        )
                    },
                )?;
                if let Some(component) = water.and_then(|h| self.water.waters.get(h.slot)) {
                    if component.owner.flags & 0xc >= 8 {
                        let declaration = component
                            .owner
                            .declaration
                            .ok_or("head water declaration absent")?;
                        head_water_is_ocean |= self
                            .water
                            .water_declarations
                            .get(declaration)
                            .ok_or("head water declaration out of range")?
                            .is_ocean;
                        let height = 0.
                            - component
                                .plane()
                                .ok_or("head water component has no plane")?[3];
                        if head_water_surface.is_none_or(|prior| height > prior) {
                            head_water_surface = Some(height);
                            head_water_current = component
                                .flow_and_density()
                                .map(|value| [value[0], value[1], value[2]]);
                        }
                    }
                }
                Ok(ContactEntity {
                    trigger_derived: (self.trigger_range[0]..=self.trigger_range[1])
                        .contains(&class),
                    water_component_flags: water
                        .and_then(|h| self.water.waters.get(h.slot))
                        .map(|v| v.owner.flags),
                    environment: if (self.area_range[0]..=self.area_range[1]).contains(&class) {
                        entity.environment
                    } else {
                        None
                    },
                })
            },
        )?;
        view.head_water_surface = completed.then_some(head_water_surface).flatten();
        view.head_water_is_ocean = completed && head_water_is_ocean;
        view.head_water_current = if completed { head_water_current } else { None };
        Ok(completed)
    }

    fn reference_actor(
        &mut self,
        entity: usize,
        registry: &mut ComponentRegistry,
    ) -> Result<ComponentHandle, String> {
        if let Some(handle) = self.entity_registry.entities[entity]
            .components
            .reference_actor
        {
            return Ok(handle);
        }
        let declaration = self.entity_registry.types.declaration(
            self.entity_registry.factories[3],
            entity,
            DeclarationScheduling::reference_frame(0),
        )?;
        let bodies = &mut self.physics_body_state.actors.bodies;
        let free = &mut self.physics_body_state.free_rigid_movement;
        let handle = ComponentFactory {
            declaration: &declaration,
            pool: &mut self.physics_body_state.actors.actors,
            registry,
            grow_one_at_a_time: false,
        }
        .create(
            &mut self.entity_registry.entities[entity].components,
            false,
            |_, _, _| {
                // The inline default interface has the same lifetime as this
                // actor. Reuse only slots returned by acknowledged destruction.
                let body = ActorBody {
                    actor: None,
                    body_id: u32::MAX,
                };
                let embedded = if let Some(index) = free.pop() {
                    let slot = bodies
                        .get_mut(index)
                        .ok_or("free actor interface slot absent")?;
                    if slot.actor.is_some() || slot.body_id & 0x00ff_ffff != 0x00ff_ffff {
                        return Err("free actor interface is still attached".into());
                    }
                    *slot = body;
                    index
                } else {
                    let index = bodies.len();
                    bodies.push(body);
                    index
                };
                Ok(PhysicsActor::new(embedded))
            },
            |_, _, _| Err("reference actor requested immediate start before initialization".into()),
        )?
        .ok_or("reference actor creation disabled")?;
        self.entity_registry
            .declarations
            .insert(handle.packed(), declaration);
        self.entity_registry.entities[entity]
            .components
            .reference_actor = Some(handle);
        Ok(handle)
    }
}

impl ComponentLifecycleWorld for PhysicsScene {
    fn priority(&self, handle: ComponentHandle) -> Result<i32, String> {
        let index = self
            .entity_registry
            .classes
            .iter()
            .position(|c| *c == handle.class_id)
            .ok_or("physics component class absent")?;
        self.entity_registry
            .types
            .initialization_rank(self.entity_registry.factories[index])
    }
    fn owner(&self, handle: ComponentHandle) -> Result<&ComponentOwner, String> {
        let owner = if handle.class_id == self.entity_registry.classes[0] {
            self.triggers.get(handle.slot).map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[1] {
            self.water.waters.get(handle.slot).map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[2] {
            self.winds.get(handle.slot)
        } else if handle.class_id == self.entity_registry.classes[3] {
            self.physics_body_state
                .actors
                .actors
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[4] {
            self.audios.get(handle.slot).map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[59] {
            self.physics_body_state
                .constraints
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[58] {
            self.static_usables.get(handle.slot).map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[5] {
            self.usables.get(handle.slot).map(|v| &v.owner)
        } else if self.is_pickable_class(handle.class_id) {
            self.pickable(handle).map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[7] {
            self.loots.get(handle.slot).map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[8] {
            self.physics_body_state
                .rigid_bodies
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[9] {
            self.ai_crew.factions.get(handle.slot).map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[10] {
            self.persistent_world
                .health
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[11] {
            self.persistent_world
                .breakables
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[12] {
            self.physics_body_state
                .throwables
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[13] {
            self.projectiles.get(handle.slot).map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[14] {
            self.physics_body_state
                .level_bodies
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[62] {
            self.physics_body_state
                .animated_bodies
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[15] {
            self.physics_body_state
                .animations
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[16] {
            self.persistent_world
                .health_doors
                .get(handle.slot)
                .map(|v| &v.base.owner)
        } else if handle.class_id == self.entity_registry.classes[17] {
            self.persistent_world
                .sound_volumes
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[19] {
            self.grenades.get(handle.slot).map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[20] {
            self.ai_crew
                .ai_danger_zones
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[21] {
            self.ai_crew.statistics.get(handle.slot).map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[22] {
            self.ai_crew.timers.get(handle.slot).map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[48] {
            self.ai_crew.observables.get(handle.slot).map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[49] {
            self.ai_crew
                .attention_sources
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if self.is_smart_object_class(handle.class_id) {
            self.smart_object(handle).ok().map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[52] {
            self.persistent_world
                .flash_surfaces
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[53] {
            self.persistent_world
                .interactive_maps
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[54] {
            self.persistent_world
                .cooking_surfaces
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[55] {
            self.persistent_world
                .openables
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[56] {
            self.persistent_world
                .retargeters
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[57] {
            self.persistent_world
                .fx_components
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[60] {
            self.persistent_world
                .whale_oil_tanks
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if self.is_ai_startup_class(handle.class_id) {
            self.ai_startup_owner(handle)
        } else if self.is_crew_class(handle.class_id) {
            self.crew_owner(handle)
        } else if self.is_crew_collector_class(handle.class_id) {
            self.collector_owner(handle)
        } else if self.is_crew_module_class(handle.class_id) {
            self.module_owner(handle)
        } else if handle.class_id == self.entity_registry.classes[18] {
            self.persistent_world
                .damage_zones
                .get(handle.slot)
                .map(|v| &v.owner)
        } else if handle.class_id == self.entity_registry.classes[63] {
            self.persistent_world
                .flammables
                .get(handle.slot)
                .map(|v| &v.owner)
        } else {
            None
        };
        owner.ok_or_else(|| "physics component owner absent".into())
    }
    fn owner_mut(&mut self, handle: ComponentHandle) -> Result<&mut ComponentOwner, String> {
        let owner = if handle.class_id == self.entity_registry.classes[0] {
            self.triggers.get_mut(handle.slot).map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[1] {
            self.water.waters.get_mut(handle.slot).map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[2] {
            self.winds.get_mut(handle.slot)
        } else if handle.class_id == self.entity_registry.classes[3] {
            self.physics_body_state
                .actors
                .actors
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[4] {
            self.audios.get_mut(handle.slot).map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[59] {
            self.physics_body_state
                .constraints
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[58] {
            self.static_usables
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[5] {
            self.usables.get_mut(handle.slot).map(|v| &mut v.owner)
        } else if self.is_pickable_class(handle.class_id) {
            self.pickable_mut(handle).map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[7] {
            self.loots.get_mut(handle.slot).map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[8] {
            self.physics_body_state
                .rigid_bodies
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[9] {
            self.ai_crew
                .factions
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[10] {
            self.persistent_world
                .health
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[11] {
            self.persistent_world
                .breakables
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[12] {
            self.physics_body_state
                .throwables
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[13] {
            self.projectiles.get_mut(handle.slot).map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[14] {
            self.physics_body_state
                .level_bodies
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[62] {
            self.physics_body_state
                .animated_bodies
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[15] {
            self.physics_body_state
                .animations
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[16] {
            self.persistent_world
                .health_doors
                .get_mut(handle.slot)
                .map(|v| &mut v.base.owner)
        } else if handle.class_id == self.entity_registry.classes[17] {
            self.persistent_world
                .sound_volumes
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[19] {
            self.grenades.get_mut(handle.slot).map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[20] {
            self.ai_crew
                .ai_danger_zones
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[21] {
            self.ai_crew
                .statistics
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[22] {
            self.ai_crew
                .timers
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[48] {
            self.ai_crew
                .observables
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[49] {
            self.ai_crew
                .attention_sources
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if self.is_smart_object_class(handle.class_id) {
            self.smart_object_mut(handle).ok().map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[52] {
            self.persistent_world
                .flash_surfaces
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[53] {
            self.persistent_world
                .interactive_maps
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[54] {
            self.persistent_world
                .cooking_surfaces
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[55] {
            self.persistent_world
                .openables
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[56] {
            self.persistent_world
                .retargeters
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[57] {
            self.persistent_world
                .fx_components
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[60] {
            self.persistent_world
                .whale_oil_tanks
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if self.is_ai_startup_class(handle.class_id) {
            self.ai_startup_owner_mut(handle)
        } else if self.is_crew_class(handle.class_id) {
            self.crew_owner_mut(handle)
        } else if self.is_crew_collector_class(handle.class_id) {
            self.collector_owner_mut(handle)
        } else if self.is_crew_module_class(handle.class_id) {
            self.module_owner_mut(handle)
        } else if handle.class_id == self.entity_registry.classes[18] {
            self.persistent_world
                .damage_zones
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else if handle.class_id == self.entity_registry.classes[63] {
            self.persistent_world
                .flammables
                .get_mut(handle.slot)
                .map(|v| &mut v.owner)
        } else {
            None
        };
        owner.ok_or_else(|| "physics component owner absent".into())
    }
    fn initialize(
        &mut self,
        handle: ComponentHandle,
        registry: &mut ComponentRegistry,
    ) -> Result<(), String> {
        let entity = self
            .owner(handle)?
            .entity
            .ok_or("physics component entity absent")?;
        if handle.class_id == self.entity_registry.classes[0] {
            let placement = self
                .owner(handle)?
                .declaration
                .ok_or("trigger declaration absent")?;
            let (position, collision) = {
                let world = self
                    .physics_queries
                    .world
                    .read()
                    .map_err(|_| "level physics query owner is poisoned")?;
                let placement = world.geometry.placements[placement]
                    .as_ref()
                    .ok_or("trigger placement retired")?;
                (placement.position, placement.binding.collision)
            };
            let entity = &mut self.entity_registry.entities[entity];
            let mut level = startup::TriggerLevel {
                entity: &entity.components,
                index: placement,
                position,
                collision: &collision,
                material: self.trigger_material,
                ranges: self.dependency_ranges,
                declarations: &self.entity_registry.declarations,
                wind_class: self.entity_registry.classes[2],
                winds: &self.winds,
                flags: &mut entity.flags,
            };
            scene_publication_events!(self, registry, events);
            let mut query_owner = self
                .physics_queries
                .world
                .write()
                .map_err(|_| "level physics query owner is poisoned")?;
            let world = &mut *query_owner;
            crate::gameplay::trigger_body::initialization::physics::TriggerPhysicsInitialization {
                world: &mut world.storage,
                geometry: &mut world.geometry,
                events: &mut events,
                level: &mut level,
            }
            .initialize(handle)
        } else if self.is_pickable_class(handle.class_id) {
            let pool = if handle.class_id == self.entity_registry.classes[61] {
                &mut self.charm_pickables
            } else {
                &mut self.pickables
            };
            let target = &mut self.entity_registry.entities[entity];
            let pickable = pool
                .get_mut(handle.slot)
                .ok_or("Pickable component absent")?;
            pickable.initialize(&mut target.entity_flags, &mut target.entity_flags_d7);
            if pickable
                .definition
                .charm
                .as_ref()
                .is_some_and(|charm| charm.fixed())
            {
                self.charm_assignments.push(
                    crate::gameplay::pickable_component::CheckedComponent {
                        handle,
                        generation: pickable.owner.generation,
                    },
                );
            }
            Ok(())
        } else if handle.class_id == self.entity_registry.classes[3] {
            let pose = self.entity_registry.entities[entity].frame.pose;
            let actor = self
                .physics_body_state
                .actors
                .actors
                .get_mut(handle.slot)
                .ok_or("reference actor absent")?;
            actor.set_transform(pose, true);
            for requests in &mut actor.requests {
                requests.enabled = true;
            }
            actor.owner.mark_initialized();
            Ok(())
        } else if handle.class_id == self.entity_registry.classes[4] {
            // 140708960 initializes the default sound slot and common owner.
            self.owner_mut(handle)?.mark_initialized();
            Ok(())
        } else {
            // Water588300 and the common wind owner initialization transition.
            self.owner_mut(handle)?.mark_initialized();
            Ok(())
        }
    }
    fn start(
        &mut self,
        handle: ComponentHandle,
        registry: &mut ComponentRegistry,
    ) -> Result<(), String> {
        let entity_index = self
            .owner(handle)?
            .entity
            .ok_or("physics component entity absent")?;
        let scheduling = self
            .entity_registry
            .declarations
            .get(&handle.packed())
            .ok_or("physics component scheduling absent")?
            .scheduling
            .clone();
        if handle.class_id == self.entity_registry.classes[19] {
            //4911b0 sets the actual initial pause request before7e7670.
            let component = self
                .grenades
                .get_mut(handle.slot)
                .ok_or("Grenade Start payload absent")?;
            component
                .owner
                .request_update(u32::from(!component.armed()));
        }
        if self.is_health_class(handle.class_id) {
            self.entity_registry.entities[entity_index].entity_flags_d7 |= 2;
            let dead = self.entity_registry.entities[entity_index].entity_flags & 0x800 != 0;
            let component = self.health_payload_mut(handle)?;
            // 7181c0 preserves a previously dead owner's zero health when
            // the real component restarts; Start is not a resurrection.
            if component.owner.flags & (1 << 30) == 0 {
                component.current = if dead { 0.0 } else { component.maximum };
            }
        }
        if handle.class_id == self.entity_registry.classes[0] {
            let declaration = self
                .owner(handle)?
                .declaration
                .ok_or("trigger declaration absent")?;
            let keyframed = self
                .physics_queries
                .world
                .read()
                .map_err(|_| "level physics query owner is poisoned")?
                .geometry
                .placements[declaration]
                .as_ref()
                .ok_or("trigger placement retired")?
                .binding
                .collision
                .keyframed;
            let actor = if keyframed {
                Some(self.reference_actor(entity_index, registry)?)
            } else {
                None
            };
            scene_publication_events!(self, registry, events);
            let mut query_owner = self
                .physics_queries
                .world
                .write()
                .map_err(|_| "level physics query owner is poisoned")?;
            let world = &mut *query_owner;
            crate::gameplay::trigger_body::startup::start_trigger(
                &mut world.storage,
                &mut world.geometry,
                &mut events,
                handle,
                &scheduling,
                self.entity_registry.entities[entity_index].priority,
                keyframed,
                |components, reference| {
                    let actor = actor.ok_or("keyframed trigger reference actor absent")?;
                    let body = components.trigger(reference)?.movement_body;
                    components.actors.attach_body(actor.slot as usize,body,0,|_,_|Err("reference actor queued motion before level initialization completed".into()))
                },
            )
        } else if handle.class_id == self.entity_registry.classes[1] {
            let binding = self
                .owner(handle)?
                .declaration
                .ok_or("water declaration absent")?;
            // All material declarations were resolved against this same owner
            // before lifecycle publication; no graphics material is substituted.
            let trigger_range = self.dependency_ranges_for_trigger()?;
            let declaration = &self.water.water_declarations[binding];
            let mut notify_contacts = false;
            let result = {
                let mut level = startup::WaterLevel {
                    entity: &self.entity_registry.entities[entity_index].components,
                    trigger_range,
                    declarations: &self.entity_registry.declarations,
                    scheduling: &scheduling,
                    priority: self.entity_registry.entities[entity_index].priority,
                    notify_contacts: &mut notify_contacts,
                };
                scene_publication_events!(self, registry, events);
                let mut query_owner = self
                    .physics_queries
                    .world
                    .write()
                    .map_err(|_| "level physics query owner is poisoned")?;
                let world = &mut *query_owner;
                crate::gameplay::water_component::startup::physics::WaterPhysicsStartup {
                    world: &mut world.storage,
                    geometry: &mut world.geometry,
                    events: &mut events,
                    level: &mut level,
                }
                .start(handle, declaration)
            };
            result?;
            if notify_contacts {
                self.notify_water_contacts(handle, false)?;
            }
            Ok(())
        } else if handle.class_id == self.entity_registry.classes[4] {
            let audio = self
                .audios
                .get(handle.slot)
                .ok_or("audio component absent")?;
            let startup = if let Some(binding) = &audio.runtime_definition {
                binding.startup()
            } else {
                let declaration = audio.owner.declaration.ok_or("audio declaration absent")?;
                self.audio_bindings
                    .get(declaration)
                    .ok_or("audio startup binding absent")?
                    .startup()
            };
            let priority = self.entity_registry.entities[entity_index].priority;
            let audio = self
                .audios
                .get_mut(handle.slot)
                .ok_or("audio component absent")?;
            // 140708fc0 clears the special update counter before base admission.
            if audio.owner.flags & (1 << 30) != 0 {
                audio.owner.flags &= 0xf800003f;
            }
            let scheduled = crate::gameplay::component_state::prepare_admission(
                &mut audio.owner.flags,
                u8::from(scheduling.priority < 8),
                scheduling.priority,
                priority,
            );
            audio.startup = startup;
            audio.started = true;
            if scheduled {
                self.audios.schedule(handle.slot)?;
            }
            Ok(())
        } else {
            let priority = self.entity_registry.entities[entity_index].priority;
            if handle.class_id == self.entity_registry.classes[61] {
                let pickable = self
                    .charm_pickables
                    .get(handle.slot)
                    .ok_or("Bone charm Start payload absent")?;
                if pickable.charm.is_none()
                    && pickable
                        .definition
                        .charm
                        .as_ref()
                        .is_some_and(|charm| !charm.fixed())
                {
                    self.charm_assignments.push(
                        crate::gameplay::pickable_component::CheckedComponent {
                            handle,
                            generation: pickable.owner.generation,
                        },
                    );
                }
            }
            let scheduled = crate::gameplay::component_state::prepare_admission(
                &mut self.owner_mut(handle)?.flags,
                u8::from(scheduling.priority < 8),
                scheduling.priority,
                priority,
            );
            if scheduled {
                if handle.class_id == self.entity_registry.classes[2] {
                    self.winds.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[3] {
                    self.physics_body_state
                        .actors
                        .actors
                        .schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[59] {
                    self.physics_body_state.constraints.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[58] {
                    self.static_usables.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[5] {
                    self.usables.schedule(handle.slot)?;
                } else if self.is_pickable_class(handle.class_id) {
                    self.pickable_pool_mut(handle.class_id)
                        .schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[7] {
                    self.loots.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[8] {
                    self.physics_body_state.rigid_bodies.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[9] {
                    self.ai_crew.factions.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[10] {
                    self.persistent_world.health.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[11] {
                    self.persistent_world.breakables.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[13] {
                    self.projectiles.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[14] {
                    self.physics_body_state.level_bodies.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[62] {
                    self.physics_body_state
                        .animated_bodies
                        .schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[15] {
                    self.physics_body_state.animations.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[16] {
                    self.persistent_world.health_doors.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[17] {
                    self.persistent_world.sound_volumes.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[19] {
                    self.grenades.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[20] {
                    self.ai_crew.ai_danger_zones.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[21] {
                    self.ai_crew.statistics.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[22] {
                    self.ai_crew.timers.schedule(handle.slot)?;
                } else if self.is_ai_startup_class(handle.class_id) {
                    self.schedule_ai_startup(handle)?;
                } else if self.is_crew_class(handle.class_id) {
                    self.schedule_crew(handle)?;
                } else if self.is_crew_collector_class(handle.class_id) {
                    self.schedule_crew_collector(handle)?;
                } else if self.is_crew_module_class(handle.class_id) {
                    self.schedule_crew_module(handle)?;
                } else if handle.class_id == self.entity_registry.classes[48] {
                    self.ai_crew.observables.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[49] {
                    self.ai_crew.attention_sources.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[50] {
                    self.ai_crew.investigate_spots.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[51] {
                    self.ai_crew.dynamic_search_spots.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[52] {
                    self.persistent_world.flash_surfaces.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[53] {
                    self.persistent_world
                        .interactive_maps
                        .schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[54] {
                    self.persistent_world
                        .cooking_surfaces
                        .schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[55] {
                    self.persistent_world.openables.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[56] {
                    self.persistent_world.retargeters.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[57] {
                    self.persistent_world.fx_components.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[60] {
                    self.persistent_world
                        .whale_oil_tanks
                        .schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[18] {
                    self.persistent_world.damage_zones.schedule(handle.slot)?;
                } else if handle.class_id == self.entity_registry.classes[63] {
                    self.persistent_world.flammables.schedule(handle.slot)?;
                } else {
                    return Err("scheduled physics component class is unsupported".into());
                }
            }
            Ok(())
        }
    }
    fn stop_queued(&mut self, _: ComponentHandle, _: &mut ComponentRegistry) -> Result<(), String> {
        // These level-load trigger/water callbacks are the audited0998b0 no-op.
        Ok(())
    }
    fn initialization_failed(
        &mut self,
        handle: ComponentHandle,
        registry: &mut ComponentRegistry,
    ) -> Result<(), String> {
        if self.release_missing_shape_component(handle, registry)? {
            return Ok(());
        }
        Err(format!(
            "level physics component initialization failed: {handle:?}"
        ))
    }
}

impl PhysicsScene {
    fn dependency_ranges_for_trigger(&self) -> Result<[i32; 2], String> {
        self.entity_registry.types.classes().hierarchy().type_range(
            self.entity_registry
                .types
                .factory(self.entity_registry.factories[0])?
                .class,
        )
    }
}

pub(super) struct AiCrewState {
    ai_danger_zones: ComponentPool<crate::gameplay::ai_world::DangerComponent>,
    statistics: ComponentPool<crate::gameplay::ai_world::managers::Statistics>,
    timers: ComponentPool<crate::gameplay::ai_world::managers::Timers>,
    ai_cues: ComponentPool<crate::gameplay::ai_world::startup_managers::Cues>,
    ai_crews: ComponentPool<crate::gameplay::ai_world::startup_managers::CrewDispatch>,
    ai_dsm: ComponentPool<crate::gameplay::ai_world::startup_managers::Dsm>,
    ai_flee: ComponentPool<crate::gameplay::ai_world::startup_managers::Flee>,
    ai_coordination: ComponentPool<crate::gameplay::ai_world::startup_managers::Coordination>,
    ai_vision: ComponentPool<crate::gameplay::ai_world::startup_managers::Vision>,
    crew_cores: ComponentPool<crate::gameplay::ai_world::crew::Core>,
    crew_knowledge: ComponentPool<crate::gameplay::ai_world::crew::Knowledge>,
    crew_coordination: ComponentPool<crate::gameplay::ai_world::crew::Coordination>,
    crew_decisions: ComponentPool<crate::gameplay::ai_world::crew::Decision>,
    ai_crew_area: ComponentPool<crate::gameplay::ai_world::crew_collectors::Component>,
    ai_crew_combat: ComponentPool<crate::gameplay::ai_world::crew_collectors::Component>,
    ai_crew_notification: ComponentPool<crate::gameplay::ai_world::crew_collectors::Component>,
    ai_crew_search: ComponentPool<crate::gameplay::ai_world::crew_collectors::Component>,
    ai_crew_herd: ComponentPool<crate::gameplay::ai_world::crew_collectors::Component>,
    crew_chase: ComponentPool<crate::gameplay::ai_world::crew_modules::Component>,
    crew_melee: ComponentPool<crate::gameplay::ai_world::crew_modules::Component>,
    crew_search_module: ComponentPool<crate::gameplay::ai_world::crew_modules::Component>,
    crew_link: ComponentPool<crate::gameplay::ai_world::crew_modules::Component>,
    crew_ranged: ComponentPool<crate::gameplay::ai_world::crew_modules::Component>,
    crew_fake: ComponentPool<crate::gameplay::ai_world::crew_modules::Component>,
    crew_flank: ComponentPool<crate::gameplay::ai_world::crew_modules::Component>,
    crew_hideout: ComponentPool<crate::gameplay::ai_world::crew_modules::Component>,
    crew_tether: ComponentPool<crate::gameplay::ai_world::crew_modules::Component>,
    crew_alarm: ComponentPool<crate::gameplay::ai_world::crew_modules::Component>,
    observables: ComponentPool<crate::gameplay::ai_cues::Observable>,
    attention_sources: ComponentPool<crate::gameplay::ai_cues::AttentionSource>,
    investigate_spots: ComponentPool<crate::gameplay::ai_smart_objects::Component>,
    dynamic_search_spots: ComponentPool<crate::gameplay::ai_smart_objects::Component>,
    cue_actions: std::collections::VecDeque<ai_cue_events::Action>,
    cue_update_marker: Option<i32>,
    ai_stage_frame: Option<(i32, u8)>,
    factions: ComponentPool<super::faction_component::FactionComponent>,
    faction_session: crate::gameplay::faction_registry::SessionFactionRegistry,
    faction_manager: Option<crate::gameplay::faction_registry::ActiveFactionManager>,
}

pub(super) struct WaterState {
    contacts: crate::gameplay::water_contacts::WaterContactManager,
    water_bindings: Vec<entities::water::WaterBinding>,
    water_declarations: Vec<crate::gameplay::water_component::startup::WaterDeclaration>,
    waters: ComponentPool<WaterComponent>,
    water_notifications:
        std::collections::VecDeque<(crate::gameplay::entity_lifetime::EntityId, bool)>,
    water_simulation: water_simulation::WaterSimulation,
    water_impacts: std::collections::VecDeque<water_simulation::WaterImpact>,
}
