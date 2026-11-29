//! Original five-group game clock (140059480–140059990).
//!
//! The platform counter and engine/CVar decisions are explicit inputs. This is
//! not a replacement of those decisions with Bevy elapsed time. The renderer's
//! gameplay view-clock transfer is implemented below; camera construction and
//! entity clock/lifecycle ownership remain separate. Numeric fixtures execute
//! the original update and transfer blocks on owned clock storage.

pub const GROUP_COUNT: usize = 5;
pub const GROUP_STRIDE: usize = 0x50;
pub const STATE_SIZE: usize = 0x1b0;
/// Native constructor step and read-only DAT_1422813c8 fixed step.
pub const DEFAULT_STEP: f32 = f32::from_bits(0x3d08_8889);

const QUANTUM: f32 = f32::from_bits(0x3c08_8889);

/// Values read at the native update's platform/engine/CVar call boundaries.
#[derive(Clone, Copy, Debug)]
pub struct ClockStepInputs {
    /// FUN_140157db0: QueryPerformanceCounter minus the platform's origin.
    pub counter_since_origin: i64,
    /// FUN_140157da0: the platform's stored QueryPerformanceFrequency.
    pub counter_frequency: i64,
    /// PTR_142274420 -> idCommonLocal vtable 141ac4d88, +0x188 ->
    /// FUN_14003fbe0: its +0x1ed8 counter equals zero. See the predicate below.
    pub variable_step: bool,
    pub force_fixed_step: i32, // g_gameFixedDt, DAT_142bc5558
    pub fixed_step: f32,       // DAT_1422813c8
    pub jitter_window: f32,    // g_physicsStepTolerance, DAT_142bc55dc
    /// Historical field name: this is observed smoothed FPS, NOT a frame cap.
    /// FUN_140044ec0 computes DAT_1425ae8f0 from the measured microseconds.
    pub rate_cap: i32,
    pub grow_step_limit: i32, // g_limitPhysicStepVariation, DAT_142bc5658
}

/// FUN_14003fbe0, idCommonLocal virtual +0x188. The common constructor
/// 14003e4c0 initializes this counter to zero. 140048940 sets it to two before
/// time-stream work; 140048a50 advances that work and decrements the counter
/// (or clears it on DAT_1425b2258), invoking/clearing +0x1ee0 on the >=2 path.
/// Those stream/transition lifecycles are not replaced by this scalar getter.
pub fn allows_variable_step(common_counter: i32) -> bool {
    common_counter == 0
}

/// Registered defaults: FUN_141355b80/141355c20/141355bd0. Configuration
/// overrides are resolved by their actual names, never by a guessed preset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockControls {
    pub force_fixed_step: i32,
    pub physics_step_tolerance: f32,
    pub limit_step_variation: i32,
}

impl Default for ClockControls {
    fn default() -> Self {
        Self {
            force_fixed_step: 0,
            physics_step_tolerance: 0.2,
            limit_step_variation: 0,
        }
    }
}

/// FUN_140157f40's cached integer QPC-to-microsecond scale. Multiplication
/// wraps before division; replacing this with Duration/floating seconds loses
/// the original integer rounding. The platform must supply a positive QPF.
#[derive(Clone, Copy, Debug, Default)]
pub struct CounterMicroseconds {
    divisor: u64,
}

impl CounterMicroseconds {
    pub fn read(&mut self, counter_since_origin: i64, frequency: i64) -> Option<u64> {
        if self.divisor == 0 {
            if frequency <= 0 {
                return None;
            }
            self.divisor = (frequency as u64).wrapping_shl(10) / 1_000_000;
        }
        (self.divisor != 0).then(|| (counter_since_origin as u64).wrapping_shl(10) / self.divisor)
    }
}

/// Numeric prefix of FUN_140044ec0. The original frame calls it before game
/// updates (FUN_1400450d0). Scheduler-mode changes and debug printing in that
/// function are separate owner actions, not implemented by this estimator.
#[derive(Clone, Copy, Debug)]
pub struct FrameTimingEstimator {
    previous_microseconds: Option<u64>,
    smoothed_microseconds: f32,
    frame_microseconds: u64,
    truncated_microseconds: i32,
    frame_rate: i32,
}

