//! Actual arkCpntBreakable pool payload and checked numeric event callbacks.
//! The central runtime entity factory owns spawned chunks, bodies and models.
use super::*;
use crate::{
    assets::breakable::Definition,
    gameplay::{
        breakable::{Effect, Health, Message, Runtime},
        component_state::ComponentInstance,
        entity_events::{EntityEvents, Event, Listener, Payload},
        entity_lifetime::{EntityId, LiveEntities, Stage},
        pickable_component::CheckedComponent,
    },
};

/// Host admission index for the SAME canonical component journals. Native
/// 7ed000 performs these operations synchronously; the host journal preserves
/// its existing entity/component dispatch order without idle scene scans.
#[derive(Default)]
pub(super) struct PendingJournals {
    entities: std::collections::BTreeMap<usize, std::collections::BTreeMap<u64, u32>>,
}
impl PendingJournals {
    fn refresh(&mut self, entity: usize, handle: ComponentHandle, generation: u32, pending: bool) {
        if pending {
            self.entities
                .entry(entity)
                .or_default()
                .insert(handle.packed(), generation);
        } else if let Some(components) = self.entities.get_mut(&entity) {
            if components.get(&handle.packed()) == Some(&generation) {
                components.remove(&handle.packed());
            }
            if components.is_empty() {
                self.entities.remove(&entity);
            }
        }
    }
    /// Final typed pool release also covers rollback before Start. Remove only
    /// this exact generation; a recycled handle can never clear a new journal.
    pub(super) fn forget(&mut self, handle: ComponentHandle, generation: u32) {
        self.entities.retain(|_, components| {
            if components.get(&handle.packed()) == Some(&generation) {
                components.remove(&handle.packed());
            }
            !components.is_empty()
        });
    }
}

pub(super) struct BreakableComponent {
    pub owner: ComponentOwner,
    pub runtime: Runtime,
    pub health: Option<CheckedComponent>,
    pub rigid: Option<CheckedComponent>,
    pub sound_volume: Option<CheckedComponent>,
    listeners: bool,
}
impl BreakableComponent {
    pub(super) fn new(definition: Arc<Definition>) -> Self {
        Self {
            owner: Default::default(),
            runtime: Runtime::new(definition),
            health: None,
            rigid: None,
            sound_volume: None,
            listeners: false,
        }
    }
}
impl ComponentInstance for BreakableComponent {
    fn owner(&self) -> &ComponentOwner {
        &self.owner
    }
    fn owner_mut(&mut self) -> &mut ComponentOwner {
        &mut self.owner
    }
}
impl PhysicsScene {
    /// Read the completed solver pose before StopRigid unpublishes the body.
    /// The published entity frame is one phase behind the solver for dynamic
    /// breakable children, so using it during a turnbuckle release teleports
    /// the speaker back to its authored pose and loses its accumulated roll.
    fn live_dynamic_breakable_frame(
        &self,
        index: usize,
    ) -> Option<(
        crate::gameplay::reference_frame::ReferenceFrame,
        [[f32; 3]; 2],
    )> {
        let body_id = self
            .document_rigid(index)
            .ok()?
            .and_then(|handle| self.rigid_component(handle).ok())?
            .body()?;
        let world = self.physics_queries.world.read().ok()?;
        let body = world.storage.bodies.get(body_id)?;
        if body.flags & 1 != 0 {
            return None;
        }
        let motion = world.storage.motions.get(body.motion_id)?;
        let pose = crate::gameplay::reference_frame::ReferenceFrame {
            position: body.transform[3][..3].try_into().ok()?,
            basis: std::array::from_fn(|axis| body.transform[axis][..3].try_into().unwrap()),
        };
        let velocities = crate::gameplay::physics_actor::body_frame::body_origin_velocities(
            pose.position,
            motion.pose.center[..3].try_into().ok()?,
            motion.linear_velocity[..3].try_into().ok()?,
            motion.world_angular_velocity()[..3].try_into().ok()?,
        );
        Some((pose, velocities))
    }

    pub(in crate::app) fn has_breakable_dynamic_snapshot(&self, id: EntityId) -> bool {
        self.entity_registry
            .shared_indices
            .get(&id)
            .is_some_and(|index| self.breakable_dynamic_snapshots.contains_key(index))
    }

    /// Cache every dynamic descendant while its solver body still exists.
    /// The owner's StopRigid callback withdraws the shared motion before
    /// ReleaseChunk visits children one by one, and speaker debris can be
    /// nested below an intermediate breakable child.
    pub(in crate::app) fn snapshot_breakable_dynamic_frames(
        &mut self,
        live: &LiveEntities,
        owner: EntityId,
    ) -> Result<(), String> {
        let mut ids = vec![owner];
        let mut at = 0;
        while at < ids.len() {
            let children = live.children(ids[at])?.to_vec();
            ids.extend(children);
            at += 1;
        }
        for id in ids {
            let Some(&index) = self.entity_registry.shared_indices.get(&id) else {
                continue;
            };
            if self.breakable_dynamic_snapshots.contains_key(&index) {
                continue;
            }
            if let Some((pose, velocities)) = self.live_dynamic_breakable_frame(index) {
                // A live dynamic body is the canonical owner for this entity.
                // Keep the first transition pose until ReleaseChunk consumes
                // it; later destruction stages must not reseed the child from
                // an authored or parent transform.
                self.entity_registry.entities[index].frame.pose = pose;
                self.entity_registry.entities[index].frame.velocities = velocities;
                self.breakable_dynamic_snapshots
                    .insert(index, (pose, velocities));
            }
        }
        Ok(())
    }

