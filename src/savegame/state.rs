//! Typed persistence records independent from live gameplay owners.
use crate::gameplay::player::Player;
use bevy_math::Vec3;

#[derive(Clone, Debug, PartialEq)]
pub struct PlayerState {
    pub feet: [f32; 3],
    pub velocity: [f32; 3],
    pub yaw: f32,
    pub health: f32,
    pub mana: f32,
    pub active_states: Vec<u32>,
}
impl PlayerState {
    pub fn capture(player: &Player) -> Self {
        let axis = player.axis();
        Self {
            feet: player.feet().to_array(),
            velocity: player.velocity().to_array(),
            yaw: axis.x_axis.y.atan2(axis.x_axis.x),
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

#[derive(Clone, Debug, PartialEq)]
pub struct InventoryState {
    pub quantities: std::collections::BTreeMap<String, u32>,
    pub equipped: Vec<(u8, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProfileState {
    pub values: std::collections::BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockState {
    pub player_timespace: u32,
    pub player_time: f64,
    pub player_delta: f32,
}
