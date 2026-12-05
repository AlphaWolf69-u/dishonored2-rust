//! hknp per-motion deactivation: the motion-properties profile (140c9f230),
//! the 32-byte motion state (140ce90e0) and the final integrator's stillness
//! check (140ce91c0). Group decisions live with the world that owns the
//! constraint links (140cdc150).
use super::constraint_solver::reciprocal;
#[path = "deactivation/islands.rs"]
mod islands;
pub(crate) use islands::ActivationNotifyProgress;
pub use islands::{BodyActivationCommand, DeactivatedIsland, DeactivationWorld, IslandCacheLink};
#[path = "deactivation/contacts.rs"]
mod contacts;
pub use contacts::prepare_contacts;

fn rsqrt_estimate(value: f32) -> f32 {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::{_mm_cvtss_f32, _mm_rsqrt_ss, _mm_set_ss};
        unsafe { _mm_cvtss_f32(_mm_rsqrt_ss(_mm_set_ss(value))) }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        1. / value.sqrt()
    }
}

fn rcp_estimate(value: f32) -> f32 {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::{_mm_cvtss_f32, _mm_rcp_ss, _mm_set_ss};
        unsafe { _mm_cvtss_f32(_mm_rcp_ss(_mm_set_ss(value))) }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        1. / value
    }
}

/// CVTTPS2DQ followed by the XOR with `2^31 <= v`: overflow saturates up.
fn truncate(value: f32) -> i32 {
    let limit = 2_147_483_648f32;
    if value >= limit {
        i32::MAX
    } else if value.is_nan() || value < -limit {
        i32::MIN
    } else {
        value as i32
    }
}

fn exponent(value: f32) -> u8 {
    (value.to_bits() >> 23) as u8
}

/// Motion properties +0x28..+0x3c.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeactivationProfile {
    pub linear_squared: f32,
    pub angular_squared: f32,
    pub inverse_scale: f32,
    pub coherence_high: i16,
    pub coherence_low: i16,
    pub checks: u8,
    pub slow: u8,
    pub still: u8,
    pub spike_margin: u8,
    pub spike: u8,
}

impl DeactivationProfile {
    /// 140c9f230 followed by 140c9f320(…, .8125, -.8, 3, .016).
    pub fn new(linear: f32, angular: f32, checks: u8) -> Self {
        let mut angular = angular * f32::from_bits(0x3ea2_f983);
        let limit = f32::from_bits(0x3f19_999a);
        if limit <= angular {
            angular = limit;
        }
        let mut threshold = linear * 20. * f32::from_bits(0x3d0f_5c29);
        let shift = 4i32 - checks as i32;
        if shift >= 0 {
            threshold *= (1i32 << (shift & 31)) as f32;
        }
        let still = exponent(threshold * threshold);
        let half = threshold * 0.5;
        let mut profile = Self {
            linear_squared: linear * linear,
            angular_squared: angular * angular,
            inverse_scale: 1. / (linear * 20.),
            coherence_high: 0,
            coherence_low: 0,
            checks,
            slow: 0,
            still,
            spike_margin: 0,
            spike: 0,
        };
        profile.set_coherence(
            half,
            f32::from_bits(0x3f50_0000),
            f32::from_bits(0xbf4c_cccd),
            3,
            f32::from_bits(0x3c83_126f),
        );
        profile
    }

    /// c9f320's complete update, retaining the stillness exponent and checks.
    pub fn set_coherence(&mut self, slow: f32, high: f32, low: f32, margin: u8, spike: f32) {
        use crate::float::{multiply, truncate_i64};
        let quantum = f32::from_bits(0x46ff_fe00);
        self.slow = exponent(multiply(slow, slow)).min(self.still);
        self.coherence_high = truncate_i64(multiply(high, quantum)) as i16;
        self.coherence_low = truncate_i64(multiply(low, quantum)) as i16;
        self.spike_margin = margin.wrapping_mul(2);
        self.spike = exponent(multiply(spike, spike));
    }
}

impl Default for DeactivationProfile {
    /// c9f050 -> 140c9f230(DAT_141ab3814 = .05, DAT_141ec4664 = pi/20, 4);
    /// every live Dust profile carries these values.
    fn default() -> Self {
        Self::new(f32::from_bits(0x3d4c_cccd), f32::from_bits(0x3e20_d97c), 4)
    }
}

/// hknpDeactivationState activation mode (+0xe): 140c87ca0 sets it.
pub const MODE_DEACTIVATE: u8 = 0;
pub const MODE_ALWAYS_ACTIVE: u8 = 1;
pub const MODE_KEEP_DEACTIVATED: u8 = 2;