    /// Scope-local diagnostics borrow only this actor's real component slots;
    /// no scene sweep, mutable runtime access or resource acquisition.
    pub(in crate::app) fn visit_breakable_progress(
        &self,
        id: EntityId,
        mut visit: impl FnMut(CheckedComponent, usize, &Arc<Definition>),
    ) -> Result<(), String> {
        let Some(&index) = self.entity_registry.shared_indices.get(&id) else {
            return Ok(());
        };
        let entity = self
            .entity_registry
            .entities
            .get(index)
            .ok_or("Breakable diagnostic entity absent")?;
        if entity.shared != id {
            return Err("Breakable diagnostic entity generation stale".into());
        }
        for &packed in entity.components.entries.values() {
            let handle = ComponentHandle::from_packed(packed)?;
            if handle.class_id != self.entity_registry.classes[11] {
                continue;
            }
            let component = self
                .persistent_world
                .breakables
                .get(handle.slot)
                .ok_or("Breakable diagnostic payload absent")?;
            if component.owner.entity != Some(index) {
                return Err("Breakable diagnostic component owner stale".into());
            }
            visit(
                CheckedComponent {
                    handle,
                    generation: component.owner.generation,
                },
                component.runtime.current_step,
                &component.runtime.definition,
            );
        }
        Ok(())
    }

    fn refresh_breakable_journal(&mut self, handle: ComponentHandle) -> Result<(), String> {
        let component = self
            .persistent_world
            .breakables
            .get(handle.slot)
            .ok_or("Breakable journal owner absent")?;
        let entity = component
            .owner
            .entity
            .ok_or("Breakable journal owner unlinked")?;
        self.persistent_world.pending_breakable_journals.refresh(
            entity,
            handle,
            component.owner.generation,
            component.runtime.pending().is_some(),
        );
        Ok(())
    }

    ///On-demand F8 observation. No per-frame history or resource retention.
    pub(in crate::app) fn write_breakable_diagnostics(&self, eye: [f32; 3], report: &mut String) {
        use std::fmt::Write;
        let mut rows = Vec::new();
        for entity in &self.entity_registry.entities {
            for &packed in entity.components.entries.values() {
                let Ok(handle) = ComponentHandle::from_packed(packed) else {
                    continue;
                };
                if handle.class_id != self.entity_registry.classes[11] {
                    continue;
                }
                let Some(component) = self.persistent_world.breakables.get(handle.slot) else {
                    continue;
                };
                let distance = entity
                    .frame
                    .pose
                    .position
                    .iter()
                    .zip(eye)
                    .map(|(a, b)| (a - b) * (a - b))
                    .sum::<f32>();
                rows.push((
                    component.runtime.pending().is_none(),
                    distance,
                    entity,
                    handle,
                    component,
                ));
            }
        }
        rows.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
        let _ = writeln!(
            report,
            "\nBreakable current owners={} (nearest/pending first, at most32):",
            rows.len()
        );
        for (_, distance, entity, handle, component) in rows.into_iter().take(32) {
            let runtime = &component.runtime;
            let health=component.health.map(|checked| {
                self.health_payload(checked.handle).map(|health|format!("handle={:?} expected_generation={} actual_generation={} flags={:#x} current={}/{} infinite={}",
                    checked.handle,checked.generation,health.owner.generation,health.owner.flags,health.current,health.maximum,health.receiver.infinite_health))
                    .unwrap_or_else(|error|format!("error={error}"))
            });
            let _=writeln!(report,"  name={} entity={:?} position={:?} distance={} retired={} handle={:?} generation={} flags={:#x} health={health:?} initialized={} started={} stopped={} step={}/{} thrown={} broken={} retained_chunks={} pending={:?}",
                entity.name,entity.shared,entity.frame.pose.position,distance.sqrt(),entity.retired,handle,component.owner.generation,component.owner.flags,
                runtime.initialized,runtime.started,runtime.stopped(),runtime.current_step,runtime.definition.steps.len(),runtime.thrown,runtime.broken,runtime.retained_chunks().count(),runtime.pending());
            let _ = writeln!(
                report,
                "    authored_fx={:?}",
                runtime.definition.fx_paths().collect::<Vec<_>>()
            );
        }
    }

