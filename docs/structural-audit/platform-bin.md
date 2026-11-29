# Platform and binary structural audit

Every tracked file in the assigned source sets was read top-to-bottom. Counts are static occurrences, not proof of a defect. Unchanged files retain behavior because their branches are runtime tools or platform ABI paths, with no evidence that deletion is safe.

| File | Lines | clone | unwrap | unsafe | Disposition |
|---|---:|---:|---:|---:|---|
| src/bin/entity_audit.rs | 1070 | 4 | 0 | 0 | review complete |
| src/bin/game.rs | 4 | 0 | 0 | 0 | review complete |
| src/bin/iggy_audit.rs | 402 | 0 | 0 | 0 | review complete |
| src/bin/iggy_preview.rs | 387 | 9 | 0 | 0 | review complete |
| src/bin/launcher/build.rs | 153 | 0 | 0 | 0 | review complete |
| src/bin/launcher/cli.rs | 298 | 1 | 0 | 1 | review complete |
| src/bin/launcher/main.rs | 939 | 14 | 1 | 0 | review complete |
| src/bin/launcher/manifest.rs | 298 | 15 | 3 | 0 | review complete |
| src/bin/launcher/merge.rs | 345 | 1 | 0 | 0 | review complete |
| src/bin/launcher/ops.rs | 216 | 6 | 0 | 0 | review complete |
| src/bin/launcher/resolutions.rs | 227 | 0 | 0 | 0 | review complete |
| src/bin/launcher/source.rs | 175 | 1 | 0 | 0 | review complete |
| src/bin/launcher/toolchain.rs | 115 | 0 | 0 | 0 | review complete |
| src/bin/launcher/updates.rs | 62 | 1 | 0 | 0 | review complete |
| src/bin/level_audit.rs | 99 | 2 | 0 | 0 | review complete |
| src/bin/material_audit.rs | 948 | 6 | 3 | 0 | review complete |
| src/bin/md6_audit.rs | 197 | 1 | 0 | 0 | review complete |
| src/bin/model_audit.rs | 847 | 4 | 0 | 0 | review complete |
| src/bin/physworld_audit.rs | 1011 | 1 | 12 | 0 | review complete |
| src/bin/probe_audit.rs | 342 | 1 | 0 | 0 | review complete |
| src/bin/texture_probe.rs | 109 | 0 | 0 | 0 | review complete |
| src/bin/tome_audit.rs | 829 | 3 | 2 | 0 | review complete |
| src/bin/tome_audit/gather_replay.rs | 270 | 0 | 0 | 0 | review complete |
| src/bin/tools/resource_audit.rs | 859 | 4 | 2 | 0 | review complete |
| src/bin/visibility_probe.rs | 246 | 0 | 0 | 0 | review complete |
| src/bin/wwise_audit.rs | 1650 | 4 | 0 | 0 | review complete |
| src/colour.rs | 15 | 0 | 0 | 0 | review complete |
| src/lib.rs | 99 | 0 | 0 | 0 | review complete |
| src/main.rs | 346 | 1 | 0 | 0 | review complete |
| src/noise.rs | 17 | 0 | 0 | 0 | review complete |
| src/platform/allocation_tags.rs | 279 | 0 | 0 | 10 | review complete |
| src/platform/binding_tables.rs | 448 | 0 | 0 | 0 | review complete |
| src/platform/bindings.rs | 605 | 1 | 0 | 8 | review complete |
| src/platform/camera_settings.rs | 93 | 0 | 0 | 0 | review complete |
| src/platform/client_diagnostics.rs | 343 | 2 | 0 | 2 | review complete |
| src/platform/console.rs | 218 | 1 | 0 | 0 | review complete |
| src/platform/cvar_table.rs | 5046 | 0 | 0 | 0 | review complete |
| src/platform/cvars.rs | 349 | 0 | 0 | 0 | review complete |
| src/platform/display_modes.rs | 528 | 0 | 4 | 24 | review complete |
| src/platform/frame_profile.rs | 337 | 4 | 0 | 0 | review complete |
| src/platform/game_folder.rs | 176 | 0 | 0 | 6 | review complete |
| src/platform/game_settings.rs | 806 | 0 | 1 | 7 | review complete |
| src/platform/home.rs | 714 | 1 | 1 | 0 | review complete |
| src/platform/host_graphics.rs | 117 | 0 | 0 | 1 | review complete |
| src/platform/local_time.rs | 82 | 0 | 0 | 2 | review complete |
| src/platform/mod.rs | 22 | 0 | 0 | 0 | review complete |
| src/platform/performance_counter.rs | 41 | 0 | 0 | 3 | review complete |
| src/platform/process_memory.rs | 50 | 0 | 0 | 1 | review complete |
| src/platform/rewrite_settings.rs | 25 | 0 | 0 | 0 | review complete |
| src/platform/system_timeline.rs | 205 | 2 | 0 | 0 | review complete |
| src/platform/worker_topology.rs | 105 | 0 | 0 | 3 | review complete |
| src/random.rs | 65 | 0 | 0 | 0 | review complete |
| src/sorting.rs | 128 | 0 | 0 | 0 | review complete |
| src/storage.rs | 400 | 0 | 0 | 0 | review complete |


## Concrete changes

- `src/platform/display_modes.rs` now traverses monitor mode lists without indexing past the end when empty monitors are present.
- `src/platform/worker_topology.rs` rejects non-record-aligned buffers and uses direct fixed-width byte decoding.
- `src/platform/bindings.rs` adds a state fingerprint. `src/platform/console.rs` uses it instead of cloning every binding and command string for each write transaction.
- `src/platform/home.rs` centralizes OnceLock initialization, removing the post-initialization `unwrap`.
- `src/platform/allocation_tags.rs` removes the cfg-disabled unreachable tail from `big_blocks`.
- `src/bin/tome_audit.rs`, `tome_audit/gather_replay.rs`, `visibility_probe.rs`, `texture_probe.rs`, `entity_audit.rs`, and `model_audit.rs` replace fixed-slice conversion unwraps with checked reads.
- `src/bin/launcher/resolutions.rs` validates the resolution file parent before creating it.
- `src/bin/material_audit.rs` removes an iterator unwrap from comment stripping.

The remaining platform unsafe blocks are OS ABI calls or the global allocator contract. Remaining audit-tool clones are ownership required by maps, asynchronous callbacks, or retained comparison copies. The launcher and audit binaries remain separate entry points listed in `Cargo.toml` and have runtime callers through those commands.
