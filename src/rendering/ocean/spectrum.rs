//! Initial H0/Omega data from 1402fa690; no GPU resources or global CRT state.
use crate::float::pack_half_truncated as spectrum_half;

#[derive(Clone, Copy, Debug)]
pub struct WaveSpectrumParameters {
    pub wind: [f32; 2],
    pub amplitude: f32,
    pub wind_speed: f32,
    pub opposite_wind_attenuation: f32,
    pub domain_length: f32,
    /// Owner+1c divides speed²/gravity to obtain the short-wave damping length.
    pub short_wave_divisor: f32,
}

fn random(state: &mut u32) -> u32 {
    *state = state.wrapping_mul(0x343fd).wrapping_add(0x269ec3);
    (*state >> 16) & 0x7fff
}

fn gaussian(state: &mut u32) -> f32 {
    let u = (random(state) as f32 / 32767.0).max(f32::from_bits(0x3586_37bd));
    let v = random(state) as f32 / 32767.0;
    let radius = (u.ln() * -2.0).sqrt();
    let mut angle = f32::from_bits(0x40c9_0fdb) * v;
    if angle < 0.0 || angle >= f32::from_bits(0x40c9_0fdb) {
        angle -= (angle * f32::from_bits(0x3e22_f983)).floor() * f32::from_bits(0x40c9_0fdb);
    }
    angle.cos() * radius
}

/// Fill the (size+1)² active cells with row stride size+4, leaving the other
/// three columns untouched, just as the source allocator-backed upload does.
/// Returns the final CRT-compatible random state after the source's seed-zero run.
pub fn initialize_wave_spectrum(
    size: u32,
    parameters: WaveSpectrumParameters,
    h0: &mut [[u16; 2]],
    omega: &mut [u16],
) -> Result<u32, String> {
    let stride = (size as usize)
        .checked_add(4)
        .ok_or("wave spectrum stride overflow")?;
    let rows = (size as usize)
        .checked_add(1)
        .ok_or("wave spectrum row count overflow")?;
    let required = stride
        .checked_mul(rows)
        .ok_or("wave spectrum allocation overflow")?;
    if h0.len() < required || omega.len() < required {
        return Err("wave spectrum buffers are smaller than the padded grid".into());
    }
    let gravity = f32::from_bits(0x411c_f5c3);
    let amplitude = parameters.amplitude * f32::from_bits(0x3a83_126f);
    let mut state = 0;
    for y in 0..=size {
        let ky = (y as f32 - size as f32 * 0.5)
            * (f32::from_bits(0x40c9_0fdb) / parameters.domain_length);
        let ky_squared = ky * ky;
        for x in 0..=size {
            let kx = (x as f32 - size as f32 * 0.5)
                * (f32::from_bits(0x40c9_0fdb) / parameters.domain_length);
            let square = kx * kx + ky_squared;
            let strength = if kx == 0.0 && ky == 0.0 {
                0.0
            } else {
                let length = parameters.wind_speed * parameters.wind_speed / gravity;
                let damping = length / parameters.short_wave_divisor;
                let dot = parameters.wind[0] * kx + parameters.wind[1] * ky;
                let mut power = (-1.0 / (length * length * square)).exp() * amplitude;
                power /= square * square * square;
                power *= dot * dot;
                if dot < 0.0 {
                    power *= parameters.opposite_wind_attenuation;
                }
                ((-(square * damping * damping)).exp() * power).sqrt()
            };
            let index = y as usize * stride + x as usize;
            let scale = f32::from_bits(0x3f35_04f3);
            h0[index] = [
                spectrum_half(gaussian(&mut state) * strength * scale),
                spectrum_half(gaussian(&mut state) * strength * scale),
            ];
            omega[index] = spectrum_half((square.sqrt() * gravity).sqrt());
        }
    }
    Ok(state)
}