    /// Used by the SAME actor factory for actual runtime chunk/projectile props.
    pub(super) fn admit_breakable(
        &mut self,
        index: usize,
        definition: Arc<Definition>,
        scheduling: DeclarationScheduling,
        source: usize,
        registry: &mut ComponentRegistry,
    ) -> Result<ComponentHandle, String> {
        let declaration = self.entity_registry.types.declaration(
            self.entity_registry.factories[11],
            source,
            scheduling,
        )?;
        let handle = ComponentFactory {
            declaration: &declaration,
            pool: &mut self.persistent_world.breakables,
            registry,
            grow_one_at_a_time: false,
        }
        .create(
            &mut self
                .entity_registry
                .entities
                .get_mut(index)
                .ok_or("breakable actor absent")?
                .components,
            declaration.scheduling.starts_on_spawn(),
            |_, _, _| Ok(BreakableComponent::new(definition)),
            |_, _, _| Ok(()),
        )?
        .ok_or("breakable component creation disabled")?;
        self.entity_registry
            .declarations
            .insert(handle.packed(), declaration);
        Ok(handle)
    }
    pub(in crate::app) fn breakable_component(
        &self,
        live: &LiveEntities,
        id: EntityId,
    ) -> Result<Option<ComponentHandle>, String> {
        if live.stage(id) != Some(Stage::Spawned) {
            return Ok(None);
        }
        let Some(&index) = self.entity_registry.shared_indices.get(&id) else {
            return Ok(None);
        };
        self.entity_registry.entities[index]
            .components
            //4c7c50's predictive breakability query uses877720 mode2:
            //141c70e88[2] = {0x28,0}; Start's Health query is mode1 below.
            .find_component([self.entity_registry.classes[11]; 2], [0x28, 0], |handle| {
                Ok(
                    crate::gameplay::component_state::entity_lookup::ComponentLookupState {
                        flags: self.owner(handle)?.flags,
                        start_phases: self
                            .entity_registry
                            .declarations
                            .get(&handle.packed())
                            .map(|decl| decl.scheduling.start_phases),
                    },
                )
            })
    }
    ///7ed430 constructs every non-null authored actor before Start. The
    /// central factory installs each generation with install_breakable_chunk.
    pub(super) fn initialize_breakable(&mut self, handle: ComponentHandle) -> Result<(), String> {
        let component = self
            .persistent_world
            .breakables
            .get_mut(handle.slot)
            .ok_or("breakable initialization slot absent")?;
        component.runtime.finish_initialize()?;
        component.owner.mark_initialized();
        Ok(())
    }
    pub(in crate::app) fn install_breakable_chunk(
        &mut self,
        handle: ComponentHandle,
        generation: u32,
        step: usize,
        chunk: usize,
        entity: EntityId,
    ) -> Result<(), String> {
        let component = self
            .persistent_world
            .breakables
            .get_mut(handle.slot)
            .ok_or("breakable chunk owner absent")?;
        if handle.class_id != self.entity_registry.classes[11]
            || component.owner.generation != generation
        {
            return Err("breakable chunk owner generation stale".into());
        }
        component.runtime.install_chunk(step, chunk, entity)
    }
    pub(super) fn start_breakable(
        &mut self,
        handle: ComponentHandle,
        events: &mut EntityEvents,
    ) -> Result<(), String> {
        let index = self
            .owner(handle)?
            .entity
            .ok_or("breakable Start owner absent")?;
        let lookup = |handle| -> Result<_, String> {
            Ok(
                crate::gameplay::component_state::entity_lookup::ComponentLookupState {
                    flags: self.owner(handle)?.flags,
                    start_phases: self
                        .entity_registry
                        .declarations
                        .get(&handle.packed())
                        .map(|decl| decl.scheduling.start_phases),
                },
            )
        };
        let health = self.entity_registry.entities[index]
            .components
            //7ed9f0 explicitly asks877720 mode1 for its Health dependency.
            .find_component(self.health_class_range()?, [0x20, 0], lookup)?
            .ok_or("Breakable requires an actual started Health component (7ee8d0)")?;
        let health_owner = self.owner(health)?;
        if health_owner.flags & 0xc < 8 {
            return Err("Breakable Health dependency is not started".into());
        }
        let checked_health = CheckedComponent {
            handle: health,
            generation: health_owner.generation,
        };
        let rigid = self.entity_registry.entities[index]
            .components
            .find_component(self.rigid_class_range()?, [0, 0], lookup)?
            .map(|handle| -> Result<CheckedComponent, String> {
                Ok(CheckedComponent {
                    handle,
                    generation: self.owner(handle)?.generation,
                })
            })
            .transpose()?;
        let id = self.entity_registry.entities[index].shared;
        //7ed9f0 caches this actual mode1 reference through Stop. A later
        //phase change must not select a different same-class component.
        let sound_volume = self.entity_registry.entities[index]
            .components
            .find_component([self.entity_registry.classes[17]; 2], [0x20, 0], lookup)?
            .map(|handle| -> Result<CheckedComponent, String> {
                Ok(CheckedComponent {
                    handle,
                    generation: self.owner(handle)?.generation,
                })
            })
            .transpose()?;
        let component = self
            .persistent_world
            .breakables
            .get_mut(handle.slot)
            .ok_or("breakable Start slot absent")?;
        component.runtime.start()?;
        component.health = Some(checked_health);
        component.rigid = rigid;
        component.sound_volume = sound_volume;
        if !component.listeners {
            for handler in [0xa2, 0x1a6, 0xa5] {
                events.register(
                    handler,
                    Some(id),
                    Listener::Component {
                        owner: self.owner_id,
                        handle,
                        generation: component.owner.generation,
                        handler,
                    },
                );
            }
            component.listeners = true;
        }
        self.entity_registry.entities[index].entity_flags_d7 |= 8;
        if component.runtime.definition.allow_throw_hits {
            self.entity_registry.entities[index].entity_flags_d7 |= 0x10;
        }
        self.refresh_breakable_journal(handle)?;
        Ok(())
    }
    pub(super) fn stop_breakable(
        &mut self,
        handle: ComponentHandle,
        events: &mut EntityEvents,
    ) -> Result<(), String> {
        let index = self
            .owner(handle)?
            .entity
            .ok_or("breakable Stop owner absent")?;
        let id = self.entity_registry.entities[index].shared;
        let component = self
            .persistent_world
            .breakables
            .get_mut(handle.slot)
            .ok_or("breakable Stop slot absent")?;
        if component.listeners {
            for handler in [0xa2, 0x1a6, 0xa5] {
                events.unregister(
                    handler,
                    Some(id),
                    Listener::Component {
                        owner: self.owner_id,
                        handle,
                        generation: component.owner.generation,
                        handler,
                    },
                );
            }
            component.listeners = false;
        }
        component.health = None;
        component.rigid = None;
        component.sound_volume = None;
        component.runtime.stop();
        self.entity_registry.entities[index].entity_flags_d7 &= !0x18;
        // Stop preserves accepted commands until their ordinary ACKs drain.
        self.refresh_breakable_journal(handle)?;
        Ok(())
    }
    pub(super) fn breakable_message(
        &mut self,
        live: &LiveEntities,
        listener: Listener,
        event: &Event,
    ) -> Result<(), String> {
        let Listener::Component {
            owner,
            handle,
            generation,
            handler,
        } = listener
        else {
            return Err("breakable callback has no real component owner".into());
        };
        if owner != self.owner_id
            || handle.class_id != self.entity_registry.classes[11]
            || event.id != handler
        {
            return Err("breakable callback owner/handler mismatch".into());
        }
        let component = self
            .persistent_world
            .breakables
            .get(handle.slot)
            .ok_or("breakable callback slot absent")?;
        if component.owner.generation != generation || component.owner.flags & 0xc < 8 {
            return Err("breakable callback generation stopped or stale".into());
        }
        let index = component
            .owner
            .entity
            .ok_or("breakable callback unlinked")?;
        let id = self.entity_registry.entities[index].shared;
        if event.target != Some(id) || live.stage(id) != Some(Stage::Spawned) {
            return Err("breakable callback entity generation stale".into());
        }
        let checked = component
            .health
            .ok_or("breakable Health dependency absent")?;
        let health_owner = self.owner(checked.handle)?;
        if !self.is_health_class(checked.handle.class_id)
            || health_owner.generation != checked.generation
            || health_owner.entity != Some(index)
            || health_owner.flags & 0xc < 8
        {
            return Err("breakable checked Health dependency stale".into());
        }
        let health = self.health_payload(checked.handle)?;
        let state = Health {
            current: health.current,
            infinite: health.receiver.infinite_health,
        };
        let (message, params, request_update) = match (handler, &event.payload) {
            (0xa2, Payload::Damage { params, result }) => (
                Message::Damaged(*result),
                *params,
                result.health_damage > 0.,
            ),
            (0x1a6, Payload::DamageParameters(params)) => {
                (Message::DamageAfterDeath, *params, false)
            }
            (0xa5, Payload::Incapacitation { params, .. }) => {
                (Message::Incapacitated, *params, true)
            }
            _ => return Err("breakable callback lacks its actual typed damage payload".into()),
        };
        let result = self
            .persistent_world
            .breakables
            .get_mut(handle.slot)
            .ok_or("breakable callback disappeared")?
            .runtime
            .message(id, message, state, params);
        // Refresh even on failure: an accepted partial journal must remain
        // reachable. Never replace, clear or synthesize its actual commands.
        self.refresh_breakable_journal(handle)?;
        if result? {
            if let Some(trace) = self
                .throw_observation
                .as_mut()
                .filter(|trace| trace.target == id)
            {
                trace.shattered |= trace
                    .impact
                    .is_some_and(|(other, _, _)| params.inflictor == Some(other));
            }
        }
        if request_update {
            self.entity_flags_d4[index] |= 4;
        }
        Ok(())
    }
    ///7edfe0's raw amount gate, used by the immediate Throwable contact
    ///prediction. This deliberately does not run717800 or filter damage type.
    pub(in crate::app) fn breakable_would_break_amount(
        &self,
        live: &LiveEntities,
        id: EntityId,
        amount: f32,
        last_only: bool,
    ) -> Result<bool, String> {
        let Some(handle) = self.breakable_component(live, id)? else {
            return Ok(false);
        };
        let component = self
            .persistent_world
            .breakables
            .get(handle.slot)
            .ok_or("Breakable amount prediction absent")?;
        let checked = component
            .health
            .ok_or("Breakable amount Health reference absent")?;
        let health = self.health_payload(checked.handle)?;
        if !self.is_health_class(checked.handle.class_id)
            || health.owner.generation != checked.generation
            || health.owner.entity != component.owner.entity
            || health.owner.flags & 0xc < 8
        {
            return Err("Breakable amount Health reference stale".into());
        }
        Ok(component.runtime.should_break(
            Health {
                current: health.current,
                infinite: health.receiver.infinite_health,
            },
            amount,
            last_only,
        ))
    }
    /// Expose only a started actual component to Blink/throwable classification.
    pub(in crate::app) fn is_breakable(&self, live: &LiveEntities, id: EntityId) -> bool {
        self.breakable_component(live, id).ok().flatten().is_some()
    }
    pub(in crate::app) fn set_breakable_thrown(
        &mut self,
        live: &LiveEntities,
        id: EntityId,
        thrown: bool,
    ) -> Result<bool, String> {
        let Some(handle) = self.breakable_component(live, id)? else {
            return Ok(false);
        };
        //7edfa0 writes BD only for a nonzero thrown value.
        if thrown {
            self.set_whale_oil_tank_thrown(live, id, true)?;
        }
        self.persistent_world
            .breakables
            .get_mut(handle.slot)
            .ok_or("breakable thrown slot absent")?
            .runtime
            .set_thrown(thrown);
        Ok(true)
    }
    ///7ed9a0/7ecc90 needs this owner's accepted step journal finished before
    ///destruction. The host's global command dispatcher is not a prerequisite
    ///for retiring unrelated actors: inspect their canonical component list.
    pub(in crate::app) fn entity_has_pending_breakable_effect(&self, id: EntityId) -> bool {
        self.entity_registry
            .shared_indices
            .get(&id)
            .is_some_and(|&index| {
                self.entity_registry.entities[index]
                    .components
                    .entries
                    .values()
                    .iter()
                    .filter_map(|&packed| ComponentHandle::from_packed(packed).ok())
                    .filter(|handle| handle.class_id == self.entity_registry.classes[11])
                    .any(|handle| {
                        self.persistent_world
                            .breakables
                            .get(handle.slot)
                            .is_some_and(|component| component.runtime.pending().is_some())
                    })
            })
    }

