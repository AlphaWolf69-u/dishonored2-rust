//! Diagnostic only (`debug_` control): per-system timing inside the main
//! world's frame schedules (First, PreUpdate, Update, PostUpdate, Last), from
//! the `system` spans Bevy emits when built with `--features bevy/trace`.
//! `DH2_DEBUG_SYSTEM_TIMELINE=1` (with `bevy_ecs=info` in RUST_LOG) prints each
//! system's mean and maximum duration plus its mean start and end relative to
//! its schedule's start, so the frame's serial chains and worst spikes can be
//! read off directly. Never used for game rules; without the trace feature it
//! records nothing.
use std::{
    sync::{
        atomic::{AtomicU64, AtomicUsize, Ordering},
        Mutex, OnceLock,
    },
    time::Instant,
};

use bevy::log::{
    tracing::{
        field::{Field, Visit},
        span::{Attributes, Id},
        Subscriber,
    },
    tracing_subscriber::{layer::Context, registry::LookupSpan, Layer},
};

pub fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| crate::env_is!("DH2_DEBUG_SYSTEM_TIMELINE", "1"))
}

/// The main-world frame schedules that are timed, in frame order.
const SCHEDULES: [&str; 6] = [
    "First",
    "PreUpdate",
    "Update",
    "PostUpdate",
    "Last",
    "ExtractSchedule",
];
const NONE: usize = usize::MAX;

struct Name(String);
struct Entered(u64);
#[derive(Default, Clone, Copy)]
struct Stat {
    count: u64,
    duration: u64,
    maximum: u64,
    start: u64,
    end: u64,
}

#[derive(Default)]
struct State {
    systems: hashbrown::HashMap<(usize, String), Stat>,
    frames: u64,
    schedule_ns: [u64; 6],
    schedule_max_ns: [u64; 6],
}

static EPOCH: OnceLock<Instant> = OnceLock::new();
/// Index into SCHEDULES of the schedule currently running, or NONE.
static CURRENT: AtomicUsize = AtomicUsize::new(NONE);
static SCHEDULE_START: AtomicU64 = AtomicU64::new(0);
static STATE: Mutex<Option<State>> = Mutex::new(None);
const REPORT_FRAMES: u64 = 300;

fn now() -> u64 {
    EPOCH.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

struct NameVisitor<'a>(&'a mut Option<String>);
impl Visit for NameVisitor<'_> {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "name" {
            *self.0 = Some(value.to_owned());
        }
    }
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "name" {
            *self.0 = Some(format!("{value:?}"));
        }
    }
}

pub struct SystemTimeline;

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for SystemTimeline {
    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        let kind = attrs.metadata().name();
        if kind != "system" && kind != "schedule" {
            return;
        }
        let mut name = None;
        attrs.record(&mut NameVisitor(&mut name));
        if let (Some(name), Some(span)) = (name, ctx.span(id)) {
            span.extensions_mut().insert(Name(name));
        }
    }
    fn on_enter(&self, id: &Id, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(id) else { return };
        let kind = span.metadata().name();
        if kind != "system" && kind != "schedule" {
            return;
        }
        let at = now();
        if kind == "schedule" {
            let index = span
                .extensions()
                .get::<Name>()
                .and_then(|name| SCHEDULES.iter().position(|label| *label == name.0));
            if let Some(index) = index {
                SCHEDULE_START.store(at, Ordering::Relaxed);
                CURRENT.store(index, Ordering::Release);
            }
        }
        let mut extensions = span.extensions_mut();
        extensions.remove::<Entered>();
        extensions.insert(Entered(at));
    }
    fn on_exit(&self, id: &Id, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(id) else { return };
        let kind = span.metadata().name();
        if kind != "system" && kind != "schedule" {
            return;
        }
        let at = now();
        let extensions = span.extensions();
        let (Some(entered), Some(name)) = (extensions.get::<Entered>(), extensions.get::<Name>())
        else {
            return;
        };
        let mut state = STATE.lock().unwrap_or_else(|error| error.into_inner());
        let state = state.get_or_insert_with(State::default);
        if kind == "schedule" {
            if let Some(index) = SCHEDULES.iter().position(|label| *label == name.0) {
                CURRENT.store(NONE, Ordering::Release);
                state.schedule_ns[index] += at - entered.0;
                state.schedule_max_ns[index] = state.schedule_max_ns[index].max(at - entered.0);
                if index == 3 {
                    state.frames += 1;
                    if state.frames >= REPORT_FRAMES {
                        report(state);
                    }
                }
            }
            return;
        }
        let current = CURRENT.load(Ordering::Acquire);
        let base = SCHEDULE_START.load(Ordering::Relaxed);
        if current == NONE || entered.0 < base {
            return;
        }
        let stat = state.systems.entry((current, name.0.clone())).or_default();
        stat.count += 1;
        let duration = at - entered.0;
        stat.duration += duration;
        stat.maximum = stat.maximum.max(duration);
        stat.start += entered.0 - base;
        stat.end += at - base;
    }
}

fn report(state: &mut State) {
    let frames = state.frames as f64;
    eprintln!(
        "SYSTEM_TIMELINE frames={} post_update_ms={:.3} schedules_ms={}",
        state.frames,
        state.schedule_ns[3] as f64 / frames / 1e6,
        SCHEDULES
            .iter()
            .zip(state.schedule_ns)
            .zip(state.schedule_max_ns)
            .map(|((label, ns), maximum)| format!(
                "{label}:{:.3}/max{:.3}",
                ns as f64 / frames / 1e6,
                maximum as f64 / 1e6
            ))
            .collect::<Vec<_>>()
            .join(",")
    );
    let mut rows: Vec<_> = state
        .systems
        .iter()
        .map(|(key, stat)| (key.clone(), *stat))
        .collect();
    rows.sort_by_key(|((schedule, _), stat)| {
        (*schedule, std::cmp::Reverse(stat.end / stat.count.max(1)))
    });
    for ((schedule, name), stat) in rows {
        let count = stat.count.max(1) as f64;
        if stat.duration as f64 / frames / 1e6 < 0.005 {
            continue;
        }
        eprintln!(
            "SYSTEM_TIMELINE schedule={} start={:.3} dur={:.3} max={:.3} end={:.3} per_frame={:.3} runs={:.2} {}",
            SCHEDULES[schedule],
            stat.start as f64 / count / 1e6,
            stat.duration as f64 / count / 1e6,
            stat.maximum as f64 / 1e6,
            stat.end as f64 / count / 1e6,
            stat.duration as f64 / frames / 1e6,
            stat.count as f64 / frames,
            name
        );
    }
    *state = State::default();
}
