//! Authored atmosphere calculations, separate from forward surface lighting.

pub mod canvas;
pub mod lookup;
pub mod settings;
pub mod scattering;
pub mod world;

/// Signed linear-depth contribution to the separate interior fog-volume target.
/// arkInteriorVolume writes ONE/ONE, with depth testing/writes disabled. This
/// value is an input to distance fog, never an opaque forward colour surface.
pub fn interior_volume_depth(scene_depth: f32, volume_depth: f32, front_face: bool) -> f32 {
    if front_face {
        -volume_depth.clamp(0., scene_depth)
    } else {
        scene_depth.min(volume_depth)
    }
}


pub mod alpha;
pub mod filter;
pub mod rays;
pub mod sun_sprite;
pub mod volume;
pub mod selection;
