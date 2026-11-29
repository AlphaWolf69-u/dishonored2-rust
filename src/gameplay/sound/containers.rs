//! Random/sequence container timing and sequence traversal.
use crate::assets::wwise::ContainerPlayback;
use crate::assets::wwise::SelectionMode;
use hashbrown::HashSet;
use std::collections::VecDeque;
pub mod continuation;
pub mod timing;

/// Playback-local cycle limit (`FUN_14111b7b0`). Step containers omit it.
#[derive(Clone, Debug)]
pub struct Loops {
    remaining: Option<u16>,
}

impl Loops {
    /// Music-playlist counter (14115b4e0): its signed, inclusive integer
    /// randomization differs from ordinary container loop modifiers.
    pub fn music(
        count: i16,
        minimum: i16,
        maximum: i16,
        mut random15: impl FnMut() -> u16,
    ) -> Self {
        let count = count as u16;
        let sampled = if count == 0 || (minimum == 0 && maximum == 0) {
            count
        } else {
            let first = (i32::from(count as i16) + i32::from(minimum)).max(1) as i16;
            let last = maximum.wrapping_add(count as i16);
            if first == last {
                count
            } else {
                (i32::from(first)
                    + i32::from(random15()) % (i32::from(last) - i32::from(first) + 1))
                    as u16
            }
        };
        Self {
            remaining: (sampled != 0).then_some(sampled),
        }
    }
    pub fn new(settings: &ContainerPlayback, mut random15: impl FnMut() -> u16) -> Self {
        let remaining = match settings.loop_count {
            0 => None,
            1 => Some(1),
            count => {
                // FUN_141118990 uses signed 16-bit modifiers and a rounded
                // MSVC rand() fraction, then the caller clamps to one cycle.
                let [min, max] = settings.loop_modifiers;
                let difference = max.wrapping_sub(min);
                let offset = if difference == 0 {
                    0
                } else {
                    (f64::from(random15())
                        * f64::from_bits(0x3f00002000400080)
                        * f64::from(difference)
                        + 0.5) as i32 as i16
                };
                let sampled = (count as i16).wrapping_add(min.wrapping_add(offset));
                Some(sampled.max(1) as u16)
            }
        };
        Self { remaining }
    }

    /// Called after a complete traversal, before selecting its next item.
    pub fn next_cycle(&mut self) -> bool {
        match self.remaining.as_mut() {
            None => true,
            Some(remaining) => {
                *remaining = remaining.saturating_sub(1);
                *remaining != 0
            }
        }
    }
}

/// `FUN_14111b290`: authored milliseconds, additive randomized milliseconds,
/// and the transition-time RTPC (whose value is expressed in seconds).
pub fn transition_ms(
    settings: &ContainerPlayback,
    rtpc_seconds: f32,
    mut random15: impl FnMut() -> u16,
) -> f32 {
    let [min, max] = settings.transition_modifiers_ms;
    let difference = max - min;
    let offset = if difference == 0.0 {
        0.0
    } else {
        (f64::from(random15()) * f64::from_bits(0x3f00002000400080) * f64::from(difference)) as f32
    };
    let time = offset + min + settings.transition_ms + rtpc_seconds * 1000.0;
    if time < 0.0 {
        0.0
    } else {
        time
    }
}

/// Sequence state starts before item zero, moving forward (14113dc40).
#[derive(Clone, Debug)]
pub struct Sequence {
    cursor: i32,
    forward: bool,
}

impl Default for Sequence {
    fn default() -> Self {
        Self {
            cursor: -1,
            forward: true,
        }
    }
}

impl Sequence {
    /// `FUN_14111ad10`: reverse playlists bounce at the endpoints without
    /// repeating them. A cycle finishes after returning to the first item.
    pub fn next(
        &mut self,
        length: usize,
        restart_backward: bool,
        loops: Option<&mut Loops>,
    ) -> Option<usize> {
        if length == 0 {
            return None;
        }
        let mut finished_cycle = false;
        if length == 1 {
            finished_cycle = self.cursor == 0;
            self.cursor = 0;
        } else if self.forward {
            if self.cursor + 1 == length as i32 {
                if restart_backward {
                    self.forward = false;
                    self.cursor -= 1;
                } else {
                    self.cursor = 0;
                    finished_cycle = true;
                }
            } else {
                self.cursor += 1;
            }
        } else if self.cursor == 0 {
            self.cursor = 1;
            self.forward = true;
            finished_cycle = true;
        } else {
            self.cursor -= 1;
        }
        if finished_cycle && loops.is_some_and(|loops| !loops.next_cycle()) {
            return None;
        }
        Some(self.cursor as usize)
    }
}

