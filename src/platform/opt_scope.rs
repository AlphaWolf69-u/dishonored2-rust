//! Diagnostics-only timing for the exact regions changed by optimization probes.
//!
//! The recorder is disabled unless `DH2_OPT_SCOPE_PROFILE=1`. It adds the same
//! boundary overhead to the control and candidate arms and reports aggregate
//! calls, total time per measured frame, mean invocation time, and the largest
//! invocation after the existing system-timeline window closes.

use std::{
    collections::BTreeMap,
    sync::{Mutex, OnceLock},
    time::Instant,
};

#[derive(Default, Clone, Copy)]
struct Stat {
    calls: u64,
    total_ns: u128,
    max_ns: u64,
}

static ENABLED: OnceLock<bool> = OnceLock::new();
static STATS: Mutex<BTreeMap<&'static str, Stat>> = Mutex::new(BTreeMap::new());

pub fn enabled() -> bool {
    *ENABLED.get_or_init(|| crate::env_is!("DH2_OPT_SCOPE_PROFILE", "1"))
}

pub struct Scope {
    name: &'static str,
    started: Option<Instant>,
}

pub fn scope(name: &'static str) -> Scope {
    Scope {
        name,
        started: enabled().then(Instant::now),
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        let Some(started) = self.started else {
            return;
        };
        let elapsed = started.elapsed().as_nanos();
        let elapsed_u64 = elapsed.min(u64::MAX as u128) as u64;
        let mut stats = STATS.lock().expect("optimization scope recorder poisoned");
        let stat = stats.entry(self.name).or_default();
        stat.calls = stat.calls.saturating_add(1);
        stat.total_ns = stat.total_ns.saturating_add(elapsed);
        stat.max_ns = stat.max_ns.max(elapsed_u64);
    }
}

pub fn report(frames: u64) {
    if !enabled() || frames == 0 {
        return;
    }
    let mut stats = STATS.lock().expect("optimization scope recorder poisoned");
    for (name, stat) in stats.iter() {
        let calls = stat.calls.max(1) as f64;
        eprintln!(
            "OPT_SCOPE frames={} name={} calls={} total_ms={:.6} per_frame_ms={:.6} mean_us={:.3} max_us={:.3}",
            frames,
            name,
            stat.calls,
            stat.total_ns as f64 / 1e6,
            stat.total_ns as f64 / frames as f64 / 1e6,
            stat.total_ns as f64 / calls / 1e3,
            stat.max_ns as f64 / 1e3,
        );
    }
    stats.clear();
}
