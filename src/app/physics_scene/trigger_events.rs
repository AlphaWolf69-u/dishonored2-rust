//!779d30/779e00: collision-data acceptance, native touch and ordered d2/d3/d4.
use bevy::{
    ecs::error::BevyError,
    prelude::{Res, ResMut},
};

use super::*;
use crate::{
    gameplay::{
        collision_filter::{layer, pair_collides, CollisionQueryFilter},
        collision_hit::ShapeHitInfo,
        collision_user_data::CollisionUserData,
        entity_events::{EntityEvents, Event, Payload},
        entity_lifetime::{EntityId, LiveEntities, Stage},
        physics_world::contact_modes::TriggerTransition,
        shape_convex_query::{ConvexCast, ConvexContact, ConvexQueryGeometry},
        wind::WindManager,
        world_convex_query::{WorldConvexQuery, WorldConvexRequest},
    },
    rendering::bevy_backend::camera_scene::FxSimulation,
};

#[derive(Default)]
pub(super) struct PlayerTriggers {
    vertices: Vec<[f32; 4]>,
    query: WorldConvexQuery,
    hits: Vec<ConvexContact>,
    initial: Vec<ConvexContact>,
    previous: Vec<(EntityId, ComponentHandle, u32)>,
    current: Vec<(EntityId, ComponentHandle, u32)>,
}

pub(super) struct Notice {
    pub trigger: EntityId,
    pub other: EntityId,
    pub entered: bool,
}