/// The 32-byte state at deactivation manager +0x348 (one per motion).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionDeactivation(pub [u8; 32]);

fn position_scale(profile: &DeactivationProfile) -> (f32, f32) {
    let inverse = reciprocal(profile.inverse_scale);
    (inverse, inverse * f32::from_bits(0x3a80_0000))
}

fn quantize_position(center: [f32; 4], profile: &DeactivationProfile) -> u32 {
    let scale = 1024. * profile.inverse_scale;
    let q: [u32; 3] = std::array::from_fn(|i| truncate(scale * center[i]) as u32 & 0x3ff);
    q[0] | q[1] << 10 | q[2] << 20
}

fn quantize_orientation(orientation: [f32; 4]) -> [u8; 4] {
    let scale = reciprocal(f32::from_bits(0x3f8c_cccd)) * 128.;
    orientation.map(|q| {
        truncate(q * scale)
            .wrapping_add(127)
            .clamp(i16::MIN as i32, i16::MAX as i32)
            .clamp(0, 255) as u8
    })
}

impl MotionDeactivation {
    /// 140ce90e0(state, motionId & 3, mode).
    pub fn new(motion_id: u32, mode: u8) -> Self {
        // Unwritten bytes are host backing only. The constructor's zero counter
        // prevents history controls being consumed before their first reset.
        let mut state = Self([0; 32]);
        state.initialize(motion_id, mode);
        state
    }
    pub fn initialize(&mut self, motion_id: u32, mode: u8) {
        self.0[0..4].fill(0);
        self.0[4..8].copy_from_slice(&quantize_orientation([0., 0., 0., 1.]));
        self.0[10] = (motion_id & 3) as u8;
        self.0[11] = 0;
        self.0[14] = mode;
        self.0[16..20].copy_from_slice(&(-1i32).to_le_bytes());
    }
    pub fn mode(&self) -> u8 {
        self.0[14]
    }
    pub fn set_mode(&mut self, mode: u8) {
        self.0[14] = mode;
    }
    pub fn island(&self) -> i32 {
        i32::from_le_bytes(self.0[16..20].try_into().unwrap())
    }
    pub fn set_island(&mut self, island: i32) {
        self.0[16..20].copy_from_slice(&island.to_le_bytes());
    }
    /// 140c91230 activation: a counter of 0xff ("never") is kept.
    pub fn restart(&mut self) {
        if self.0[11] != 0xff {
            self.0[11] = 0;
        }
    }

    fn requantize(
        &mut self,
        center: [f32; 4],
        orientation: [f32; 4],
        profile: &DeactivationProfile,
    ) {
        self.0[0..4].copy_from_slice(&quantize_position(center, profile).to_le_bytes());
        self.0[4..8].copy_from_slice(&quantize_orientation(orientation));
    }