    /// The exclusive host borrows this source command, then acknowledges it
    /// only after its canonical entity/model/physics/FX operation succeeds.
    pub(in crate::app) fn pending_breakable_effect(
        &self,
    ) -> Option<(ComponentHandle, u32, &Effect)> {
        self.pending_breakable_effect_indexed()
    }
    #[inline(never)]
    fn pending_breakable_effect_indexed(&self) -> Option<(ComponentHandle, u32, &Effect)> {
        self.persistent_world
            .pending_breakable_journals
            .entities
            .iter()
            .find_map(|(&index, pending)| {
                let entity = self.entity_registry.entities.get(index)?;
                // Actual list order is authoritative; numeric handle/slot order
                // is NOT a substitute for same-class source insertion ordering.
                entity
                    .components
                    .entries
                    .values()
                    .iter()
                    .find_map(|&packed| {
                        let generation = pending.get(&packed)?;
                        let handle = ComponentHandle::from_packed(packed).ok()?;
                        if handle.class_id != self.entity_registry.classes[11] {
                            return None;
                        }
                        let component = self.persistent_world.breakables.get(handle.slot)?;
                        if component.owner.entity != Some(index)
                            || component.owner.generation != *generation
                        {
                            return None;
                        }
                        Some((handle, *generation, component.runtime.pending()?))
                    })
            })
    }
    pub(in crate::app) fn acknowledge_breakable_effect(
        &mut self,
        handle: ComponentHandle,
        generation: u32,
    ) -> Result<(), String> {
        let component = self
            .persistent_world
            .breakables
            .get_mut(handle.slot)
            .ok_or("breakable effect owner absent")?;
        if component.owner.generation != generation {
            return Err("breakable effect owner generation changed".into());
        }
        let result = component.runtime.acknowledge();
        self.refresh_breakable_journal(handle)?;
        result
    }
    ///7ecc90 destroys only chunks still owned by the component array.
    pub(in crate::app) fn begin_breakable_retirement(
        &mut self,
        id: EntityId,
    ) -> Result<Vec<EntityId>, String> {
        let Some(&index) = self.entity_registry.shared_indices.get(&id) else {
            return Ok(Vec::new());
        };
        let handle = self.entity_registry.entities[index]
            .components
            .entries
            .values()
            .iter()
            .filter_map(|&packed| ComponentHandle::from_packed(packed).ok())
            .find(|handle| handle.class_id == self.entity_registry.classes[11]);
        let Some(handle) = handle else {
            return Ok(Vec::new());
        };
        let runtime = &mut self
            .persistent_world
            .breakables
            .get_mut(handle.slot)
            .ok_or("retiring Breakable payload absent")?
            .runtime;
        if runtime.pending().is_some() {
            return Err("Breakable source journal must drain before destructor".into());
        }
        runtime.begin_retirement();
        Ok(runtime.retained_chunks().collect())
    }
    pub(in crate::app) fn breakable_retirement_complete(
        &mut self,
        live: &LiveEntities,
        id: EntityId,
    ) -> Result<bool, String> {
        let Some(&index) = self.entity_registry.shared_indices.get(&id) else {
            return Ok(true);
        };
        let handle = self.entity_registry.entities[index]
            .components
            .entries
            .values()
            .iter()
            .filter_map(|&packed| ComponentHandle::from_packed(packed).ok())
            .find(|handle| handle.class_id == self.entity_registry.classes[11]);
        let Some(handle) = handle else {
            return Ok(true);
        };
        let runtime = &mut self
            .persistent_world
            .breakables
            .get_mut(handle.slot)
            .ok_or("retiring Breakable payload absent")?
            .runtime;
        let completed: Vec<_> = runtime
            .retained_chunks()
            .filter(|id| live.get(*id).is_none())
            .collect();
        for child in completed {
            runtime.retire_chunk(child)?;
        }
        Ok(runtime.stopped())
    }

