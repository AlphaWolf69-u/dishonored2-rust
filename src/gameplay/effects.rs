//! Shared FX timing and scalar-parameter evaluation. Definitions remain owned
//! by their asset loader; running effects consume the caller's shared RNG seed.
pub mod camera_shake;
pub mod curve;
pub mod decal;
pub mod entity_node;
pub mod envelope;
pub mod environment;
pub mod fov;
pub(crate) mod gameplay;
pub mod graph;
pub mod groups;
pub mod instances;
pub mod light;
pub mod parameters;
pub mod particle;
pub mod pool;
pub mod rumble;
pub mod screen_distortion;
pub mod screen_fade;
pub mod screen_quad;
pub mod sound;
pub mod spawner;
pub mod standard_events;
mod story_flags;
pub mod timing;
pub mod values;
pub mod variables;
pub mod vector_curve;
pub mod world_component;
pub mod world_node;

use crate::float::add;

pub(crate) fn normalize_small(value: f32) -> f32 {
    if f32::from_bits(value.to_bits() & 0x7fff_ffff) <= f32::from_bits(0x2193_92ef) {
        0.
    } else {
        value
    }
}

pub(crate) mod contact_instances;
