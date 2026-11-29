//! Typed trigger state constructed by7792c0. Movement ownership stays in the
//! same body-interface table used by reference-frame actors.
use crate::gameplay::{
    collision_user_data::velocity::CollisionVelocities,
    component_state::{ComponentInstance, ComponentOwner, entity::ComponentHandle},
    physics_actor::ActorBody,
};

pub struct TriggerComponent {
    pub owner: ComponentOwner,
    /// Index of the trigger's +20 movement interface in the level's shared table.
    /// Its body_id is the sole equivalent of trigger+30, including live changes.
    pub movement_body: usize,
    pub velocities: CollisionVelocities,
    pub water: Option<ComponentHandle>,
    pub wind: Option<ComponentHandle>,
    /// Source+d0: initialized false, copied from owner bit30 by779530.
    pub spawn_owner_bit30: bool,
    /// Compact retained declaration inputs for779f90; no world/shape lock or
    /// declaration acquisition is needed while dispatching body transitions.
    pub collision: Option<super::TriggerCollisionSettings>,
    ///Host retry cursor for779d30's ordered native/event/wind/water callbacks.
    pub(crate) transition_delivery: Option<(u32, bool, u8)>,
    /// Host retry state: actor detach precedes fallible body unpublication.
    pub(crate) actor_detached: bool,
}

impl TriggerComponent {
    pub fn new(movement_bodies: &mut Vec<ActorBody>) -> Result<Self, String> {
        movement_bodies
            .try_reserve(1)
            .map_err(|e| format!("trigger movement interface allocation failed: {e}"))?;
        let movement_body = movement_bodies.len();
        movement_bodies.push(ActorBody {
            actor: None,
            body_id: 0x00ff_ffff,
        });
        Ok(Self {
            owner: ComponentOwner::default(),
            movement_body,
            velocities: CollisionVelocities::default(),
            water: None,
            wind: None,
            spawn_owner_bit30: false,
            collision: None,
            transition_delivery: None,
            actor_detached: false,
        })
    }
}

impl ComponentInstance for TriggerComponent {
    fn owner(&self) -> &ComponentOwner {
        &self.owner
    }
    fn owner_mut(&mut self) -> &mut ComponentOwner {
        &mut self.owner
    }
}

