//! Real already constructed player -> canonical reference-frame actor bridge.
//! 874c50/74f5e0 create the ordinary reference actor; this record borrows the
//! player's managed identity and never creates another Player, proxy or body.
use super::*;
use crate::gameplay::{
    entity_events::EntityEvents,
    entity_lifetime::{LiveEntities, Stage},
    player::Player,
    reference_frame::ReferenceFrame,
};
impl PhysicsScene {
    pub(in crate::app) fn admit_player_reference(
        &mut self,
        player: &Player,
        live: &mut LiveEntities,
        events: &mut EntityEvents,
        timespace: u32,
    ) -> Result<(), String> {
        let id = player
            .managed_entity()
            .ok_or("constructed player has no managed identity")?;
        let (name, class) = live.get(id).ok_or("player reference generation is stale")?;
        if live.stage(id) != Some(Stage::Spawned) {
            return Err("player reference requires spawned real player".into());
        }
        let metadata = self
            .entity_registry
            .types
            .classes()
            .metadata(class)
            .ok_or("player reference class metadata is absent")?;
        if self
            .entity_registry
            .types
            .classes()
            .name_text(metadata.name)
            != Some(b"arkPlayer")
        {
            return Err("player reference owner is not arkPlayer".into());
        }
        let index = if let Some(&index) = self.entity_registry.shared_indices.get(&id) {
            if !self.entity_registry.entities[index].external
                || self.entity_registry.entities[index].class != class
            {
                return Err("player identity already has a different scene owner".into());
            }
            index
        } else {
            let index = self.entity_registry.entities.len();
            let pose = ReferenceFrame {
                position: player.physics.position().to_array(),
                basis: player.physics.axis().to_cols_array_2d(),
            };
            self.entity_registry.entities.push(PhysicsEntity {
                name: name.to_owned(),
                shared: id,
                components: EntityComponents::new(index),
                class,
                environment: None,
                flags: 0,
                entity_flags: 0x001e_8008,
                entity_flags_d7: 0,
                priority: 0,
                timespace,
                external: true,
                retired: false,
                frame: crate::gameplay::reference_frame::PublishedFrame {
                    pose,
                    ..crate::gameplay::reference_frame::ReferenceFrameCache::default().published()
                },
                verified: std::sync::atomic::AtomicU64::new(u64::MAX),
            });
            self.entity_flags_d4.push(0);
            self.entity_registry.shared_indices.insert(id, index);
            self.publish_external_tampering_presence(live, id, player.ai_tampering_declared)?;
            index
        };
        let mut registry = self
            .component_lifecycle
            .registry
            .take()
            .ok_or("player reference component registry is absent")?;
        let result = (|| {
            self.reference_actor(index, &mut registry)?;
            registry.initialize_and_start(&mut interaction_components::Startup {
                world: None,
                scene: self,
                live,
                events,
            })?;
            registry.drain_update_changes(&mut interaction_components::Startup {
                world: None,
                scene: self,
                live,
                events,
            })
        })();
        self.component_lifecycle.registry = Some(registry);
        result
    }
    /// Called after actual Player.frame/view sampling. Only joints requested
    /// by real bound children are sampled from its existing body pose/cache.
    pub(in crate::app) fn publish_player_reference(
        &mut self,
        player: &Player,
        live: &LiveEntities,
        clock: &crate::gameplay::game_clock::GameClock,
    ) -> Result<(), String> {
        let id = player
            .managed_entity()
            .ok_or("player reference lost managed identity")?;
        let index = *self
            .entity_registry
            .shared_indices
            .get(&id)
            .ok_or("real player reference actor is not admitted")?;
        if !self.entity_registry.entities[index].external || live.get(id).is_none() {
            return Err("player reference record is stale".into());
        }
        let pose = ReferenceFrame {
            position: player.physics.position().to_array(),
            basis: player.physics.axis().to_cols_array_2d(),
        };
        let previous = self.entity_registry.entities[index].frame.pose;
        let delta = clock
            .entity_delta(self.entity_registry.entities[index].timespace)
            .ok_or("player reference timespace is absent")?;
        let velocities = if delta > 0. {
            crate::gameplay::reference_frame::velocities(previous, pose, delta)
        } else {
            [[0.; 3]; 2]
        };
        let handle = self.entity_registry.entities[index]
            .components
            .reference_actor
            .ok_or("player reference component is absent")?;
        self.physics_body_state
            .actors
            .actors
            .get_mut(handle.slot)
            .ok_or("player reference actor retired")?
            .frame
            .publish(pose, velocities, clock.frame_marker());
        self.entity_registry.entities[index].frame.pose = pose;
        self.entity_registry.entities[index].frame.velocities = velocities;
        for (&(parent, joint), frame) in
            &mut self.persistent_world.document_hierarchy.external_joints
        {
            if parent == index {
                *frame = player.reference_local_joint(joint)?;
            }
        }
        //Host: the actual Player movement/tag publication replaces its native
        //movement-body producer. Descendant alternate bodies still require
        //the ordinary752260/7545a0 PRE traversal, not just rendered bindings.
        if self.physics_body_state.actors.actors[handle.slot as usize].flags & 0x20 != 0 {
            self.request_pre_physics_actor(handle.slot as usize)?;
        }
        self.request_post_physics_actor(
            handle.slot as usize,
            self.physics_body_state.actors.actors[handle.slot as usize]
                .owner
                .generation,
        )?;
        Ok(())
    }
}

/// Publish the existing player before carrying and physics consume its frame.
/// This borrows actual level owners and restores them on every failure path.
pub(in crate::app) fn update(world: &mut bevy::prelude::World) -> Result<(), String> {
    use crate::{app::player::PlayerState, gameplay::game_clock_runtime::ClockRuntime};
    if !world.contains_resource::<PhysicsScene>() {
        return Ok(());
    }
    let Some(player) = world.get_resource::<PlayerState>() else {
        return Ok(());
    };
    if player.player.is_none() {
        return Ok(());
    }
    let mut scene = world
        .remove_resource::<PhysicsScene>()
        .ok_or("player reference scene absent")?;
    let result = (|| {
        let clock = world
            .get_resource::<ClockRuntime>()
            .ok_or("player reference clock absent")?;
        let timespace = clock.player_timespace().map_err(str::to_owned)?;
        let clock = clock.clock().map_err(str::to_owned)?.clone();
        world.resource_scope(|world, player: bevy::prelude::Mut<PlayerState>| {
            world.resource_scope(|world, mut live: bevy::prelude::Mut<LiveEntities>| {
                let mut events = world
                    .get_resource_mut::<EntityEvents>()
                    .ok_or("player reference events absent")?;
                let player = player
                    .player
                    .as_ref()
                    .ok_or("player reference gameplay owner absent")?;
                scene.admit_player_reference(player, &mut live, &mut events, timespace)?;
                scene.publish_player_reference(player, &live, &clock)
            })
        })
    })();
    world.insert_resource(scene);
    result
}
