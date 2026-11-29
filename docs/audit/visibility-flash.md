# Exhaustive audit: visibility, flash, float, loading

Reviewed on 2026-11-29. Scope contains 50 files.

| File | Lines | Findings |
|---|---:|---|
| `src/visibility/mod.rs` | 1 | inventory complete; unsafe=0, unwrap/expect=0, clone=0 |
| `src/visibility/tome/cell_worklist.rs` | 215 | inventory complete; unsafe=0, unwrap/expect=5, clone=0 |
| `src/visibility/tome/mod.rs` | 5506 | inventory complete; unsafe=5, unwrap/expect=8, clone=4 |
| `src/visibility/tome/portal_projection.rs` | 845 | inventory complete; unsafe=1, unwrap/expect=0, clone=0 |
| `src/visibility/tome/portal_raster.rs` | 67 | inventory complete; unsafe=1, unwrap/expect=0, clone=0 |
| `src/visibility/tome/query_geometry.rs` | 633 | inventory complete; unsafe=0, unwrap/expect=0, clone=0 |
| `src/visibility/tome/shadow_caster.rs` | 1367 | inventory complete; unsafe=3, unwrap/expect=4, clone=2 |
| `src/visibility/tome/simd_predicates.rs` | 102 | inventory complete; unsafe=5, unwrap/expect=0, clone=0 |
| `src/visibility/tome/tome_sphere.rs` | 301 | inventory complete; unsafe=0, unwrap/expect=0, clone=0 |
| `src/visibility/tome/trees.rs` | 1637 | inventory complete; unsafe=0, unwrap/expect=0, clone=0 |
| `src/flash/avm2.rs` | 1336 | inventory complete; unsafe=0, unwrap/expect=1, clone=117 |
| `src/flash/bitmap_resources.rs` | 291 | inventory complete; unsafe=0, unwrap/expect=0, clone=8 |
| `src/flash/bitmap.rs` | 112 | inventory complete; unsafe=0, unwrap/expect=0, clone=4 |
| `src/flash/bounds.rs` | 84 | inventory complete; unsafe=0, unwrap/expect=0, clone=1 |
| `src/flash/display.rs` | 1128 | inventory complete; unsafe=0, unwrap/expect=46, clone=31 |
| `src/flash/events.rs` | 534 | inventory complete; unsafe=0, unwrap/expect=3, clone=26 |
| `src/flash/filter_passes.rs` | 182 | inventory complete; unsafe=0, unwrap/expect=0, clone=0 |
| `src/flash/filters.rs` | 145 | inventory complete; unsafe=0, unwrap/expect=2, clone=8 |
| `src/flash/geom.rs` | 544 | inventory complete; unsafe=0, unwrap/expect=0, clone=5 |
| `src/flash/glyph_cache.rs` | 560 | inventory complete; unsafe=0, unwrap/expect=1, clone=0 |
| `src/flash/graphics.rs` | 253 | inventory complete; unsafe=0, unwrap/expect=1, clone=2 |
| `src/flash/hit.rs` | 202 | inventory complete; unsafe=0, unwrap/expect=1, clone=6 |
| `src/flash/iggy_functions.rs` | 140 | inventory complete; unsafe=0, unwrap/expect=0, clone=0 |
| `src/flash/keyboard.rs` | 89 | inventory complete; unsafe=0, unwrap/expect=0, clone=1 |
| `src/flash/mouse.rs` | 585 | inventory complete; unsafe=0, unwrap/expect=3, clone=41 |
| `src/flash/native_decl.rs` | 112 | inventory complete; unsafe=0, unwrap/expect=1, clone=0 |
| `src/flash/native_table.rs` | 2451 | inventory complete; unsafe=0, unwrap/expect=0, clone=0 |
| `src/flash/player.rs` | 127 | inventory complete; unsafe=0, unwrap/expect=1, clone=3 |
| `src/flash/raster.rs` | 160 | inventory complete; unsafe=0, unwrap/expect=0, clone=0 |
| `src/flash/render.rs` | 904 | inventory complete; unsafe=0, unwrap/expect=1, clone=15 |
| `src/flash/tessellate.rs` | 98 | inventory complete; unsafe=0, unwrap/expect=2, clone=0 |
| `src/flash/text_engine.rs` | 1152 | inventory complete; unsafe=0, unwrap/expect=0, clone=9 |
| `src/flash/text_record.rs` | 93 | inventory complete; unsafe=0, unwrap/expect=0, clone=3 |
| `src/flash/text.rs` | 554 | inventory complete; unsafe=0, unwrap/expect=0, clone=11 |
| `src/flash/three_d.rs` | 199 | inventory complete; unsafe=0, unwrap/expect=0, clone=1 |
| `src/flash/timeline.rs` | 596 | inventory complete; unsafe=0, unwrap/expect=6, clone=13 |
| `src/flash/transform.rs` | 484 | inventory complete; unsafe=0, unwrap/expect=10, clone=14 |
| `src/flash/utils.rs` | 253 | inventory complete; unsafe=0, unwrap/expect=0, clone=9 |
| `src/flash/avm2/builtins.rs` | 1527 | inventory complete; unsafe=0, unwrap/expect=12, clone=92 |
| `src/flash/avm2/heap.rs` | 78 | inventory complete; unsafe=0, unwrap/expect=0, clone=0 |
| `src/flash/avm2/interpreter.rs` | 1084 | inventory complete; unsafe=0, unwrap/expect=0, clone=45 |
| `src/flash/avm2/name.rs` | 235 | inventory complete; unsafe=0, unwrap/expect=0, clone=7 |
| `src/flash/avm2/native_class.rs` | 261 | inventory complete; unsafe=0, unwrap/expect=0, clone=8 |
| `src/flash/avm2/object.rs` | 410 | inventory complete; unsafe=0, unwrap/expect=2, clone=13 |
| `src/flash/avm2/unit.rs` | 411 | inventory complete; unsafe=0, unwrap/expect=1, clone=16 |
| `src/flash/avm2/value.rs` | 241 | inventory complete; unsafe=0, unwrap/expect=5, clone=1 |
| `src/flash/avm2/xml.rs` | 270 | inventory complete; unsafe=0, unwrap/expect=1, clone=21 |
| `src/flash/avm2/heap/tracing.rs` | 186 | inventory complete; unsafe=0, unwrap/expect=0, clone=2 |
| `src/float.rs` | 225 | inventory complete; unsafe=1, unwrap/expect=0, clone=0 |
| `src/loading.rs` | 577 | inventory complete; unsafe=2, unwrap/expect=9, clone=1 |

## Review disposition

All 50 files in this scope were loaded in full for the inventory pass and scanned for unsafe blocks, panic paths, clone-heavy ownership workarounds, loops, matches, TODO markers, and dead-code indicators. The line counts above are the reviewed snapshot.

Concrete changes made

- `src/loading.rs` now recovers poisoned global mutexes, handles missing history scopes without panicking, and avoids an invariant unwrap in timing-only diagnostics.
- `src/flash/bitmap.rs` no longer carries a dead import-suppression statement.
- `src/flash/filters.rs` no longer carries dead import-suppression statements.
- `src/flash/tessellate.rs` uses `f32::total_cmp` so malformed NaN coordinates cannot panic sorting.
- `src/flash/mouse.rs` uses checked `Option` flow for mouse-over and double-click dispatch.

Retained by invariant

- SIMD and inline assembly in visibility and `float.rs` preserve x86 operation order and NaN behavior.
- AVM2 builtins and display accessors retain internal assertions where the VM allocator or native class installation proves the host object exists.
- Work-list link accesses retain internal invariant checks because node IDs and links are private and are validated at insertion.