impl Default for FrameTimingEstimator {
    fn default() -> Self {
        Self {
            previous_microseconds: None,
            smoothed_microseconds: f32::from_bits(0x4682_3555),
            frame_microseconds: 0,
            truncated_microseconds: 0,
            frame_rate: 0,
        }
    }
}

impl FrameTimingEstimator {
    pub fn frame_rate(&self) -> i32 {
        self.frame_rate
    }
    pub fn frame_microseconds(&self) -> u64 {
        self.frame_microseconds
    }

    pub fn update<E>(&mut self, mut read: impl FnMut() -> Result<u64, E>) -> Result<(), E> {
        let previous = match self.previous_microseconds {
            Some(previous) => previous,
            None => {
                let previous = read()?;
                self.previous_microseconds = Some(previous);
                previous
            }
        };
        let current = read()?;
        self.frame_microseconds = current.wrapping_sub(previous);
        let signed = self.frame_microseconds as i64;
        let mut elapsed = signed as f32;
        if signed < 0 {
            elapsed += f32::from_bits(0x5f80_0000);
        }
        let tiny = f32::from_bits(0x2193_92ef);
        if f32::from_bits(elapsed.to_bits() & 0x7fff_ffff) <= tiny {
            elapsed = 0.0;
        }
        if f32::from_bits(self.smoothed_microseconds.to_bits() & 0x7fff_ffff) <= tiny {
            self.smoothed_microseconds = 0.0;
        }
        self.smoothed_microseconds = self.smoothed_microseconds * f32::from_bits(0x3f4c_cccd)
            + elapsed * f32::from_bits(0x3e4c_cccd);
        self.truncated_microseconds = truncate_i32(self.smoothed_microseconds);
        self.frame_rate = truncate_i32(1_000_000.0 / self.smoothed_microseconds + 0.5);
        self.previous_microseconds = Some(current);
        Ok(())
    }
}

/// Byte-exact owned state. Native padding/other fields survive initialization
/// and updates, instead of being silently assigned invented field meanings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameClock {
    bytes: [u8; STATE_SIZE],
}

impl GameClock {
    pub fn from_bytes(bytes: [u8; STATE_SIZE]) -> Self {
        Self { bytes }
    }
    pub fn as_bytes(&self) -> &[u8; STATE_SIZE] {
        &self.bytes
    }

