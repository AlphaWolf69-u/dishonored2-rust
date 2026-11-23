//! Diagnostic only (`debug_` control): per-system timing inside PostUpdate,
//! from the `system` spans Bevy emits when built with `--features bevy/trace`.
//! `DH2_DEBUG_SYSTEM_TIMELINE=1` (with `bevy_ecs=info` in RUST_LOG) prints each
//! system's mean start, duration and end relative to the PostUpdate schedule
//! start, so the frame's serial chain of systems can be read off directly.
//! Never used for game rules; without the trace feature it records nothing.
use hashbrown::{HashMap};
use bevy::log::tracing::{
    field::{Field, Visit},
    span::{Attributes, Id},
    Subscriber,
};
use bevy::log::tracing_subscriber::{layer::Context, registry::LookupSpan, Layer};
use std::{
    collections::{},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex, OnceLock,
    },
    time::Instant,
};

pub fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("DH2_DEBUG_SYSTEM_TIMELINE").as_deref() == Ok("1"))
}

struct Name(String);
struct Entered(u64);
#[derive(Default, Clone, Copy)]
struct Stat {
    count: u64,
    duration: u64,
    start: u64,
    end: u64,
}

#[derive(Default)]
struct State {
    systems: HashMap<String, Stat>,
    frames: u64,
    frame_ns: u64,
}

static EPOCH: OnceLock<Instant> = OnceLock::new();
static IN_POST_UPDATE: AtomicBool = AtomicBool::new(false);
static POST_UPDATE_START: AtomicU64 = AtomicU64::new(0);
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
        if kind == "schedule"
            && span.extensions().get::<Name>().is_some_and(|name| name.0 == "PostUpdate")
        {
            POST_UPDATE_START.store(at, Ordering::Relaxed);
            IN_POST_UPDATE.store(true, Ordering::Release);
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
        let (Some(entered), Some(name)) = (extensions.get::<Entered>(), extensions.get::<Name>()) else {
            return;
        };
        let base = POST_UPDATE_START.load(Ordering::Relaxed);
        let mut state = STATE.lock().unwrap();
        let state = state.get_or_insert_with(State::default);
        if kind == "schedule" {
            if name.0 == "PostUpdate" {
                IN_POST_UPDATE.store(false, Ordering::Release);
                state.frames += 1;
                state.frame_ns += at - entered.0;
                if state.frames >= REPORT_FRAMES {
                    report(state);
                }
            }
            return;
        }
        if !IN_POST_UPDATE.load(Ordering::Acquire) || entered.0 < base {
            return;
        }
        let stat = state.systems.entry(name.0.clone()).or_default();
        stat.count += 1;
        stat.duration += at - entered.0;
        stat.start += entered.0 - base;
        stat.end += at - base;
    }
}

fn report(state: &mut State) {
    let frames = state.frames as f64;
    let mut rows: Vec<_> = state.systems.iter().map(|(name, stat)| (name.clone(), *stat)).collect();
    rows.sort_by_key(|(_, stat)| std::cmp::Reverse(stat.end / stat.count.max(1)));
    eprintln!(
        "SYSTEM_TIMELINE frames={} post_update_ms={:.3}",
        state.frames,
        state.frame_ns as f64 / frames / 1e6
    );
    for (name, stat) in rows {
        let count = stat.count.max(1) as f64;
        let duration = stat.duration as f64 / count / 1e6;
        if stat.duration as f64 / frames / 1e6 < 0.03 {
            continue;
        }
        eprintln!(
            "SYSTEM_TIMELINE start={:.3} dur={:.3} end={:.3} per_frame={:.3} runs={:.2} {}",
            stat.start as f64 / count / 1e6,
            duration,
            stat.end as f64 / count / 1e6,
            stat.duration as f64 / frames / 1e6,
            stat.count as f64 / frames,
            name
        );
    }
    *state = State::default();
}