impl PhysicsScene {
    /// Host: the player hull is outside hknp's body roster. Feed its real
    /// overlapping Trigger components into the same touch/untouch owner.
    fn player_trigger_overlap(
        &mut self,
        state: &mut PlayerTriggers,
        fx: &FxSimulation,
        live: &mut LiveEntities,
        events: &mut EntityEvents,
        player: &crate::gameplay::player::Player,
    ) -> Result<(), String> {
        let Some(player_id) = player
            .managed_entity()
            .filter(|&id| live.stage(id) == Some(Stage::Spawned))
        else {
            return Ok(());
        };
        let Some(&player_index) = self.entity_registry.shared_indices.get(&player_id) else {
            return Ok(());
        };
        let proxy = &player.physics.proxy;
        if proxy.shape_vertices().is_empty() {
            return Ok(());
        }
        state.vertices.clear();
        state.vertices.extend(
            proxy
                .shape_vertices()
                .iter()
                .map(|vertex| vertex.extend(0.).to_array()),
        );
        let pose = bevy_math::Mat4::from_rotation_translation(
            bevy_math::Quat::from_mat3(&proxy.rotation),
            proxy.position,
        );
        let world = self
            .physics_queries
            .world
            .read()
            .map_err(|_| "player trigger query world poisoned")?;
        world.convex_hits(
            &mut state.query,
            &WorldConvexRequest {
                cast: ConvexCast {
                    geometry: ConvexQueryGeometry {
                        shape_type: 5,
                        vertices: &state.vertices,
                        radius: 0.,
                    },
                    transform: pose.to_cols_array_2d(),
                    displacement: [0.; 3],
                    tolerance: f32::from_bits(0x3a83_126f),
                    start_tolerance: 0.,
                    hit: ShapeHitInfo {
                        body_id: None,
                        material_id: u16::MAX,
                        shape_key: u32::MAX,
                        filter_info: 0,
                        user_data: 0,
                    },
                    filter: Some(CollisionQueryFilter {
                        layers: 1 << layer::TRIGGER,
                        required_flags: 0,
                    }),
                },
                maximum_fraction: 1.,
            },
            &mut state.hits,
            &mut state.initial,
        )?;
        state.current.clear();
        for contact in &state.hits {
            let hit = contact.target;
            if contact.distance > 0.
                || hit.user_data == 0
                || !pair_collides(proxy.settings.collision_filter, hit.filter_info)
            {
                continue;
            }
            let handle = CollisionUserData::decode(hit.user_data)?.component;
            if handle.class_id != self.entity_registry.classes[0] {
                continue;
            }
            let component = self
                .triggers
                .get(handle.slot)
                .ok_or("player overlap trigger absent")?;
            // Trigger collision continues while the component has no
            // scheduled update. Use the same started phase as body contacts.
            if component.owner.flags & 0xc != 8 {
                continue;
            }
            let index = component
                .owner
                .entity
                .ok_or("player overlap trigger owner absent")?;
            let id = self.entity_registry.entities[index].shared;
            let contact = (id, handle, component.owner.generation);
            if live.stage(id) == Some(Stage::Spawned)
                && fx.watches_trigger(id)
                && !state.current.contains(&contact)
            {
                state.current.push(contact);
            }
        }
        drop(world);
        for &(id, trigger, generation) in &state.previous {
            if !state.current.contains(&(id, trigger, generation))
                && live.stage(id) == Some(Stage::Spawned)
            {
                if let Some(&index) =
                    self.entity_registry
                        .shared_indices
                        .get(&id)
                        .filter(|&&index| {
                            self.triggers.get(trigger.slot).is_some_and(|component| {
                                component.owner.entity == Some(index)
                                    && component.owner.generation == generation
                            })
                        })
                {
                    self.trigger_touch(live, events, trigger, index, player_index, false)?;
                }
            }
        }
        for &(id, trigger, generation) in &state.current {
            if !state.previous.contains(&(id, trigger, generation)) {
                self.trigger_touch(
                    live,
                    events,
                    trigger,
                    self.entity_registry.shared_indices[&id],
                    player_index,
                    true,
                )?;
            }
        }
        std::mem::swap(&mut state.previous, &mut state.current);
        Ok(())
    }
    pub(super) fn dispatch_trigger_transition(
        &mut self,
        world: &mut WorldStorage,
        geometry: &mut TriggerAssets,
        live: &mut LiveEntities,
        events: &mut EntityEvents,
        manager: Option<&WindManager>,
        transition: TriggerTransition,
    ) -> Result<(), String> {
        let trigger = CollisionUserData::decode(transition.userdata[0])?.component;
        let other = CollisionUserData::decode(transition.userdata[1])?.component;
        if trigger.class_id != self.entity_registry.classes[0] {
            return Err("trigger transition has no Trigger owner".into());
        }
        let component = self
            .triggers
            .get(trigger.slot)
            .ok_or("trigger transition component absent")?;
        let movement = self
            .physics_body_state
            .actors
            .bodies
            .get(component.movement_body)
            .ok_or("trigger transition movement absent")?;
        if movement.body_id != transition.trigger {
            return Err("trigger transition body generation differs".into());
        }
        let index = component
            .owner
            .entity
            .ok_or("trigger transition entity absent")?;
        let target = self
            .entity_registry
            .entities
            .get(index)
            .ok_or("trigger transition header absent")?
            .shared;
        let other_index = self
            .owner(other)?
            .entity
            .ok_or("trigger other entity absent")?;
        let other_id = self
            .entity_registry
            .entities
            .get(other_index)
            .ok_or("trigger other header absent")?
            .shared;
        if live.get(target).is_none() || live.get(other_id).is_none() {
            return Err("trigger transition has retired entity".into());
        }
        let wind = component.wind;
        let water = component.water;
        let settings = component
            .collision
            .ok_or("trigger collision inputs absent")?;
        let accepted = if self.is_rigid_class(other.class_id) {
            let declaration = self
                .rigid_component(other)?
                .definition()
                .ok_or("trigger rigid declaration absent")?;
            declaration.declaration_flags & 1 != 0
                && settings.accepts_layer(
                    declaration
                        .settings
                        .collision_filter()
                        .ok_or("trigger rigid layer absent")?
                        & 31,
                )
        } else if other.class_id == self.entity_registry.classes[62] {
            // 7318e0 checks the system layer through 779f90, then 76c2d0
            // reports its first enter/last exit. This pool has one body on
            // each component, so the existing body transition is that event.
            settings.accepts_layer(transition.other_filter_info & 31)
        } else if other.class_id == self.entity_registry.classes[0]
            || other.class_id == self.entity_registry.classes[14]
        {
            true //Trigger/PhysicsWorld collision-data virtual10=11d080.
        } else {
            return Err("unported collision-data virtual10 in Trigger receiver".into());
        };
        let current = (transition.other, transition.entered);
        let component = self
            .triggers
            .get_mut(trigger.slot)
            .ok_or("trigger transition component absent")?;
        if let Some((body, entered, _)) = component.transition_delivery {
            if (body, entered) != current {
                return Err("trigger delivery retry differs".into());
            }
        } else {
            component.transition_delivery = Some((current.0, current.1, 0));
        }
        let stage = component.transition_delivery.unwrap().2;
        if stage == 0 {
            if accepted {
                self.trigger_touch(
                    live,
                    events,
                    trigger,
                    index,
                    other_index,
                    transition.entered,
                )?;
            }
            self.triggers
                .get_mut(trigger.slot)
                .unwrap()
                .transition_delivery
                .as_mut()
                .unwrap()
                .2 = 1;
        }
        if stage <= 1 {
            //779d30 delivers Wind independently of collision-data acceptance.
            if let Some(wind) =
                wind.filter(|_| (1u32 << (transition.other_filter_info & 31)) & 0x5018 != 0)
            {
                let owner = self.owner(wind)?;
                let wind_entity = owner.entity.ok_or("trigger Wind entity absent")?;
                let name = &self
                    .entity_registry
                    .entities
                    .get(wind_entity)
                    .ok_or("trigger Wind header absent")?
                    .name;
                let manager = manager.ok_or("canonical WindManager absent for Wind transition")?;
                let source_index = manager
                    .trigger_entities
                    .iter()
                    .position(|entry| entry.eq_ignore_ascii_case(name))
                    .ok_or("trigger Wind has no canonical payload")?;
                let priority = manager
                    .trigger_shapes
                    .get(source_index)
                    .ok_or("trigger Wind declaration absent")?
                    .0;
                events.post(Event {
                    id: 0xd4,
                    target: Some(other_id),
                    payload: Payload::WindContact {
                        wind,
                        body: transition.other,
                        entered: transition.entered,
                        source_index,
                        priority,
                    },
                });
            }
            self.triggers
                .get_mut(trigger.slot)
                .unwrap()
                .transition_delivery
                .as_mut()
                .unwrap()
                .2 = 2;
        }
        if let Some(water) = water {
            self.water_body_contact(
                world,
                geometry,
                water,
                transition.other,
                transition.entered,
                events,
            )?;
        }
        self.triggers
            .get_mut(trigger.slot)
            .unwrap()
            .transition_delivery = None;
        Ok(())
    }