    fn u32(&self, at: usize) -> u32 {
        u32::from_le_bytes(self.bytes[at..at + 4].try_into().unwrap())
    }
    fn u64(&self, at: usize) -> u64 {
        u64::from_le_bytes(self.bytes[at..at + 8].try_into().unwrap())
    }
    fn f32(&self, at: usize) -> f32 {
        f32::from_bits(self.u32(at))
    }
    fn f64(&self, at: usize) -> f64 {
        f64::from_bits(self.u64(at))
    }
    fn put32(&mut self, at: usize, value: u32) {
        self.bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    fn put64(&mut self, at: usize, value: u64) {
        self.bytes[at..at + 8].copy_from_slice(&value.to_le_bytes());
    }
    fn put_float(&mut self, at: usize, value: f32) {
        self.put32(at, value.to_bits());
    }
    fn put_double(&mut self, at: usize, value: f64) {
        self.put64(at, value.to_bits());
    }
    fn copy32(&mut self, to: usize, from: usize) {
        self.put32(to, self.u32(from));
    }
    fn copy64(&mut self, to: usize, from: usize) {
        self.put64(to, self.u64(from));
    }

    /// FUN_140059480. Writes only fields touched by the native constructor.
    pub fn initialize(&mut self) {
        self.put32(0, 0);
        for group in 0..GROUP_COUNT {
            let base = group * GROUP_STRIDE;
            for offset in [0x08, 0x18, 0x30, 0x38, 0x50] {
                self.put64(base + offset, 0);
            }
            for offset in [0x10, 0x14, 0x20, 0x48] {
                self.put_float(base + offset, 1.0);
            }
            self.put64(base + 0x24, 0x3f80_0000);
            self.put_double(base + 0x40, -1.0);
        }
        self.put32(0x198, 0);
        self.put32(0x19c, 12);
        self.put64(0x1a0, 0x0100_0000);
        self.put64(0x1a8, 0);
        self.put_double(0x18, f64::from(DEFAULT_STEP) + 0.0);
    }

    /// FUN_1400596a0; reuse the already verified raw-record getter.
    pub fn time(&self, group: usize) -> Option<f64> {
        let records = self.bytes[..GROUP_COUNT * GROUP_STRIDE]
            .as_chunks::<GROUP_STRIDE>()
            .0;
        crate::render_model::game_clock_group_time(records, group)
    }

    /// FUN_140059680.
    pub fn delta(&self, group: usize) -> Option<f32> {
        (group < GROUP_COUNT).then(|| self.f32(group * GROUP_STRIDE + 0x28))
    }

    /// GameLocal virtual+c0 (1408a89a0 -> 1410701c0) returns the same
    /// clock-owned frame marker used by reference-frame publication.
    pub fn frame_marker(&self) -> i32 { self.u32(0) as i32 }

    /// 877eb0 selects the entity's timespace through DAT_1422952d8 before
    /// calling the same 059680 delta getter. Entity timespace is not a raw
    /// clock-group index; the four entries are [3,4,2,0].
    pub fn entity_delta(&self, timespace: u32) -> Option<f32> {
        const GROUPS: [usize; 4] = [3, 4, 2, 0];
        self.delta(*GROUPS.get(timespace as usize)?)
    }

    /// Rates of that same entity timespace (DAT_1422952d8), rather than
    /// assuming every player-bound audio object belongs to world group 3.
    pub fn entity_rates(&self, timespace: u32) -> Option<[f32; 2]> {
        const GROUPS: [usize; 4] = [3, 4, 2, 0];
        self.rates(*GROUPS.get(timespace as usize)?)
    }

    /// FUN_1400596e0.
    pub fn previous_time(&self, group: usize) -> Option<f64> {
        (group < GROUP_COUNT).then(|| self.f64(group * GROUP_STRIDE + 0x08))
    }

    /// FUN_1400596c0 / FUN_140059720.
    pub fn rates(&self, group: usize) -> Option<[f32; 2]> {
        (group < GROUP_COUNT).then(|| {
            let base = group * GROUP_STRIDE;
            [self.f32(base + 0x20), self.f32(base + 0x24)]
        })
    }

    /// FUN_140059740: output order and the >= 0x34000000 change test.
    pub fn rate_change(&self, group: usize) -> Option<([f32; 2], bool)> {
        (group < GROUP_COUNT).then(|| {
            let base = group * GROUP_STRIDE;
            let current = self.f32(base + 0x24);
            let previous = self.f32(base + 0x14);
            (
                [current, previous],
                (current - previous).abs() >= f32::from_bits(0x3400_0000),
            )
        })
    }

    /// FUN_140059890. The deadline uses clock 2, not the selected clock.
    pub fn set_rate_target(
        &mut self,
        group: usize,
        value: f32,
        duration: f32,
    ) -> Result<(), String> {
        if group >= GROUP_COUNT {
            return Err(format!(
                "time group {group} outside 0..{GROUP_COUNT}"
            ));
        }
        let base = group * GROUP_STRIDE;
        self.put_float(base + 0x48, value);
        self.put_double(base + 0x40, f64::from(duration) + self.f64(0xb8));
        Ok(())
    }

    /// FUN_1400598d0; the next update consumes the one-shot +0x1a1 flag.
    pub fn set_time(&mut self, time: f64, delta: f32) {
        self.put_double(0x18, time);
        self.put_float(0x28, delta);
        self.bytes[0x1a1] = 1;
        self.put_double(0x08, time - f64::from(delta));
        for group in 1..GROUP_COUNT {
            let base = group * GROUP_STRIDE;
            self.copy64(base + 0x08, 0x08);
            self.copy64(base + 0x18, 0x18);
            self.copy32(base + 0x28, 0x28);
        }
    }

    /// FUN_140059980. Deliberately separate from the update.
    pub fn increment_frame_counter(&mut self) {
        self.put32(0, self.u32(0).wrapping_add(1));
    }

    /// FUN_1400592d0. The callback is the original virtual read/write boundary;
    /// this does not claim to implement the save file's outer format or endian
    /// conversion. Writing callbacks must leave their input fields unchanged.
    pub fn transfer_groups<E>(
        &mut self,
        writing: bool,
        mut transfer: impl FnMut(&mut [u8]) -> Result<(), E>,
    ) -> Result<(), E> {
        for group in 0..GROUP_COUNT {
            let base = 8 + group * GROUP_STRIDE;
            for (offset, size) in [
                (0, 8),
                (8, 4),
                (12, 4),
                (16, 8),
                (24, 4),
                (28, 4),
                (32, 4),
                (40, 8),
                (48, 8),
                (56, 8),
                (64, 4),
            ] {
                transfer(&mut self.bytes[base + offset..base + offset + size])?;
            }
            if !writing {
                self.copy64(base + 0x48, base + 0x10);
            }
        }
        Ok(())
    }

    /// FUN_140059780, including post-read synchronization of clocks 1 and 2.
    pub fn transfer_state<E>(
        &mut self,
        writing: bool,
        mut transfer: impl FnMut(&mut [u8]) -> Result<(), E>,
    ) -> Result<(), E> {
        transfer(&mut self.bytes[..4])?;
        self.transfer_groups(writing, &mut transfer)?;
        for (offset, size) in [(0x1a0, 1), (0x1a1, 1), (0x1a2, 1), (0x1a4, 4)] {
            transfer(&mut self.bytes[offset..offset + size])?;
        }
        if !writing {
            self.bytes[0x1a3] = 0;
            let a = self.f64(0x68);
            let b = self.f64(0xb8);
            if b <= a && a != b {
                self.copy64(0xb8, 0x68);
            } else {
                self.copy64(0x68, 0xb8);
            }
        }
        Ok(())
    }

    /// FUN_140059990. All external state is explicit; no rate, pause, or
    /// platform-clock policy is replaced by a guessed game-thread default.
    pub fn step(&mut self, input: ClockStepInputs) -> bool {
        if self.bytes[0x1a1] == 1 {
            self.bytes[0x1a1] = 0;
            return true;
        }
        let counter_time = input.counter_since_origin as f64 / input.counter_frequency as f64;
        if self.bytes[0x1a3] == 0 {
            for group in 0..GROUP_COUNT {
                let base = group * GROUP_STRIDE;
                self.copy64(base + 0x08, base + 0x18);
                self.copy32(base + 0x10, base + 0x20);
                self.copy32(base + 0x14, base + 0x24);
            }
            self.put_double(0x18, counter_time + self.f64(0x1a8));
        } else {
            self.bytes[0x1a3] = 0;
            self.put_double(0x1a8, self.f64(0x18) - counter_time);
        }
        if 0.0 <= self.f64(0x90) {
            self.put_double(0x90, -1.0);
            self.copy32(0x70, 0x98);
            self.copy32(0x74, 0x98);
        }
        if !input.variable_step || input.force_fixed_step != 0 || self.bytes[0x1a2] != 0 {
            let delta = if !input.variable_step {
                DEFAULT_STEP
            } else if input.force_fixed_step != 0 {
                input.fixed_step
            } else {
                self.f32(0x1a4)
            };
            self.put_double(0x08, self.f64(0x18) - f64::from(delta));
            self.put32(0x19c, 12);
            self.bytes[0x1a2] = 0;
        }
        self.put_float(0x28, (self.f64(0x18) - self.f64(0x08)) as f32);
        self.put_float(0x78, self.f32(0x74) * self.f32(0x28));
        self.put_double(0x68, f64::from(self.f32(0x78)) + self.f64(0x58));
        let mut unquantized = (self.f64(0x68) - self.f64(0xb8)) as f32;
        let excess = unquantized - 0.5;
        if 0.0 < excess {
            self.put_double(0x58, self.f64(0x58) - f64::from(excess));
            self.put_double(0x68, self.f64(0x68) - f64::from(excess));
            unquantized = 0.5;
        }
        for base in [0xa0, 0xf0, 0x140] {
            let deadline = self.f64(base + 0x40);
            if 0.0 <= deadline {
                if deadline <= self.f64(0x68) {
                    self.put_double(base + 0x40, -1.0);
                    self.copy32(base + 0x20, base + 0x48);
                } else {
                    let rate = self.f32(base + 0x20);
                    let fraction = self.f32(0x78) / (deadline - self.f64(0x58)) as f32;
                    self.put_float(
                        base + 0x20,
                        fraction * (self.f32(base + 0x48) - rate) + rate,
                    );
                }
            }
        }
        self.bytes[0x1a0] = u8::from(self.f32(0x160) < 1.0 || self.f32(0x110) < 1.0);
        let effective_rate = self.f32(0xc0) * self.f32(0x74);
        self.put_float(0xc4, effective_rate);
        let mut max_rate = 0.0;
        for rate in [self.f32(0x110), self.f32(0x160)] {
            if max_rate <= rate {
                max_rate = rate;
            }
        }
        let raw_steps = ((unquantized * max_rate) * effective_rate) * 120.0;
        let mut count = truncate_i32((raw_steps + 0.5).floor());
        if input.jitter_window > 0.0 && input.rate_cap > 0 {
            let expected = ((120.0 / input.rate_cap as f32) * max_rate) * effective_rate;
            if expected > 0.5 && (0.5 - expected % 1.0).abs() * 2.0 > 0.5 {
                let previous = self.u32(0x198) as i32;
                if count > previous {
                    count = truncate_i32(((raw_steps - input.jitter_window) + 0.5).floor());
                } else if count < previous {
                    count = truncate_i32(((input.jitter_window + raw_steps) + 0.5).floor());
                }
            }
        }
        count = if count < 0 {
            0
        } else {
            count.min(self.u32(0x19c) as i32).min(12)
        };
        self.put32(0x198, count as u32);
        self.put32(
            0x19c,
            if input.grow_step_limit == 0 {
                12
            } else {
                count.wrapping_add(1)
            } as u32,
        );
        self.put_float(0xc8, (count as f32 * QUANTUM) / max_rate);
        self.put_double(0xb8, f64::from(self.f32(0xc8)) + self.f64(0xa8));
        for base in [0xf0, 0x140] {
            let rate = self.f32(base + 0x20);
            let applied = if rate < f32::from_bits(0x3d4c_cccd) {
                if rate <= f32::from_bits(0x3ccc_cccd) {
                    0.0
                } else {
                    f32::from_bits(0x3d4c_cccd)
                }
            } else {
                rate
            };
            self.put_float(base + 0x24, applied * self.f32(0xc4));
            self.put_float(base + 0x28, applied * self.f32(0xc8));
            self.put_double(
                base + 0x18,
                f64::from(self.f32(base + 0x28)) + self.f64(base + 0x18),
            );
        }
        count > 0
    }
}

/// Five clocks transferred in identity order, not entity mapping [3,4,2,0].
/// FUN_1408ac710's clock loop calls 1408a8a00/1408a8980, forwarding to the
/// manager's time/delta getters. Seconds remain unchanged (including raw bits).
/// This is that clock block, NOT 8ac710's other gameplay/scope operations.
#[derive(Clone, Copy, Debug)]
pub struct GameplayViewClocks {
    times: [f64; GROUP_COUNT],
    deltas: [f32; GROUP_COUNT],
}

/// World/local shader float2 values bound by FUN_1403586a0. A float2 or
/// generated `Time2` identifier denotes (seconds, delta), NOT clock group2.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewShaderTimes {
    pub world_time: [f32; 2],
    pub local_time: [f32; 2],
}