    ///7ecc00's synchronous remove invocation transfers lifetime to GameLocal's
    ///ordinary queue before the component clears its retained pointer.
    pub(in crate::app) fn acknowledge_breakable_chunk_removal(
        &mut self,
        id: EntityId,
        child: EntityId,
    ) -> Result<(), String> {
        let index = *self
            .entity_registry
            .shared_indices
            .get(&id)
            .ok_or("Breakable destructor owner absent")?;
        let handle = self.entity_registry.entities[index]
            .components
            .entries
            .values()
            .iter()
            .filter_map(|&packed| ComponentHandle::from_packed(packed).ok())
            .find(|handle| handle.class_id == self.entity_registry.classes[11])
            .ok_or("Breakable destructor component absent")?;
        self.persistent_world
            .breakables
            .get_mut(handle.slot)
            .ok_or("Breakable destructor payload absent")?
            .runtime
            .retire_chunk(child)
    }

    pub(in crate::app) fn published_entity_frame(
        &self,
        live: &LiveEntities,
        id: EntityId,
    ) -> Result<crate::gameplay::reference_frame::PublishedFrame, String> {
        if live.get(id).is_none() {
            return Err("Breakable source entity generation stale".into());
        }
        let index = *self
            .entity_registry
            .shared_indices
            .get(&id)
            .ok_or("Breakable source actor absent")?;
        //7ee0e0/7ee610 copy entity+300/+30c/+33c/+348. Prediction and
        //binding caches remain with the reference actor's publication owner.
        Ok(self.entity_registry.entities[index].frame)
    }
    pub(in crate::app) fn breakable_hidden(
        &mut self,
        live: &LiveEntities,
        id: EntityId,
        hidden: bool,
    ) -> Result<(), String> {
        if live.get(id).is_none() {
            return Err("Breakable visibility entity generation stale".into());
        }
        let index = *self
            .entity_registry
            .shared_indices
            .get(&id)
            .ok_or("Breakable visibility actor absent")?;
        self.entity_registry.entities[index].entity_flags =
            (self.entity_registry.entities[index].entity_flags & !1) | u32::from(hidden);
        Ok(())
    }
    ///7e7c00 queues the real rigid component; its existing typed Stop callback
    ///owns body unpublication and listener teardown, not this effect producer.
    pub(in crate::app) fn breakable_stop_rigid(
        &mut self,
        live: &mut LiveEntities,
        events: &mut EntityEvents,
        id: EntityId,
    ) -> Result<(), String> {
        let Some(handle) = self.breakable_component(live, id)? else {
            return Err("Breakable owner component absent".into());
        };
        let Some(checked) = self
            .persistent_world
            .breakables
            .get(handle.slot)
            .ok_or("Breakable Stop payload absent")?
            .rigid
        else {
            return Ok(());
        };
        if self.owner(checked.handle)?.generation != checked.generation {
            return Err("Breakable rigid reference stale".into());
        }
        // StopRigid unpublishes the canonical body.  Snapshot the solver's
        // completed pose first so a following ReleaseChunk can resume the
        // speaker and its debris exactly where they were, including rotation.
        self.snapshot_breakable_dynamic_frames(live, id)?;
        let mut registry = self
            .component_lifecycle
            .registry
            .take()
            .ok_or("Breakable Stop registry absent")?;
        let result = registry.request_stop(
            checked.handle,
            &mut super::interaction_components::Startup {
                world: None,
                scene: self,
                live,
                events,
            },
        );
        self.component_lifecycle.registry = Some(registry);
        result
    }
    ///87c3d0/87c2a0/87c280 before87caa0: copy the actual owner pose and both
    ///velocities into the preconstructed chunk, preserving its authored scale.
    pub(in crate::app) fn breakable_release_chunk(
        &mut self,
        world: &mut bevy::prelude::World,
        live: &mut LiveEntities,
        events: &mut EntityEvents,
        _owner: EntityId,
        child: EntityId,
    ) -> Result<(), String> {
        let index = *self
            .entity_registry
            .shared_indices
            .get(&child)
            .ok_or("Breakable chunk actor absent")?;
        if live.get(child).is_none() {
            return Err("Breakable chunk generation stale".into());
        }
        // A released dynamic child already has its own simulated pose.  The
        // speaker attached to a turnbuckle is the visible case: replacing it
        // with the support's frame resets its accumulated rotation at the
        // instant the support breaks. Static authored chunks still inherit
        // the breakable owner's pose as before.
        let live_frame = self.live_dynamic_breakable_frame(index);
        // Keep the handoff journal through every fallible startup step.  A
        // retry after a partial ReleaseChunk must reuse the same solver pose;
        // consuming it before startup would make the retry fall back to the
        // authored/parent frame and teleport the chunk a second time.
        let snapshot = self.breakable_dynamic_snapshots.get(&index).copied();
        // The per-stage journal is the solver-authoritative handoff captured
        // before this child is detached. Native breakable release consumes
        // that transition pose; reading the detached body first can observe
        // the split body's reset/one-publication-behind transform and put a
        // staged speaker chunk back at its authored height. A live body is
        // only a fallback for a child that had no transition journal (for
        // example a dynamically spawned chunk released outside the bind
        // path).
        let authored_frame = self.entity_registry.entities[index].frame;
        let pose_source = if snapshot.is_some() {
            "stage_journal"
        } else {
            "detached_body"
        };
        let (frame, velocities) = snapshot
            .or(live_frame)
            // Static or not-yet-published chunks retain their own authored
            // world pose. Replacing that with the owner's pose is the
            // repeated upward teleport seen on staged speaker debris.
            .unwrap_or((authored_frame.pose, authored_frame.velocities));
        if crate::app::breakables::trace_handoff_enabled() {
            eprintln!(
                "ACTION_BREAKABLE_RELEASE_POSE child={child:?} source={pose_source} position={:?} velocities={velocities:?}",
                frame.position,
            );
        }
        self.entity_registry.entities[index].frame.pose = frame;
        self.entity_registry.entities[index].frame.velocities = velocities;
        if let Some(handle) = self.entity_registry.entities[index]
            .components
            .reference_actor
        {
            let actor = self
                .physics_body_state
                .actors
                .actors
                .get_mut(handle.slot)
                .ok_or("Breakable chunk reference actor absent")?;
            actor.set_transform(frame, false);
            actor.frame.published_velocities = velocities;
            actor.motion.velocities = velocities;
            actor.motion.dirty = [true; 2];
        }
        self.entity_flags_d4[index] |= 4;
        //The host can resume after a fallible real Start callback. Repeated
        //queue requests are idempotent in ComponentRegistry; clearing the
        //source disabled bit alone is not an acknowledgement of Start.
        self.entity_registry.entities[index].entity_flags &= !0x101;
        self.entity_registry.entities[index]
            .components
            .start_deferred = false;
        let requested_context = live.entity_context(child)?.requested;
        let handles: Vec<_> = self.entity_registry.entities[index]
            .components
            .entries
            .values()
            .iter()
            .map(|&packed| ComponentHandle::from_packed(packed))
            .collect::<Result<_, _>>()?;
        let mut registry = self
            .component_lifecycle
            .registry
            .take()
            .ok_or("Breakable release registry absent")?;
        let result = (|| {
            // A released child may already have a started rigid component.
            // In that case start_placed_rigid can legally return at its
            // existing publication step and leave the canonical PhysicsWorld
            // body at the pre-detach pose.  Publish through the real body
            // owner before draining startup so the next solver step cannot
            // overwrite the detached actor with that stale transform.
            self.publish_entity_pose_in_registry(index, frame, &mut registry)?;
            for handle in handles {
                let declaration = self
                    .entity_registry
                    .declarations
                    .get(&handle.packed())
                    .ok_or("Breakable chunk scheduling absent")?;
                if (declaration.scheduling.start_phases >> (requested_context & 31)) & 1 == 0 {
                    registry.request_stop(
                        handle,
                        &mut super::interaction_components::Startup {
                            world: None,
                            scene: self,
                            live,
                            events,
                        },
                    )?;
                } else if declaration.scheduling.starts_on_spawn()
                    && self.owner(handle)?.flags & 3 != 3
                {
                    registry.request_start(
                        self.owner_mut(handle)?,
                        handle.packed() as usize,
                        false,
                        |_, _| Ok(()),
                    )?;
                }
            }
            self.run_runtime_startup(world, live, events, &mut registry)
        })();
        self.component_lifecycle.registry = Some(registry);
        result?;
        if self.document_rigid(index)?.is_some() {
            self.publish_rigid_motion(live, child, frame, velocities[0], velocities[1])?;
        }
        // Keep the first detach pose until the child actor is actually
        // retired.  A staged breakable (the speaker/turnbuckle chain is the
        // concrete case) can emit several ReleaseChunk effects for the same
        // assembly.  Removing the journal here lets the next stage seed the
        // still-live child from its authored hierarchy pose, which is the
        // teleport/reset regression this journal is meant to prevent.
        Ok(())
    }
    ///7ee0e0 keeps the owner's existing parent/tag; it never binds a chunk
    ///to the owner itself, nor creates a binding when the owner is unbound.
    pub(in crate::app) fn breakable_keep_binding(
        &mut self,
        live: &mut LiveEntities,
        events: &mut EntityEvents,
        owner: EntityId,
        child: EntityId,
    ) -> Result<(), String> {
        let Some(parent) = live.parent(owner)? else {
            return Ok(());
        };
        let index = *self
            .entity_registry
            .shared_indices
            .get(&owner)
            .ok_or("Breakable binding owner absent")?;
        let handle = self.entity_registry.entities[index]
            .components
            .reference_actor
            .ok_or("Breakable bound reference actor absent")?;
        let actor = self
            .physics_body_state
            .actors
            .actors
            .get(handle.slot)
            .ok_or("Breakable bound actor absent")?;
        let placement = self
            .persistent_world
            .document_hierarchy
            .bindings
            .iter()
            .find(|binding| binding.child == index)
            .and_then(|binding| binding.parent_placement);
        let pose = super::throwable::BindingPose {
            joint: actor.binding.joint,
            offset: actor.binding.offset,
            orientation: actor.binding.orientation,
            parent_placement: placement,
            initial_pose: Some(self.entity_registry.entities[index].frame.pose), //738890 copies the existing owner's actual binding/frame.
        };
        self.bind_entity(live, child, parent, pose, events)
    }