    /// 140ce91c0 after the final integration of an active motion. `linear` is
    /// the new motion +0x60 velocity, `previous` the velocity before it.
    /// Returns the candidate bit the group decision consumes.
    pub fn check(
        &mut self,
        center: [f32; 4],
        orientation: [f32; 4],
        linear: [f32; 4],
        previous: [f32; 4],
        profile: &DeactivationProfile,
    ) -> bool {
        let s = &mut self.0;
        let mut counter = s[11] as u32;
        if counter == 0xff {
            return false;
        }
        let mut frame = s[10] as u32 + 1;
        let full = profile.checks.wrapping_shl(2) as u32;
        let mut interval = 4u32;
        let mut level = 0u32;
        if counter != 0 {
            let square = linear.map(|v| v * v);
            let speed = (square[1] + square[0]) + square[2];
            level = ((counter - 1) >> 2).min(profile.checks as u32);
            interval = 4 << level;
            let restart = frame - 1 == interval * 2;
            let magnitude = (speed.to_bits() & 0x7f80_0000) >> 23;
            if !(speed == 0. || speed.is_nan()) {
                let inverse = rsqrt_estimate(speed);
                let past = previous.map(|v| v * v);
                let past = (past[1] + past[0]) + past[2];
                let past_inverse = if past <= 0. { 0. } else { rsqrt_estimate(past) };
                let c: [f32; 3] =
                    std::array::from_fn(|i| (past_inverse * previous[i]) * (linear[i] * inverse));
                let cosine = (c[1] + c[0]) + c[2];
                let samples = (16i32 << level) as f32;
                let t = f32::from_bits(0x46ff_fe00) * (cosine * rcp_estimate(samples)) + 0.5;
                let old = i16::from_le_bytes([s[8], s[9]]) as i32;
                let sum = old
                    .wrapping_add(truncate(t))
                    .clamp(i16::MIN as i32, i16::MAX as i32);
                s[8..10].copy_from_slice(&(sum as i16).to_le_bytes());
            }
            let slot = (((counter - 1) >> 1) & 1) as usize;
            let mut current = s[12 + slot] as u32;
            let other = s[13 - slot] as u32;
            if counter <= full {
                current = if restart {
                    magnitude
                } else {
                    current.max(magnitude)
                };
            }
            if counter > 2
                && magnitude > profile.spike as u32
                && magnitude > profile.spike_margin as u32 + other
            {
                counter = 0;
            }
            s[12 + slot] = current as u8;
        }
        if frame & (interval - 1) == 0 {
            let reset = 'test: {
                let packed = u32::from_le_bytes(s[0..4].try_into().unwrap());
                let (inverse, unit) = position_scale(profile);
                let scale = 1024. * profile.inverse_scale;
                let reference = [packed & 0x3ff, packed >> 10 & 0x3ff, packed >> 20 & 0x3ff];
                let d: [f32; 3] = std::array::from_fn(|i| {
                    let current = (truncate(center[i] * scale) as u32 & 0x3ff) as i32 as f32 * unit;
                    let d = (reference[i] as i32 as f32 * unit - current).abs();
                    if d < inverse * 0.5 {
                        d
                    } else {
                        inverse - d
                    }
                });
                let d = d.map(|v| v * v);
                if (d[1] + d[0]) + d[2] > profile.linear_squared {
                    break 'test true;
                }
                let tenths = f32::from_bits(0x3f8c_cccd);
                let unpack = reciprocal(128.) * tenths;
                let pack = reciprocal(tenths) * 128.;
                let e: [f32; 4] = std::array::from_fn(|i| {
                    let current = truncate(orientation[i] * pack) as f32 * unpack;
                    let e = (s[4 + i] as i32 - 127) as f32 * unpack - current;
                    e * e
                });
                if (e[3] + e[1]) + (e[2] + e[0]) > profile.angular_squared {
                    break 'test true;
                }
                if counter == 0 {
                    s[8..10].fill(0);
                    s[12..14].fill(0);
                    frame = 0;
                } else if counter & 3 == 0 {
                    let slow = s[12] < profile.slow && s[13] < profile.slow;
                    let still = s[12] < profile.still && s[13] < profile.still;
                    let coherence = i16::from_le_bytes([s[8], s[9]]) as i32;
                    let high = 0x7fff - ((0x7fff - profile.coherence_high as i32) >> level);
                    if coherence > high {
                        if counter == full && !still {
                            break 'test true;
                        }
                    } else if coherence < profile.coherence_low as i32 || slow {
                        counter = full;
                    }
                    let (c, o) = (
                        quantize_position(center, profile),
                        quantize_orientation(orientation),
                    );
                    s[0..4].copy_from_slice(&c.to_le_bytes());
                    s[4..8].copy_from_slice(&o);
                    frame = 0;
                    s[12] = if counter < full { 0 } else { s[13] };
                    s[8..10].fill(0);
                }
                counter = (counter + 1).min(0xfe);
                false
            };
            if reset {
                self.requantize(center, orientation, profile);
                counter = 0;
            }
        }
        let s = &mut self.0;
        s[10] = frame as u8;
        s[11] = counter as u8;
        (counter & 0xff) as i32 > profile.checks as i32 * 4
    }
}

use super::body_storage::BodyStorage;

/// c92970 queues the complete circular attachment ring in its existing order.
/// Repeated requests append again; the deactivation processor owns consumption.
pub fn queue_attached_bodies(
    bodies: &BodyStorage,
    first: u32,
    pending: &mut Vec<u32>,
) -> Result<(), String> {
    let mut id = first;
    for _ in 0..bodies.capacity() {
        let body = bodies
            .get(id)
            .ok_or("deactivation attachment ring contains a stale body ID")?;
        pending.push(id);
        id = body.next_attached_body_id;
        if id == first {
            return Ok(());
        }
    }
    Err("deactivation attachment ring does not close".into())
}
impl MotionDeactivation {
    /// cd8290 appends to the motion's assigned island in arrival order. An
    /// unassigned motion does nothing; duplicates are retained by the source.
    pub fn register_body(
        &self,
        islands: &mut [Option<DeactivatedIsland>],
        body_id: u32,
    ) -> Result<(), String> {
        if self.island() != -1 {
            islands
                .get_mut(self.island() as usize)
                .and_then(Option::as_mut)
                .ok_or("deactivation island index exceeds world storage")?
                .bodies
                .push(body_id);
        }
        Ok(())
    }
}