/// FUN_140374730 initializes definition byte+4 to one; 0444c0/374e40
/// copy it to prepared view+0x39d4. This is only that constructor field,
/// not a substitute for retaining a live definition's subsequently set byte.
pub const RESET_VIEW_LOCAL_TIME_FLAG: u8 = 1;

impl GameplayViewClocks {
    /// 3586a0's time bindings (chunk_000124.c:4679..4695): worldTime uses
    /// group3. localTime uses group1 if source definition byte4 is zero,
    /// otherwise group3. No model-local offset, mapping, or clock-group2.
    /// Preserve subtraction of +0.0 before conversion, including -0.0.
    pub fn view_shader_times(&self, source_flag_04: u8) -> ViewShaderTimes {
        let pair = |group: usize| [(self.times[group] - 0.0) as f32, self.deltas[group]];
        let world_time = pair(3);
        ViewShaderTimes {
            world_time,
            local_time: if source_flag_04 == 0 {
                pair(1)
            } else {
                world_time
            },
        }
    }

    pub fn from_clock(clock: &GameClock) -> Self {
        Self {
            times: std::array::from_fn(|group| {
                clock
                    .time(group)
                    .expect("owned native clock has five groups")
            }),
            deltas: std::array::from_fn(|group| {
                clock
                    .delta(group)
                    .expect("owned native clock has five groups")
            }),
        }
    }