    fn trigger_touch(
        &mut self,
        live: &mut LiveEntities,
        events: &mut EntityEvents,
        trigger: ComponentHandle,
        index: usize,
        other_index: usize,
        entered: bool,
    ) -> Result<(), String> {
        let target = self.entity_registry.entities[index].shared;
        let other = self.entity_registry.entities[other_index].shared;
        let component = self
            .triggers
            .get(trigger.slot)
            .ok_or("native Trigger component absent")?;
        if entered && component.spawn_owner_bit30 && live.trigger_is_touching(target, other)? {
            return Ok(());
        }
        //7854d0/7855d0 are reflected native handlers on arkTrigger. idEntity
        //has no touch/untouch handler. No invented script callback is invoked.
        let (_, mut class) = live.get(target).ok_or("native Trigger entity retired")?;
        let mut native = false;
        loop {
            let classes = self.entity_registry.types.classes();
            let metadata = classes
                .metadata(class)
                .ok_or("native Trigger class absent")?;
            if classes.name_text(metadata.name) == Some(b"arkTrigger") {
                native = true;
                break;
            }
            let Some(base) = classes.hierarchy().node(class).and_then(|node| node.base) else {
                break;
            };
            class = base;
        }
        if native {
            let was_touching = live.trigger_is_touching(target, other)?;
            if entered {
                if self.entity_registry.entities[other_index].entity_flags & 0x10000 == 0 {
                    live.trigger_touch(target, other)?;
                }
            } else {
                live.trigger_untouch(target, other)?;
            }
            if was_touching != live.trigger_is_touching(target, other)? {
                self.persistent_world.trigger_notices.push(Notice {
                    trigger: target,
                    other,
                    entered,
                });
            }
        }
        if entered {
            self.entity_flags_d4[index] |= 4;
        }
        events.post(Event {
            id: 0xd2,
            target: Some(target),
            payload: Payload::TriggerTouch {
                trigger,
                other,
                entered,
            },
        });
        events.post(Event {
            id: 0xd3,
            target: Some(other),
            payload: Payload::TriggerContact { trigger, entered },
        });
        Ok(())
    }
    ///884980 ->883d10 ->8dc740(12c) ->7856e0. The reflected Remove
    ///notice is separate from numeric entity messages and body contact exits.
    pub(in crate::app) fn dispatch_remove_notice(
        &mut self,
        live: &mut LiveEntities,
        subject: crate::gameplay::entity_lifetime::EntityId,
    ) -> Result<(), String> {
        let snapshot = live.event_observer_snapshot(subject)?;
        for observer in snapshot {
            let (_, mut class) = live.get(observer).ok_or("Remove notice observer retired")?;
            let mut native = false;
            loop {
                let classes = self.entity_registry.types.classes();
                let metadata = classes
                    .metadata(class)
                    .ok_or("Remove notice observer class absent")?;
                if classes.name_text(metadata.name) == Some(b"arkTrigger") {
                    native = true;
                    break;
                }
                let Some(base) = classes.hierarchy().node(class).and_then(|node| node.base) else {
                    break;
                };
                class = base;
            }
            if !native {
                return Err("Remove notice has an unported receiver callback".into());
            }
            //7856e0 invokes actual native untouch, then removes any surviving
            //list entry.7855d0 already performs both reciprocal unregisters.
            live.trigger_untouch(observer, subject)?;
        }
        Ok(())
    }
}

pub(in crate::app) fn player_overlaps(
    scene: Option<ResMut<PhysicsScene>>,
    live: Option<ResMut<LiveEntities>>,
    events: Option<ResMut<EntityEvents>>,
    player: Option<Res<super::super::player::PlayerState>>,
    clock: Option<Res<crate::gameplay::game_clock_runtime::ClockRuntime>>,
    fx: Option<Res<FxSimulation>>,
) -> Result<(), BevyError> {
    let (Some(mut scene), Some(mut live), Some(mut events), Some(player), Some(clock), Some(fx)) =
        (scene, live, events, player, clock, fx)
    else {
        return Ok(());
    };
    if scene.component_lifecycle.retirement.is_some()
        || !clock.advanced()
        || !fx.has_trigger_subscribers()
    {
        return Ok(());
    }
    let Some(player) = player.player.as_ref() else {
        return Ok(());
    };
    let mut state = scene
        .persistent_world
        .player_triggers
        .take()
        .unwrap_or_default();
    let result = scene.player_trigger_overlap(&mut state, &fx, &mut live, &mut events, player);
    scene.persistent_world.player_triggers = Some(state);
    result.map_err(Into::into)
}
