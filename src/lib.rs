//! Shared original-data formats, verified engine rules and client integration.
// GPU-backed asset transactions require deeper Send/Sync trait evaluation.
#![cfg_attr(feature = "game", recursion_limit = "256")]
pub mod colour;
pub mod flash;
pub mod float;
mod sorting;
pub mod storage;
pub use assets::archive;
pub use assets::bmd6;
pub use assets::bmodel;
pub use assets::bprobe;
pub use assets::edge_animation;
pub use assets::edge_skeleton;
pub use assets::entities;
pub use assets::physworld;
pub use assets::pnetwork;
pub use assets::shader_cache;
pub use assets::texture;
pub use assets::world_mesh;
pub use gameplay::game_clock;
#[cfg(feature = "game")]
pub use gameplay::game_clock_runtime;
pub use gameplay::navigation;
#[cfg(feature = "game")]
pub use platform::frame_profile;
pub use platform::game_settings;
pub use platform::worker_topology;
#[cfg(feature = "game")]
pub use rendering::bevy_backend::auto_exposure;
#[cfg(feature = "game")]
pub use rendering::bevy_backend::camera_projection;
#[cfg(feature = "game")]
pub use rendering::bevy_backend::coarse_depth;
#[cfg(feature = "game")]
pub use rendering::bevy_backend::screen_shadow_pass;
#[cfg(feature = "game")]
pub use rendering::bevy_backend::screen_shadow_pipeline;
#[cfg(feature = "game")]
pub use rendering::bevy_backend::shadow_depth_copy;
#[cfg(feature = "game")]
pub use rendering::bevy_backend::shadow_pass;
#[cfg(feature = "game")]
pub use rendering::bevy_backend::shadow_pipeline;
#[cfg(feature = "game")]
pub use rendering::bevy_backend::shadow_sampling;
#[cfg(feature = "game")]
pub use rendering::bevy_backend::surface_gpu;
#[cfg(feature = "game")]
pub use rendering::bevy_backend::tiled_lighting_gpu;
pub use rendering::material;
pub use rendering::material_surface;
pub use rendering::probe_lighting;
pub use rendering::render_light;
pub use rendering::render_model;
pub use rendering::render_program;
pub use rendering::render_resource;
pub use rendering::render_shadow;
pub use rendering::render_state;
pub use rendering::shadow_receiver;
pub use rendering::shadows::local_caster_query;
pub use rendering::shadows::local_shadow_cache;
pub use rendering::tiled_lighting;
pub use visibility::tome;
#[cfg(feature = "game")]
pub mod app;
pub mod assets;
pub mod gameplay;
pub mod loading;

#[cfg(feature = "debug_allocations")]
#[global_allocator]
static ALLOCATOR: platform::allocation_tags::TaggedAllocator =
    platform::allocation_tags::TaggedAllocator;
mod noise;
pub mod platform;
pub mod random;
pub mod rendering;
pub mod visibility;

/// Whether environment variable `$name` equals `$value`, read once per call
/// site (debug and diagnostic switches do not change while the game runs; a
/// per-frame `std::env::var` costs a process-wide lock and a UTF-16 lookup).
#[macro_export]
macro_rules! env_is {
    ($name:literal, $value:literal) => {{
        static VALUE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *VALUE.get_or_init(|| std::env::var($name).as_deref() == Ok($value))
    }};
}

/// Whether environment variable `$name` is set, read once per call site.
#[macro_export]
macro_rules! env_present {
    ($name:literal) => {{
        static VALUE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *VALUE.get_or_init(|| std::env::var_os($name).is_some())
    }};
}