    /// 1408ac744..1408ac795: game-result +0..0x28 doubles, +0x28..0x3c
    /// floats. Unrelated result fields/tail are preserved.
    pub fn write_game_result(&self, destination: &mut [u8]) -> Result<(), String> {
        if destination.len() < 0x3c {
            return Err("game clock result needs 0x3c bytes".into());
        }
        for group in 0..GROUP_COUNT {
            destination[group * 8..group * 8 + 8].copy_from_slice(&self.times[group].to_le_bytes());
            let delta = 0x28 + group * 4;
            destination[delta..delta + 4].copy_from_slice(&self.deltas[group].to_le_bytes());
        }
        Ok(())
    }

    /// 14005c3a8..14005c3ed overwrites the copied camera prefix's clocks.
    /// Prefix starts at batch entry +0x30; callers pass the prefix itself.
    /// Camera/viewport/other prefix fields are NOT fabricated or cleared.
    pub fn write_view_prefix(&self, prefix: &mut [u8]) -> Result<(), String> {
        if prefix.len() < 0x44 {
            return Err("gameplay view clock prefix needs 0x44 bytes".into());
        }
        for group in 0..GROUP_COUNT {
            let time = 0x08 + group * 8;
            prefix[time..time + 8].copy_from_slice(&self.times[group].to_le_bytes());
            let delta = 0x30 + group * 4;
            prefix[delta..delta + 4].copy_from_slice(&self.deltas[group].to_le_bytes());
        }
        Ok(())
    }

    /// 140319560 reads the identity-ordered renderer snapshot after the
    /// original 35dc60/374e40 copies. Preserve double addition before f32
    /// conversion; invalid group bits are unavailable, not clamped.
    pub fn model_local_time(&self, model_offset: f32, model_flags_1c31: u8) -> Option<[f32; 2]> {
        let group = crate::render_model::model_shader_time_group(model_flags_1c31);
        Some(crate::render_model::model_shader_local_time(
            model_offset,
            *self.times.get(group)?,
            *self.deltas.get(group)?,
        ))
    }
}

// CVTTSS2SI returns INT_MIN for NaN/out-of-range; Rust's saturating cast alone
// would change the native step-count branches.
fn truncate_i32(value: f32) -> i32 {
    if value.is_nan() || !(-2_147_483_648.0..2_147_483_648.0).contains(&value) {
        i32::MIN
    } else {
        value as i32
    }
}

