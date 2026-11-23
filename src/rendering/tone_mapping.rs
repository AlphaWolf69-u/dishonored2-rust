//! Authored filmic curve from 325420 and PostFX/ToneMapping/common.
//! Final colour-cube blending and display-pass ownership are separate stages.
use crate::assets::environment::ParameterSource;

#[derive(Clone, Copy, Debug)]
pub struct ToneSettings {
    pub overbright: f32,
    pub black: f32,
    pub white: f32,
    pub junction: f32,
    pub toe: f32,
    pub shoulder: f32,
}
impl ToneSettings {
    pub fn resolve(read: &impl ParameterSource) -> Result<Self, String> {
        Ok(Self {
            overbright: read.scalar("env/tonemapping/overbright_level")?,
            black: read.scalar("env/tonemapping/black_level")?,
            white: read.scalar("env/tonemapping/white_level")?,
            junction: read.scalar("env/tonemapping/junction_point")?,
            toe: read.scalar("env/tonemapping/toe_strength")?,
            shoulder: read.scalar("env/tonemapping/shoulder_strength")?,
        })
    }
}

#[derive(Clone, Debug)]
pub struct DisplaySettings {
    pub tone: ToneSettings,
    pub gamma: f32,
    pub brightness: f32,
    pub colour_cube: String,
}
impl DisplaySettings {
    pub fn resolve(read: &impl ParameterSource) -> Result<Self, String> {
        let gamma_brightness = read.vector("env/tonemapping/gamma_brightness")?;
        Ok(Self {
            tone: ToneSettings::resolve(read)?,
            gamma: gamma_brightness[0],
            brightness: gamma_brightness[1],
            colour_cube: read.image_source("env/tonemapping/colorcube")?,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ToneCurve {
    pub junctions: [f32; 4],
    pub toe: [f32; 4],
    pub shoulder: [f32; 4],
    pub inverse_toe: [f32; 4],
    pub inverse_shoulder: [f32; 4],
}
impl ToneCurve {
    pub fn new(settings: ToneSettings) -> Self {
        let epsilon = f32::from_bits(0x3a83126f);
        let cap = f32::from_bits(0x3f7fbe77);
        let bright = if epsilon <= settings.overbright {
            settings.overbright
        } else {
            epsilon
        };
        let toe = settings.toe.powf(2.);
        let toe = if toe <= cap { toe } else { cap };
        let shoulder = settings.shoulder.powf(f32::from_bits(0x3e4ccccd));
        let shoulder = if shoulder <= cap { shoulder } else { cap };
        let lower = settings.black + epsilon;
        let junction = if lower <= settings.junction {
            settings.junction
        } else {
            lower
        };
        let upper = settings.white - epsilon;
        let junction = if junction <= upper { junction } else { upper };
        let toe_scale = 1. - toe;
        let shoulder_span = (1. - shoulder) * (settings.white - junction);
        let toe_span = (junction - settings.black) * toe_scale;
        let k = toe_span / (shoulder_span + toe_span);
        let toe_denominator = junction - toe_scale * settings.black;
        let shoulder_denominator = shoulder_span - shoulder * junction;
        let toe_numerator = toe_scale * k * bright;
        let toe_offset = -(k * settings.black * toe_scale) * bright;
        let shoulder_numerator = ((shoulder - 1.) * k + 1.) * bright;
        let shoulder_offset = (((1. - shoulder) * k * (settings.white - junction)
            - k * shoulder * junction)
            - (1. - k) * junction)
            * bright;
        Self {
            junctions: [junction, k * bright, 0., 0.],
            toe: [toe_numerator, -toe, toe_offset, toe_denominator],
            shoulder: [
                shoulder_numerator,
                shoulder,
                shoulder_offset,
                shoulder_denominator,
            ],
            inverse_toe: [-toe_denominator, -toe, toe_offset, -toe_numerator],
            inverse_shoulder: [
                -shoulder_denominator,
                shoulder,
                shoulder_offset,
                -shoulder_numerator,
            ],
        }
    }
    pub fn map(&self, value: f32) -> f32 {
        let c = if value < self.junctions[0] {
            self.toe
        } else {
            self.shoulder
        };
        (c[0] * value + c[2]) / (c[1] * value + c[3])
    }
    /// Divide by the exposure factor separately to recover world radiance.
    pub fn inverse(&self, value: f32) -> f32 {
        let c = if value < self.junctions[1] {
            self.inverse_toe
        } else {
            self.inverse_shoulder
        };
        (c[0] * value + c[2]) / (c[1] * value + c[3])
    }
}

