//! Diagnostic readiness clock: the instant the benchmark reached complete
//! rendering, shared by diagnostics that count from that point.
static READY: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// The benchmark's complete-rendering point, which diagnostics count from.
pub fn mark_rendering_ready() {
    READY.get_or_init(std::time::Instant::now);
}
