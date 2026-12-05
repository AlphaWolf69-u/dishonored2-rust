//! Shared original-data formats, verified engine rules and client integration.
// GPU-backed asset transactions require deeper Send/Sync trait evaluation.
#![cfg_attr(feature = "game", recursion_limit = "256")]
// These expectations cover deliberate representation choices in the reverse-
// engineered engine boundary. They are kept explicit so removing the last
// occurrence makes the build fail instead of silently widening a suppression.
#![expect(
    clippy::too_many_arguments,
    reason = "Engine and ECS callback signatures mirror native ABI boundaries."
)]
#![expect(
    clippy::neg_cmp_op_on_partial_ord,
    reason = "Floating-point comparisons preserve native NaN behavior."
)]
#![expect(
    clippy::needless_borrow,
    reason = "Explicit borrows preserve parser and ECS lifetime boundaries."
)]
#![expect(
    clippy::type_complexity,
    reason = "Query and callback types encode the native data flow directly."
)]
#![expect(
    clippy::needless_range_loop,
    reason = "Fixed-lane loops preserve byte and SIMD ordering."
)]
#![expect(
    clippy::chunks_exact_to_as_chunks,
    reason = "Parser slices retain explicit byte alignment and remainder handling."
)]
#![expect(
    clippy::excessive_precision,
    reason = "Constants preserve recovered floating-point operation values."
)]
#![expect(
    clippy::manual_is_multiple_of,
    reason = "Bit-level divisibility checks preserve recovered integer behavior."
)]
#![expect(
    clippy::drop_non_drop,
    reason = "Explicit drops delimit ECS and callback borrows at native phase boundaries."
)]
#![expect(
    clippy::assign_op_pattern,
    reason = "Expanded assignments preserve recovered evaluation order."
)]
#![expect(
    clippy::collapsible_if,
    reason = "Staged guards mirror native admission phases."
)]
#![expect(
    clippy::field_reassign_with_default,
    reason = "Diagnostic snapshots are filled in the same order as native writes."
)]
#![expect(
    clippy::large_enum_variant,
    reason = "Payload variants retain native inline storage layout."
)]
#![expect(
    clippy::if_same_then_else,
    reason = "Duplicate branches preserve explicit native state cases."
)]
#![expect(
    clippy::question_mark,
    reason = "Some parser branches retain their explicit error-state transitions."
)]
#![expect(
    clippy::unnecessary_sort_by,
    reason = "Comparator closures preserve recovered ordering rules."
)]
#![expect(
    clippy::redundant_closure,
    reason = "Closures retain callback ownership boundaries."
)]
#![expect(
    clippy::unnecessary_cast,
    reason = "Explicit casts document recovered field widths."
)]
#![expect(
    clippy::manual_range_contains,
    reason = "Range tests preserve native inclusive and NaN behavior."
)]
#![expect(
    clippy::needless_lifetimes,
    reason = "Explicit lifetimes document borrowed engine records."
)]
#![expect(
    clippy::unnecessary_map_or,
    reason = "Map branches retain explicit missing-resource behavior."
)]
#![expect(
    clippy::manual_clamp,
    reason = "Clamp branches preserve native NaN and endpoint behavior."
)]
#![expect(
    clippy::derivable_impls,
    reason = "Manual defaults document serialized zero state."
)]
#![expect(
    clippy::manual_div_ceil,
    reason = "Integer arithmetic preserves recovered overflow semantics."
)]
#![expect(
    clippy::needless_borrows_for_generic_args,
    reason = "Borrowing documents parser ownership transfer."
)]
#![expect(
    clippy::doc_lazy_continuation,
    reason = "Reverse-engineering notes retain their source formatting."
)]
#![expect(
    clippy::neg_multiply,
    reason = "Expanded multiplication preserves native operation order."
)]
#![expect(
    clippy::print_literal,
    reason = "Diagnostic output preserves the native trace format."
)]
#![expect(
    clippy::needless_option_as_deref,
    reason = "Option views retain the owner API's borrow shape."
)]
#![expect(
    clippy::new_without_default,
    reason = "Constructors require validated native resources."
)]
#![expect(
    clippy::iter_cloned_collect,
    reason = "Collection copies preserve the source container's ordering."
)]
#![expect(
    clippy::explicit_auto_deref,
    reason = "Explicit dereferences document shared owner access."
)]
#![expect(
    clippy::box_collection,
    reason = "Boxed collections match the native ownership boundary."
)]
#![expect(
    clippy::filter_map_bool_then,
    reason = "Boolean filtering preserves native selection order."
)]
#![expect(
    clippy::double_comparisons,
    reason = "Comparison pairs preserve recovered NaN behavior."
)]
#![expect(
    clippy::unnecessary_lazy_evaluations,
    reason = "Lazy branches retain resource error timing."
)]
#![expect(
    clippy::len_zero,
    reason = "Length checks retain parser branch readability."
)]
#![expect(
    clippy::unnecessary_unwrap,
    reason = "Validated state branches retain explicit error paths."
)]
#![expect(
    clippy::manual_range_patterns,
    reason = "Pattern lists mirror recovered message IDs."
)]
#![expect(
    clippy::len_without_is_empty,
    reason = "Read-only native views expose length only."
)]
#![expect(
    clippy::double_ended_iterator_last,
    reason = "Iterator traversal preserves source ordering semantics."
)]
#![expect(
    clippy::manual_contains,
    reason = "Explicit scans preserve custom equality behavior."
)]
#![expect(
    clippy::let_and_return,
    reason = "Named temporaries document recovered operation stages."
)]
#![expect(
    clippy::needless_bool,
    reason = "Boolean branches mirror native state transitions."
)]
#![expect(
    clippy::redundant_closure_call,
    reason = "Closure calls delimit temporary borrow scopes."
)]
#![expect(
    clippy::extend_with_drain,
    reason = "Drain order is part of queue publication semantics."
)]
#![expect(
    clippy::result_large_err,
    reason = "Error payloads retain decoded native context."
)]
#![expect(
    clippy::match_like_matches_macro,
    reason = "Match arms document recovered message cases."
)]
#![expect(
    clippy::empty_line_after_doc_comments,
    reason = "Reverse-engineering notes preserve section spacing."
)]
#![expect(
    clippy::manual_c_str_literals,
    reason = "Static byte strings match Win32 ABI calls."
)]
#![expect(
    clippy::bind_instead_of_map,
    reason = "Option branches retain explicit ownership flow."
)]
#![expect(
    clippy::manual_bits,
    reason = "Bit assembly mirrors recovered serialized fields."
)]
#![expect(
    clippy::manual_slice_fill,
    reason = "Initialization order is part of the native algorithm."
)]
#![expect(
    clippy::manual_try_fold,
    reason = "Parser accumulation retains explicit early-error behavior."
)]
#![expect(
    clippy::identity_op,
    reason = "Field offsets document recovered layout constants."
)]
#![expect(
    clippy::only_used_in_recursion,
    reason = "Recursive declaration traversal carries context explicitly."
)]
#![expect(
    clippy::drain_collect,
    reason = "Draining preserves queue ownership transfer semantics."
)]
#![expect(
    clippy::to_digit_is_some,
    reason = "Character decoding retains the recovered radix path."
)]
#![expect(
    clippy::needless_question_mark,
    reason = "Result boundaries document native error propagation."
)]
#![expect(
    clippy::borrow_deref_ref,
    reason = "Explicit reference shape documents shared owner access."
)]
#![expect(
    clippy::needless_return,
    reason = "Early returns mirror recovered state-machine branches."
)]
#![expect(
    clippy::useless_conversion,
    reason = "Conversions document recovered field widths."
)]
#![expect(
    clippy::clone_on_copy,
    reason = "Copies retain explicit ownership semantics at boundaries."
)]
pub mod colour;
pub mod flash;
pub mod float;
mod sorting;
pub mod storage;
pub use assets::{
    archive, bmd6, bmodel, bprobe, edge_animation, edge_skeleton, entities, physworld, pnetwork,
    shader_cache, texture, world_mesh,
};
#[cfg(feature = "game")]
pub use gameplay::game_clock_runtime;
pub use gameplay::{game_clock, navigation};
#[cfg(feature = "game")]
pub use platform::frame_profile;
pub use platform::{game_settings, worker_topology};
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
pub use rendering::{
    material, material_surface, probe_lighting, render_light, render_model, render_program,
    render_resource, render_shadow, render_state, shadow_receiver,
    shadows::{local_caster_query, local_shadow_cache},
    tiled_lighting,
};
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