/// Selection state is shared for step containers and local to each continuous
/// playback. The cycle tracks every visited entry (14111aa00 / 141119b70).
#[derive(Clone, Debug, Default)]
pub struct Selection {
    pub sequence: Sequence,
    history: VecDeque<usize>,
    visited: HashSet<usize>,
}

impl Selection {
    /// Music JumpTo uses the authored playlist-item path (14115bda0),
    /// preserving its parent's following cursor/avoid state.
    pub fn seek_music(&mut self, index: usize, avoid_repeat: u16) {
        self.sequence.cursor = index as i32;
        self.sequence.forward = true;
        self.visited.insert(index);
        self.history.push_back(index);
        while self.history.len() > usize::from(avoid_repeat) {
            self.history.pop_front();
        }
    }
    pub fn next(
        &mut self,
        mode: SelectionMode,
        weights: &[u32],
        avoid_repeat: u16,
        restart_backward: bool,
        loops: Option<&mut Loops>,
    ) -> Option<usize> {
        self.select(
            mode,
            weights,
            avoid_repeat,
            restart_backward,
            loops,
            None,
            || rand::random_range(0u16..=32767),
        )
    }
    /// 14115c270 uses the playlist's explicit weighting flag, even when
    /// every weight equals 50000. Ordinary actors infer that flag instead.
    pub fn next_music(
        &mut self,
        mode: SelectionMode,
        weights: &[u32],
        avoid_repeat: u16,
        loops: Option<&mut Loops>,
        use_weights: bool,
        random15: impl FnMut() -> u16,
    ) -> Option<usize> {
        self.select(
            mode,
            weights,
            avoid_repeat,
            false,
            loops,
            Some(use_weights),
            random15,
        )
    }
    fn select(
        &mut self,
        mode: SelectionMode,
        weights: &[u32],
        avoid_repeat: u16,
        restart_backward: bool,
        loops: Option<&mut Loops>,
        weighted: Option<bool>,
        mut random15: impl FnMut() -> u16,
    ) -> Option<usize> {
        if weights.is_empty() {
            return None;
        }
        if mode == SelectionMode::Sequence {
            return self.sequence.next(weights.len(), restart_backward, loops);
        }
        if self.visited.len() == weights.len() {
            if loops.is_some_and(|loops| !loops.next_cycle()) {
                return None;
            }
            self.visited.clear();
        }
        // 141119b70 resolves a one-entry playlist directly, regardless of
        // its authored weight. It consumes no random draw or avoid history.
        if weights.len() == 1 {
            self.visited.insert(0);
            return Some(0);
        }
        let avoid = usize::from(avoid_repeat).min(weights.len().saturating_sub(1));
        // Shuffle always retains at least the last entry across cycles.
        let avoid = if mode == SelectionMode::Shuffle {
            avoid.max(1).min(weights.len().saturating_sub(1))
        } else {
            avoid
        };
        while self.history.len() > avoid {
            self.history.pop_front();
        }
        let eligible = |index: usize| {
            !self.history.contains(&index)
                && (mode != SelectionMode::Shuffle || !self.visited.contains(&index))
        };
        let total = weights
            .iter()
            .enumerate()
            .filter(|(index, _)| eligible(*index))
            .map(|(_, weight)| u64::from(*weight))
            .sum::<u64>();
        if total == 0 {
            return None;
        }
        // 141118eb0 enables weighted selection when any authored weight is
        // not the default 50000. 14111aa00 uses rand() % eligible-count for
        // the default case; 14113dfb0 combines two MSVC 15-bit draws for the
        // weighted case. Preserve their finite range and modulo bias.
        let weighted = weighted.unwrap_or_else(|| weights.iter().any(|&weight| weight != 50000));
        let draw = u64::from(random15());
        let mut pick = if weighted {
            (draw * 32768 + u64::from(random15())) % total
        } else {
            draw % (total / 50000) * 50000
        };
        let index = weights.iter().enumerate().position(|(index, weight)| {
            if !eligible(index) {
                return false;
            }
            if pick < u64::from(*weight) {
                true
            } else {
                pick -= u64::from(*weight);
                false
            }
        })?;
        self.visited.insert(index);
        self.history.push_back(index);
        while self.history.len() > avoid {
            self.history.pop_front();
        }
        Some(index)
    }
}