    ///7ed000 invokes738890 through7ed9f0's actual cached mode1 component.
    ///The canonical acoustic world owns both live zone coefficients.
    pub(in crate::app) fn breakable_sound_occlusion(
        &mut self,
        id: EntityId,
        strength: f32,
        acoustic: Option<&mut crate::gameplay::sound::acoustic_world::AcousticWorld>,
    ) -> Result<(), String> {
        let index = *self
            .entity_registry
            .shared_indices
            .get(&id)
            .ok_or("Breakable sound owner absent")?;
        if self.entity_registry.entities[index].retired {
            return Err("Breakable sound owner retired".into());
        }
        let lookup = |handle| -> Result<_, String> {
            Ok(
                crate::gameplay::component_state::entity_lookup::ComponentLookupState {
                    flags: self.owner(handle)?.flags,
                    start_phases: self
                        .entity_registry
                        .declarations
                        .get(&handle.packed())
                        .map(|decl| decl.scheduling.start_phases),
                },
            )
        };
        let handle = self.entity_registry.entities[index]
            .components
            .find_component([self.entity_registry.classes[11]; 2], [0x20, 0], lookup)?
            .ok_or("Breakable sound callback has no actual Breakable owner")?;
        let Some(checked) = self
            .persistent_world
            .breakables
            .get(handle.slot)
            .ok_or("Breakable sound payload absent")?
            .sound_volume
        else {
            return Ok(());
        };
        if checked.handle.class_id != self.entity_registry.classes[17] {
            return Err("Breakable sound reference class differs".into());
        }
        let component = self
            .persistent_world
            .sound_volumes
            .get_mut(checked.handle.slot)
            .ok_or("Breakable SoundVolumeControl retired")?;
        if component.owner.generation != checked.generation || component.owner.entity != Some(index)
        {
            return Err("Breakable SoundVolumeControl reference generation stale".into());
        }
        let definition = component
            .definition
            .as_ref()
            .ok_or("Breakable SoundVolumeControl definition absent")?;
        let acoustic =
            acoustic.ok_or("Breakable SoundVolumeControl canonical acoustic world absent")?;
        if component
            .state
            .set_strength(definition, acoustic, strength, true)?
        {
            self.entity_flags_d4[index] |= 4;
        }
        Ok(())
    }

