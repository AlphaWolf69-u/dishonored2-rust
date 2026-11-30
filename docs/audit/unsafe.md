# Unsafe-code audit

This ledger covers the Rust rewrite under `src/` and the checked-in dependency
trees under `vendor/`. The audit treats every `unsafe` expression, `unsafe fn`,
`unsafe impl`, and `unsafe extern` declaration as a separate review item. A
line-level scan found 127 source items in 48 files and 4,107 vendor items in
190 files. The vendor trees remain pinned third-party sources. This pass made
warning-only compatibility edits in the vendored `lewton`, Bevy, wgpu-hal, and
ww2ogg files, while leaving their unsafe backend contracts unchanged. Their
file-level scan, hashes, and license provenance are recorded in
[`vendor-rest.md`](vendor-rest.md).

## Source items

| Area | Items | Invariant or review result |
| --- | ---: | --- |
| SIMD and inline assembly (`float.rs`, `assets/edge_skeleton.rs`, `assets/physworld.rs`, `gameplay/**`, `visibility/tome/**`, `rendering/render_shadow.rs`) | 53 | x86_64 is the supported native target. Intrinsics have no invalid pointers or memory operands except loads from complete fixed-size arrays. Existing `SAFETY` comments identify lane widths and operation order. The inline assembly is register-only or addresses a local scalar. |
| Platform FFI (`loading.rs`, `platform/**`, `bin/launcher/cli.rs`, `app/launch.rs`) | 49 | Windows declarations match the SDK ABI. Output pointers point to initialized local storage or OS-owned buffers for the duration of each call. Callback userdata is a live mutable collection supplied by the callback's owning call. Existing comments identify the handle, buffer, and callback lifetime assumptions. |
| Tagged allocator (`platform/allocation_tags.rs`) | 10 | The prefix is `size_of::<usize>()` bytes, the returned pointer is offset after that prefix, and deallocation reverses the offset with the original layout. `GlobalAlloc` receives the same layout that produced the pointer. |
| Command buffer synchronization (`gameplay/physics_world/command_buffer.rs`) | 7 | `Chunk` and `CommandBuffer` use atomics to reserve disjoint ranges. The CAS lock exclusively mutates storage. The byte dispatch view is now a normal `&mut [u8]`; only the producer copy retains a pointer write with a local range check. |
| Byte views (`rendering/probe_lighting.rs`, `rendering/bevy_backend/flash_ui.rs`, `rendering/bevy_backend/particle_pass.rs`, `rendering/bevy_backend/tiled_lighting_gpu.rs`, `platform/game_settings.rs`) | 5 | Each view is immutable, bounded by `size_of_val`, and borrowed only for the upload or conversion call. `u32`, `f32`, `u16`, and `u8` fields are initialized plain data. `game_settings` additionally relies on the NUL-terminated allocation returned by `SHGetKnownFolderPath`, which is freed immediately after conversion. |
| Removed byte view (`platform/worker_topology.rs`) | 0 | The API output still uses an eight-byte-aligned `Vec<u64>`, but the returned extent is copied with `to_ne_bytes` into an owned `Vec<u8>`. This removes the `from_raw_parts` conversion while retaining the Windows ABI byte order. |

The source scan is intentionally repeated after edits. Run
`rg -n --glob '*.rs' '\bunsafe\b' src` to locate declarations and expressions,
then check the nearest `SAFETY` comment against the owning API or data layout.

## Vendored items

| Dependency | Files with unsafe items | Items | Disposition |
| --- | ---: | ---: | --- |
| `vendor/wgpu-hal-29.0.4` | 62 | 2,575 | Backend FFI, mapped memory, command encoding, and synchronization. Warning-only qualification edits preserve the pinned backend contract. |
| `vendor/winit-0.30.13` | 74 | 924 | Window-system FFI, callbacks, raw handles, and platform event loops. Kept at the pinned upstream revision. |
| `vendor/wgpu-core-29.0.4` | 41 | 543 | Resource identity, locking, command validation, and backend hand-off. Kept at the pinned upstream revision. |
| `vendor/bevy-render-0.19.1` | 12 | 58 | Render-device and resource hand-off shims. Warning-only qualification edits preserve the pinned backend contract. |
| `vendor/lewton-0.10.2` | 1 | 7 | C API, decoder boundary, and rustc compatibility fixes. Unsafe behavior remains at the pinned API boundary. |

The vendor audit did not find a project-owned byte-view conversion that can be
made safe without changing a dependency's API or backend contract. Changes to
these files would fork third-party code and must be handled as a separately
tracked dependency patch with an upstream comparison.
