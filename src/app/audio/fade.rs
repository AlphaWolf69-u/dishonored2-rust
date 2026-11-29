//! Linear-amplitude voice transitions (1411068e0 / 141130c50 / 141130ab0).
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy)]
pub(super) struct Envelope {
    start: u64,
    duration: u64,
    from: f32,
    to: f32,
    curve: u32,
}
impl Envelope {
    pub fn new(start: u64, duration: u64, from: f32, curve: u8) -> Self {
        // Voice transitions set bUseReciprocalCurve. Downward transitions
        // reverse complementary curves, except the two symmetric S curves.
        let curve = if curve == 3 || curve == 5 {
            curve
        } else {
            8 - curve
        };
        Self {
            start,
            duration,
            from,
            to: 0.0,
            curve: u32::from(curve),
        }
    }
    /// 1411064a0 uses the same reciprocal transition descriptor, with
    /// increasing endpoints 0 -> 1; the authored curve is not reversed.
    pub fn fade_in(start: u64, duration: u64, curve: u8) -> Self {
        Self {
            start,
            duration,
            from: 0.0,
            to: 1.0,
            curve: u32::from(curve),
        }
    }
    pub fn value(self, frame: u64) -> Option<f32> {
        let age = frame.saturating_sub(self.start);
        if age >= self.duration {
            return if self.to == 0.0 { None } else { Some(self.to) };
        }
        Some(crate::gameplay::sound::mix::interpolate(
            age as f32 / self.duration as f32,
            self.from,
            self.to,
            self.curve,
        ))
    }
    pub fn block_value(self, frame: u64) -> Option<f32> {
        let start = frame / 1024 * 1024;
        self.value(start + 1024).or_else(|| {
            (self.value(start).is_some()
                || (self.duration == 0 && start == self.start / 1024 * 1024))
                .then_some(0.0)
        })
    }
}

/// Continuation actions and their sources can share a live gain transition
/// (14111cdf0 / 14112ebe0). Updating it must reach every retained listener.
#[derive(Clone)]
pub(super) struct Transition(Arc<Mutex<Envelope>>);
impl Transition {
    pub fn new(envelope: Envelope) -> Self {
        Self(Arc::new(Mutex::new(envelope)))
    }
    pub fn snapshot(&self) -> Envelope {
        *self.0.lock().unwrap_or_else(|error| error.into_inner())
    }
    pub fn value(&self, frame: u64) -> Option<f32> {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .value(frame)
    }
    pub fn active(&self, frame: u64) -> bool {
        let envelope = self.0.lock().unwrap_or_else(|error| error.into_inner());
        frame.saturating_sub(envelope.start) < envelope.duration
    }
    /// Actions run before the transition update (1410e6800). Modifying a
    /// retained transition to zero ms (1410effb0) leaves its listeners alive
    /// until that update, including continuations due in the same block.
    pub fn action_value(&self, frame: u64) -> Option<f32> {
        let envelope = self.snapshot();
        if envelope.duration == 0 && frame == envelope.start {
            Some(envelope.from)
        } else {
            envelope.value(frame)
        }
    }
    pub fn action_active(&self, frame: u64) -> bool {
        let envelope = self.snapshot();
        frame.saturating_sub(envelope.start) < envelope.duration
            || (envelope.duration == 0 && frame == envelope.start)
    }
    pub fn stop(&self, frame: u64, duration: u64, curve: u8) {
        let mut envelope = self.0.lock().unwrap_or_else(|error| error.into_inner());
        let from = envelope.value(frame).unwrap_or(0.0);
        // Repeating the same Stop transition may shorten its remaining
        // interval, but cannot extend it (1410effb0).
        let duration = if envelope.to == 0.0 {
            duration.min(
                envelope
                    .duration
                    .saturating_sub(frame.saturating_sub(envelope.start)),
            )
        } else {
            duration
        };
        *envelope = Envelope::new(frame, duration, from, curve);
    }
}

pub(super) fn frames(milliseconds: i32, rate: u32) -> u64 {
    if milliseconds == 0 {
        return 0;
    }
    // 142427c20/c24/c30: 21-ms transition ticks, 48 kHz, 1024 output
    // samples per quantum. 141130c50 rounds duration up to whole ticks.
    let quanta = u64::from((milliseconds.wrapping_add(20) / 21) as u32);
    (quanta * 1024 * u64::from(rate) + 47_999) / 48_000
}
