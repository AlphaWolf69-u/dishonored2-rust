//! fogHelpers' transparent-surface fog. The distance argument is supplied
//! directly by its caller: pixel SV_POSITION.w or per-vertex clip-position.w.
//! The opaque path's ray-length scaling and sky mask do not apply.
use super::world::{mie_phase, WorldFog, WorldFogEffects};
use bevy_math::{Vec2, Vec3, Vec4};

fn saturate(value: f32) -> f32 {
    if value > 0. {
        value.min(1.)
    } else {
        0.
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WorldSample {
    pub ray: Vec3,
    pub distance: f32,
    pub camera_height: f32,
    pub curve: f32,
    pub canvas: f32,
}

/// ComputeWorldFog. The source declares a scattering flag but implements no
/// scattering calculation in this helper; keep the same distance/height mix.
pub fn world(
    fog: &WorldFog,
    world_type: Vec4,
    sample: WorldSample,
    effects: WorldFogEffects,
) -> Vec4 {
    if world_type.element_sum() <= 0. {
        return Vec4::ZERO;
    }
    let direction = sample.ray / sample.ray.length();
    let distance = if world_type.x > 0. {
        fog.distance_color(
            saturate((sample.distance - fog.distance.x) * fog.distance.y),
            sample.curve,
        )
    } else {
        Vec4::ZERO
    };
    let vertical = if world_type.z > 0. {
        fog.vertical_color(
            direction.z,
            sample.camera_height,
            sample.distance,
            saturate((sample.distance - fog.vertical.x) * fog.vertical.y),
        )
    } else {
        Vec4::ZERO
    };
    let mut color = distance.lerp(vertical, vertical.w);
    if fog.flags & 128 != 0 {
        let noisy = color
            .truncate()
            .lerp(fog.distance_end.truncate(), sample.canvas);
        let factor = saturate(
            (sample.distance - effects.turbulence_start)
                / (effects.turbulence_end - effects.turbulence_start),
        );
        color = color.truncate().lerp(noisy, factor).extend(color.w);
    }
    color
}

/// Local env/atm/distanceFog uniforms used by ComputeVolumeFog, distinct from
/// the world distance/height ramps. `interval` is alphaFog/ZMinMaxAcc.
#[derive(Clone, Copy, Debug)]
pub struct VolumeFog {
    pub volume_type: Vec3,
    pub distance: Vec4,
    pub color_start: Vec3,
    pub color_end: Vec3,
    pub density_factor: f32,
    pub falloff: f32,
    pub scattering_direction: Vec3,
    pub scattering_phase: f32,
    pub scattering_color: Vec3,
    pub scattering_intensity: f32,
}
impl VolumeFog {
    pub fn shade(&self, ray: Vec3, distance: f32, camera_height: f32, interval: Vec2) -> Vec4 {
        if self.volume_type.x <= 0. {
            return Vec4::ZERO;
        }
        let distance = distance.min(interval.y) - interval.x.max(0.);
        let mut normalized = saturate((distance - self.distance.x) * self.distance.y);
        let mut color = self.color_start.lerp(self.color_end, normalized);
        let mut ray_length = 0.;
        let mut direction = Vec3::ZERO;
        if self.volume_type.y > 0. || self.volume_type.z > 0. {
            ray_length = ray.length();
            direction = ray / ray_length;
        }
        let extinction = if self.volume_type.z > 0. {
            let start = if interval.x < interval.y {
                interval.x
            } else {
                0.
            };
            let altitude = camera_height + (ray_length * start) * direction.z;
            let dy = direction.z + if direction.z > 0. { 0.00001 } else { -0.00001 };
            normalized *= self.density_factor;
            let density = self.distance.z
                * ((-self.falloff * altitude).exp()
                    - (-self.falloff * (altitude + dy * normalized)).exp())
                / (self.falloff * dy);
            // The compiled exp/saturate path lowers to min(exp,1), including
            // the same zero-opacity result at zero falloff as vertical fog.
            1. - (-density).exp().min(1.)
        } else {
            1. - (-self.distance.z * normalized).exp().min(1.)
        };
        if self.volume_type.y > 0. {
            let phase = mie_phase(
                self.scattering_direction.dot(direction),
                self.scattering_phase,
            );
            color += self.scattering_color * (self.scattering_intensity * phase);
        }
        color.extend(extinction)
    }
}

/// The shared premultiplied mix in ComputeFogWithLightScattering and the
/// per-vertex helper. The pixel path supplies an unclamped depth ratio; the
/// per-vertex caller saturates its ratio before this operation.
pub fn mixed(
    world: Vec4,
    volume: Vec4,
    scattering: Vec3,
    precomputed: Vec4,
    depth_ratio: f32,
) -> Vec4 {
    let rgb =
        volume.truncate() * volume.w + world.truncate() * world.w * (1. - volume.w) + scattering;
    let alpha = saturate(volume.w + world.w * (1. - volume.w));
    rgb.extend(alpha).lerp(precomputed, depth_ratio)
}

pub fn composite(color: Vec3, fog: Vec4) -> Vec3 {
    fog.truncate() + color * (1. - fog.w)
}