    pub(in crate::app) fn breakable_has_rigid(&self, id: EntityId) -> Result<bool, String> {
        let index = *self
            .entity_registry
            .shared_indices
            .get(&id)
            .ok_or("Breakable rigid entity absent")?;
        Ok(self.document_rigid(index)?.is_some())
    }
    ///7278e0 stores the actual culprit ID (including a stale non-null ID)
    ///and8778030's entity-local time.853220 enables provenance notification
    ///only when that stored ID equals the actual managed Player ID.
    pub(in crate::app) fn set_rigid_instigator(
        &mut self,
        live: &LiveEntities,
        id: EntityId,
        culprit: EntityId,
        entity_time: f64,
        entity_delta: f32,
    ) -> Result<(), String> {
        if live.get(id).is_none() {
            return Err("rigid instigator target generation stale".into());
        }
        let enabled = self
            .persistent_world
            .damage_player
            .is_some_and(|player| player.id == culprit);
        let index = *self
            .entity_registry
            .shared_indices
            .get(&id)
            .ok_or("Breakable instigator actor absent")?;
        let Some(handle) = self.document_rigid(index)? else {
            return Ok(());
        };
        {
            let component = self.rigid_component_mut(handle)?;
            component.instigator = Some(culprit);
            component.instigator_time = entity_time;
            component.instigator_clock_delta = entity_delta;
            if component.owner.flags & 3 <= 1 {
                component.instigator_pending_flags =
                    (component.instigator_pending_flags & !3) | u8::from(enabled);
                return Ok(());
            }
        }
        self.set_rigid_instigator_notification(live, handle, enabled)
    }
    pub(super) fn set_rigid_instigator_notification(
        &mut self,
        live: &LiveEntities,
        handle: ComponentHandle,
        enabled: bool,
    ) -> Result<(), String> {
        let component = self.rigid_component(handle)?;
        let body = component.body().ok_or("instigator rigid body absent")?;
        let generation = component.owner.generation;
        let changed = {
            let mut query = self
                .physics_queries
                .world
                .write()
                .map_err(|_| "instigator physics world poisoned")?;
            let record = query
                .storage
                .bodies
                .get_mut(body)
                .ok_or("instigator body generation stale")?;
            let old = record.flags & 0x80000 != 0;
            if old == enabled {
                return Ok(());
            }
            //853300's lower body flag; no new shape, body or motion is created.
            record.flags = (record.flags & !0x80000) | (u32::from(enabled) << 19);
            true
        };
        if changed {
            let subscriber =
                crate::gameplay::physics_world::body_activation_events::ActivationSubscriber {
                    handle,
                    generation,
                    callback: 1,
                };
            if enabled {
                self.physics_body_state
                    .body_activation_events
                    .subscribe_instigator(body, subscriber)?;
                self.rigid_component_mut(handle)?.instigator_notification =
                    Some((body, generation));
            } else {
                self.physics_body_state
                    .body_activation_events
                    .unsubscribe(body, subscriber)?;
                self.rigid_component_mut(handle)?.instigator_notification = None;
            }
            //727950/7137e0 traverse actual constraint neighbors. The host
            //represents admitted constraint endpoints in the canonical world
            //adjacency, rather than retaining a second component-pointer list.
            //Arbitrary entity children and authored-but-unconstructed joints
            //do not become physics neighbors implicitly.
            let neighbors = {
                let query = self
                    .physics_queries
                    .world
                    .read()
                    .map_err(|_| "instigator constraint world poisoned")?;
                let storage = &query.storage;
                let mut next = storage
                    .constraint_heads
                    .get((body & 0x00ff_ffff) as usize)
                    .copied()
                    .unwrap_or(0x7fff_ffff);
                let mut visited = 0;
                let mut neighbors = Vec::new();
                while next != 0x7fff_ffff {
                    if visited >= storage.constraints.len() {
                        return Err("cyclic instigator constraint adjacency".into());
                    }
                    let constraint = storage
                        .constraints
                        .get(next as usize)
                        .ok_or("instigator constraint record absent")?;
                    let side = if constraint.bodies[0] == body {
                        0
                    } else if constraint.bodies[1] == body {
                        1
                    } else {
                        return Err("instigator constraint endpoint differs".into());
                    };
                    let other = constraint.bodies[1 - side];
                    if let Some(record) = storage
                        .bodies
                        .get(other)
                        .filter(|record| record.user_data != 0)
                    {
                        let other_handle =
                            crate::gameplay::collision_user_data::CollisionUserData::decode(
                                record.user_data,
                            )?
                            .component;
                        if self.is_rigid_class(other_handle.class_id) {
                            let other_component = self.rigid_component(other_handle)?;
                            let other_entity = other_component
                                .owner
                                .entity
                                .ok_or("constrained rigid entity absent")?;
                            if other_component.body() != Some(other) {
                                return Err("constrained rigid body identity stale".into());
                            }
                            if live
                                .get(self.entity_registry.entities[other_entity].shared)
                                .is_some()
                            {
                                neighbors.push(other_handle);
                            }
                        }
                    }
                    next = storage
                        .constraint_next
                        .get(constraint.link_index)
                        .ok_or("instigator constraint next pair absent")?[side];
                    visited += 1;
                }
                neighbors
            };
            for handle in neighbors {
                self.set_rigid_instigator_notification(live, handle, enabled)?;
            }
        }
        Ok(())
    }
    ///808ea0->726f10 consumes853220's pre-initialize request only after
    ///the real body and component identity exist.
    pub(super) fn finish_rigid_instigator_initialize(
        &mut self,
        live: &LiveEntities,
        handle: ComponentHandle,
    ) -> Result<(), String> {
        let flags = self.rigid_component(handle)?.instigator_pending_flags;
        if flags & 1 == 0 {
            return Ok(());
        }
        self.set_rigid_instigator_notification(live, handle, true)?;
        self.rigid_component_mut(handle)?.instigator_pending_flags &= !3;
        Ok(())
    }
}
