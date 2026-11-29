//! World distance/height fog parameters and shader calculations.
//! Evidence: FUN_140306840, FUN_140306150, and installed fogHelpers/renderWorld.

use bevy_math::{Vec3, Vec4};


fn saturate(value: f32) -> f32 {
    if value > 0. {
        value.min(1.)
    } else {
        0.
    }
}

/// Inputs after registered defaults and environment overrides have been resolved.
#[derive(Clone, Copy, Debug, Default)]
pub struct FogRamp {
    pub start: f32,
    pub end: f32,
    pub extinction: f32,
    pub color_start: Vec4,
    pub color_end: Vec4,
    pub use_color_end: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WorldFogInput {
    pub distance: FogRamp,
    pub vertical: FogRamp,
    pub height_start: f32,
    pub height_end: f32,
    pub density_falloff: f32,
    pub scattering_intensity: f32,
    pub scattering_phase: f32,
    pub scattering_direction: Vec3,
    pub scattering_color: Vec3,
    pub god_rays: bool,
    pub turbulence: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WorldFog {
    pub flags: u32,
    pub distance: Vec4,
    pub distance_start: Vec4,
    pub distance_end: Vec4,
    pub vertical: Vec4,
    pub vertical_start: Vec4,
    pub vertical_end: Vec4,
    pub height_start: f32,
    pub height_end: f32,
    pub density_falloff: f32,
    pub scattering_intensity: f32,
    pub scattering_phase: f32,
    pub scattering_direction: Vec3,
    pub scattering_color: Vec3,
}

/// Inputs produced by the depth, interior-volume, sky/cloud, shadow and canvas
/// passes. Depths are linear camera Z; the view ray has camera-space Z=-1
/// before rotation into the game's Z-up world coordinates.
#[derive(Clone, Copy, Debug)]
pub struct WorldFogSample {
    pub view_ray: Vec3,
    pub camera_height: f32,
    pub scene_depth: f32,
    pub interior_depth: f32,
    pub distance_curve: f32,
    pub sky_cloud_density: Vec4,
    pub shadow: f32,
    pub turbulence: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WorldFogEffects {
    pub far_clip: f32,
    pub scattering_depth_start: f32,
    pub god_ray_shadow: f32,
    pub turbulence_start: f32,
    pub turbulence_end: f32,
    pub turbulence_color: Vec3,
}

/// atm/common::PhaseFunctionMie (the same phase used by authored clouds).
pub fn mie_phase(cosine: f32, g: f32) -> f32 {
    (1.5 / (4. * std::f32::consts::PI))
        * (1. - g * g)
        * (1. + g * g - 2. * g * cosine).max(0.00001).powf(-1.5)
        * (1. + cosine * cosine)
        / (2. + g * g)
}

impl WorldFog {
    /// 309020's complete material-selection switch: at least one world ramp,
    /// with only scattering, shadow and turbulence as optional feature bits.
    pub fn world_pass_enabled(&self) -> bool {
        self.flags & 24 != 0 && self.flags & !248 == 0
    }
    /// atm/distanceFog/renderWorld, before its SRC_ALPHA blend into the fog
    /// target. The lookup sample is taken at the normalized distance below.
    pub fn shade(&self, sample: WorldFogSample, effects: WorldFogEffects) -> Vec4 {
        let mask = 1. - sample.sky_cloud_density.max_element();
        if mask <= 0. {
            return Vec4::ZERO;
        }
        let linear_z = sample.scene_depth - sample.interior_depth;
        let ray_length = sample.view_ray.length();
        let direction = sample.view_ray / ray_length;
        let distance = linear_z * ray_length;
        let mut color = if self.flags & 8 != 0 {
            self.distance_color(
                saturate((distance - self.distance.x) * self.distance.y),
                sample.distance_curve,
            )
        } else {
            Vec4::ZERO
        };
        let vertical = if self.flags & 16 != 0 {
            self.vertical_color(
                direction.z,
                sample.camera_height,
                distance,
                saturate((distance - self.vertical.x) * self.vertical.y),
            )
        } else {
            Vec4::ZERO
        };
        color = color.lerp(vertical, vertical.w);
        let shadow = if self.flags & 64 != 0 {
            sample.shadow
        } else {
            1.
        };
        if self.flags & 32 != 0 {
            let mut scattering = self.scattering_color
                * (self.scattering_intensity
                    * mie_phase(
                        self.scattering_direction.dot(direction),
                        self.scattering_phase,
                    ));
            let depth_mask = saturate(
                (linear_z - effects.scattering_depth_start)
                    / (effects.far_clip - effects.scattering_depth_start),
            );
            scattering *= scattering.max_element().min(1.) * depth_mask;
            let rgb = color.truncate() * (1. + (shadow - 1.) * effects.god_ray_shadow)
                + scattering * shadow;
            color = rgb.extend(color.w);
        }
        if self.flags & 128 != 0 {
            let noise = effects.turbulence_color * (1. + (shadow - 1.) * effects.god_ray_shadow);
            let noisy = color.truncate().lerp(noise, sample.turbulence);
            let factor = saturate(
                (linear_z - effects.turbulence_start)
                    / (effects.turbulence_end - effects.turbulence_start),
            );
            color = color.truncate().lerp(noisy, factor).extend(color.w);
        }
        color.w *= mask;
        color
    }
    /// FUN_140306840: enable ramps only for positive extinction, and retain
    /// authored units. Global volumetric-fog scale does not scale these ramps.
    pub fn prepare(input: WorldFogInput) -> Self {
        let mut output = Self {
            scattering_intensity: input.scattering_intensity,
            scattering_phase: input.scattering_phase,
            scattering_direction: input.scattering_direction,
            scattering_color: input.scattering_color,
            ..Self::default()
        };
        let ramp = |value: FogRamp| {
            let interval = (value.end - value.start).max(f32::from_bits(0x3400_0000));
            (
                Vec4::new(value.start, 1. / interval, value.extinction, 0.),
                value.color_start,
                if value.use_color_end {
                    value.color_end
                } else {
                    value.color_start
                },
            )
        };
        if input.distance.extinction > 0. {
            output.flags |= 8;
            (output.distance, output.distance_start, output.distance_end) = ramp(input.distance);
        }
        if input.vertical.extinction > 0. {
            output.flags |= 16;
            output.height_start = input.height_start;
            output.height_end = input.height_end;
            output.density_falloff = input.density_falloff;
            (output.vertical, output.vertical_start, output.vertical_end) = ramp(input.vertical);
        }
        if input.scattering_intensity > 0. {
            output.flags |= 32;
        }
        if input.god_rays {
            output.flags |= 64;
        }
        if input.turbulence {
            output.flags |= 128;
        }
        output
    }

    /// FUN_140306150's alphaFog/worldType upload. The turbulence bit is masked
    /// out; volume-only and unsupported combinations upload zero.
    pub fn alpha_world_type(flags: u32) -> Vec4 {
        match flags & !128 {
            8 | 16 | 24 | 40 | 48 | 56 | 72 | 80 | 88 | 104 | 112 | 120 => Vec4::new(
                u8::from(flags & 8 != 0) as f32,
                u8::from(flags & 32 != 0) as f32,
                u8::from(flags & 16 != 0) as f32,
                if flags & 64 != 0 { 2. } else { 0. },
            ),
            _ => Vec4::ZERO,
        }
    }

    /// Companion alphaFog/volumeType upload from the same routine.
    pub fn alpha_volume_type(flags: u32) -> Vec3 {
        match flags & !128 {
            1 | 3 | 5 | 7 => Vec3::new(
                1.,
                u8::from(flags & 2 != 0) as f32,
                u8::from(flags & 4 != 0) as f32,
            ),
            _ => Vec3::ZERO,
        }
    }

    /// fogHelpers: the sampled curve supplies opacity, independently of RGB.
    pub fn distance_color(&self, normalized_distance: f32, curve: f32) -> Vec4 {
        let color = self
            .distance_start
            .lerp(self.distance_end, normalized_distance);
        color
            .truncate()
            .extend(1. - (-self.distance.z * curve).exp())
    }

    /// fogHelpers' exponential height integral, in the game's Z-up coordinates.
    pub fn vertical_color(
        &self,
        view_z: f32,
        camera_z: f32,
        distance: f32,
        normalized_distance: f32,
    ) -> Vec4 {
        let altitude = camera_z - self.height_start;
        let dy = view_z + if view_z > 0. { 0.00001 } else { -0.00001 };
        let hit = altitude + distance * dy;
        let density = ((-self.density_falloff * altitude).exp()
            - (-self.density_falloff * hit).exp())
            / (self.density_falloff * dy);
        // FXC lowers saturate(exp(...)) to min(exp(...), 1), omitting the
        // redundant lower bound. DXBC min chooses 1 for a NaN exponential;
        // f32::min preserves that observed zero-fog result at zero falloff.
        let extinction = 1. - (-density).exp().min(1.);
        // This second subtraction of height_start is present in the shader.
        let height = saturate((hit - self.height_start) / (self.height_end - self.height_start));
        let color = self
            .vertical_start
            .lerp(self.vertical_end, height)
            .truncate()
            * extinction;
        color.extend((1. - (-self.vertical.z * normalized_distance).exp()) * extinction)
    }
}

/// FUN_140306150's optional monochrome conversion is applied to fog colors
/// at upload time. The caller supplies the engine's color-conversion weights.
pub fn monochrome_color(color: Vec4, weights: Vec3) -> Vec4 {
    Vec3::splat(color.truncate().dot(weights)).extend(1.)
}

