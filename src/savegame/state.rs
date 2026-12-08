//! Typed persistence records independent from live gameplay owners.
use bevy_math::Vec3;

use crate::gameplay::player::Player;

#[derive(Clone, Debug, PartialEq)]
pub struct PlayerState {
    pub feet: [f32; 3],
    pub velocity: [f32; 3],
    pub health: f32,
    pub mana: f32,
    pub active_states: Vec<u32>,
}

impl PlayerState {
    /// Capture only fields already exposed by the canonical Player owner.
    /// Native serializer fields not yet recovered are intentionally absent
    /// rather than replaced by invented defaults.
    pub fn capture(player: &Player) -> Self {
        Self {
            feet: player.feet().to_array(),
            velocity: player.velocity().to_array(),
            health: player.health(),
            mana: player.mana(),
            active_states: player
                .active_player_states()
                .iter()
                .map(|state| state.0 as u32)
                .collect(),
        }
    }

    pub fn feet_vec(&self) -> Vec3 {
        Vec3::from_array(self.feet)
    }
}
