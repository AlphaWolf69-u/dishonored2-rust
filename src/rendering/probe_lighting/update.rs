//! Native probe preparation (291430), sky projection (2b0370) and accumulatesh.
use super::ProbeLighting;

#[derive(Clone, Debug)]
pub struct ProbeLightingParameters {
    pub static_factor: [f32; 3],
    pub sun_factor: [f32; 3],
    pub sun_ground_color: [f32; 3],
    pub sky_zenith: [f32; 3],
    pub sky_horizon: [f32; 3],
    pub ambient: [f32; 3],
    pub multi_bounce: f32,
    pub multi_bounce_flags: u32,
}

/// The original projects 40 equal-area samples in the upper hemisphere and
/// mirrors them at the equator. Preserve that quadrature, including its small
/// nonzero order-2 result for a constant sky.
pub fn sky_zh(zenith: [f32; 3], horizon: [f32; 3]) -> [[f32; 3]; 3] {
    let pi = std::f32::consts::PI;
    let weight = (2.0 * pi) * 2.0 / 40.0;
    let c0 = (1.0 / pi).sqrt() * 0.5 * weight;
    let c2 = (5.0 / pi).sqrt() * 0.25 * weight;
    let mut out = [[0.0; 3]; 3];
    for i in 0..40 {
        let angle = (((i as f32 + 0.5) * 0.5) / 40.0).sqrt().asin() * 2.0;
        let t = (angle * 2.0) / pi;
        let z = angle.cos();
        let p2 = (z * 3.0) * z - 1.0;
        for c in 0..3 {
            let a = if zenith[c].abs() <= 1.0e-18 {
                0.0
            } else {
                zenith[c]
            };
            let b = if horizon[c].abs() <= 1.0e-18 {
                0.0
            } else {
                horizon[c]
            };
            let value = (1.0 - t) * a + b * t;
            out[0][c] += value * c0;
            out[2][c] += p2 * value * c2;
        }
    }
    out
}

/// accumulatesh::ZHSHProductSky. The middle zonal coefficient is zero.
fn sky_product(a: [[f32; 3]; 3], b: [[f32; 3]; 9]) -> [[f32; 3]; 9] {
    let mut r = [[0.0; 3]; 9];
    for c in 0..3 {
        let a0 = a[0][c];
        let a2 = a[2][c];
        let c0a0 = 0.282094792936_f32 * a0;
        let c1a2 = -0.126156626101_f32 * a2;
        r[0][c] = c0a0 * b[0][c];
        r[1][c] = b[1][c] * (c0a0 + c1a2);
        r[2][c] = (c0a0 + 0.252313259987_f32 * a2) * b[2][c];
        r[3][c] = b[3][c] * (c0a0 + c1a2);
        r[4][c] = b[4][c] * (c0a0 - 0.180223751576_f32 * a2);
        r[5][c] = b[5][c] * (c0a0 + 0.0901118757865_f32 * a2);
        r[6][c] = 0.282094792936_f32 * (b[6][c] * a0 + b[0][c] * a2);
        let t = a2 * b[6][c];
        r[0][c] += 0.282094792936_f32 * t;
        r[6][c] += 0.180223751576_f32 * t;
        r[7][c] = b[7][c] * (c0a0 + 0.0901118757865_f32 * a2);
        r[8][c] = b[8][c] * (c0a0 - 0.180223751576_f32 * a2);
    }
    r
}

pub(super) fn accumulate(probe: &ProbeLighting, p: &ProbeLightingParameters) -> [[f32; 3]; 9] {
    let s = &probe.sources;
    let prepare = |initial: [[f32; 3]; 9], bounce: [[f32; 3]; 9], flag: u32| {
        let clear = p.multi_bounce.abs() > 0.001 && p.multi_bounce < 0.0;
        let gain = if p.multi_bounce.abs() > 0.001 && p.multi_bounce_flags & flag != 0 {
            p.multi_bounce.abs()
        } else {
            0.0
        };
        std::array::from_fn::<_, 9, _>(|i| {
            std::array::from_fn::<_, 3, _>(|c| {
                let base = if clear { 0.0 } else { initial[i][c] };
                base + gain * bounce[i][c]
            })
        })
    };
    let static_sh = prepare(probe.static_lighting_sh, s.multi_bounce_static_sh, 1);
    let sun_sh = prepare(probe.filtered_sun_factor_sh, s.multi_bounce_sun_sh, 2);
    let sky_sh = prepare(
        probe.filtered_sky_occlusion_sh.map(|v| [v; 3]),
        s.multi_bounce_sky_sh,
        4,
    );
    let sky_factor = s.bounce_factors[1].map(|v| v * s.sky_scale);
    let mut zh = sky_zh(p.sky_zenith, p.sky_horizon);
    for row in &mut zh {
        for c in 0..3 {
            row[c] *= sky_factor[c];
        }
    }
    let sky = sky_product(zh, sky_sh);
    let mut result = std::array::from_fn::<_, 9, _>(|i| {
        std::array::from_fn(|c| {
            let factor_static = p.static_factor[c] * (s.lighting_scale * s.bounce_factors[3][c]);
            let factor_sun = (p.sun_factor[c] * (s.lighting_scale * s.bounce_factors[0][c]))
                * p.sun_ground_color[c];
            (factor_static * static_sh[i][c] + factor_sun * sun_sh[i][c]) + sky[i][c]
        })
    });
    for c in 0..3 {
        result[0][c] += (3.544907701811032_f32 * s.ambient_factor[c]) * p.ambient[c];
    }
    result
}

