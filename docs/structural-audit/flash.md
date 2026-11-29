# Structural audit: flash/runtime scope

Every file in `src/flash`, `src/float.rs`, and `src/loading.rs` was read from first line to last line. Counts below are generated from the full files after the scoped edits. A retained disposition means the code has runtime callers or owns a format/runtime invariant that cannot be removed without changing behavior.

| File | Lines | clone | unwrap/expect | unsafe | loops | disposition |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `src/flash/avm2.rs` | 1574 | 125 | 1 | 0 | 18 | Refactored scoped dead/no-op paths or panic-prone boundary, preserving runtime contract. |
| `src/flash/avm2/builtins.rs` | 1898 | 97 | 12 | 0 | 27 | Refactored scoped dead/no-op paths or panic-prone boundary, preserving runtime contract. |
| `src/flash/avm2/heap.rs` | 94 | 0 | 0 | 0 | 1 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/avm2/heap/tracing.rs` | 260 | 2 | 0 | 0 | 20 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/avm2/interpreter.rs` | 1366 | 47 | 0 | 0 | 6 | Refactored scoped dead/no-op paths or panic-prone boundary, preserving runtime contract. |
| `src/flash/avm2/name.rs` | 312 | 8 | 0 | 0 | 0 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/avm2/native_class.rs` | 331 | 8 | 0 | 0 | 4 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/avm2/object.rs` | 448 | 13 | 2 | 0 | 4 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/avm2/unit.rs` | 479 | 20 | 1 | 0 | 8 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/avm2/value.rs` | 260 | 1 | 3 | 0 | 1 | Refactored scoped dead/no-op paths or panic-prone boundary, preserving runtime contract. |
| `src/flash/avm2/xml.rs` | 327 | 22 | 1 | 0 | 11 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/bitmap_resources.rs` | 418 | 8 | 0 | 0 | 4 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/bitmap.rs` | 135 | 4 | 0 | 0 | 0 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/bounds.rs` | 92 | 1 | 0 | 0 | 2 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/display.rs` | 1360 | 31 | 46 | 0 | 8 | Refactored scoped dead/no-op paths or panic-prone boundary, preserving runtime contract. |
| `src/flash/events.rs` | 699 | 27 | 3 | 0 | 8 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/filter_passes.rs` | 278 | 0 | 0 | 0 | 5 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/filters.rs` | 236 | 8 | 2 | 0 | 5 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/geom.rs` | 732 | 5 | 0 | 0 | 5 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/glyph_cache.rs` | 768 | 0 | 0 | 0 | 15 | Refactored scoped dead/no-op paths or panic-prone boundary, preserving runtime contract. |
| `src/flash/graphics.rs` | 314 | 2 | 0 | 0 | 3 | Refactored scoped dead/no-op paths or panic-prone boundary, preserving runtime contract. |
| `src/flash/hit.rs` | 232 | 6 | 1 | 0 | 5 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/iggy_functions.rs` | 171 | 0 | 0 | 0 | 0 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/keyboard.rs` | 99 | 2 | 0 | 0 | 0 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/mouse.rs` | 729 | 45 | 0 | 0 | 8 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/native_decl.rs` | 117 | 0 | 1 | 0 | 0 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/native_table.rs` | 19596 | 0 | 0 | 0 | 0 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/player.rs` | 148 | 3 | 1 | 0 | 1 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/raster.rs` | 234 | 0 | 0 | 0 | 9 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/render.rs` | 1301 | 18 | 0 | 0 | 18 | Refactored scoped dead/no-op paths or panic-prone boundary, preserving runtime contract. |
| `src/flash/tessellate.rs` | 100 | 0 | 0 | 0 | 4 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/text_engine.rs` | 1364 | 9 | 0 | 0 | 23 | Refactored scoped dead/no-op paths or panic-prone boundary, preserving runtime contract. |
| `src/flash/text_record.rs` | 117 | 3 | 0 | 0 | 0 | Refactored scoped dead/no-op paths or panic-prone boundary, preserving runtime contract. |
| `src/flash/text.rs` | 741 | 12 | 0 | 0 | 6 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/three_d.rs` | 241 | 1 | 0 | 0 | 3 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/timeline.rs` | 695 | 13 | 6 | 0 | 16 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/flash/transform.rs` | 589 | 14 | 10 | 0 | 5 | Refactored scoped dead/no-op paths or panic-prone boundary, preserving runtime contract. |
| `src/flash/utils.rs` | 279 | 9 | 0 | 0 | 2 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |
| `src/float.rs` | 239 | 0 | 0 | 1 | 0 | Refactored scoped dead/no-op paths or panic-prone boundary, preserving runtime contract. |
| `src/loading.rs` | 833 | 1 | 4 | 2 | 12 | Retained after full read. Runtime callers, format semantics, ownership graph, or required platform invariant demonstrate use. |

## Concrete changes

- Removed inert `let _ = Value::Undefined`, `let _ = native`, and the unused `set_number_property` import workaround.
- Removed the unused VM argument from AVM2 property enumeration and simplified vector push validation.
- Removed the unused text ink-width calculation and its dead accumulator.
- Centralized NaN propagation for add, subtract, and multiply while preserving operand precedence and payload quieting.
- Replaced avoidable collection/indexing panics in graphics, glyph-cache eviction, render-layer finalization, and radix formatting.
- Kept required unsafe assembly and Windows FFI in place because they implement stored x86 behavior and diagnostic cycle timing.


## Changed paths and line anchors

- `src/flash/avm2.rs:736,927,1029,1073,1155` now borrows `Name::local()` instead of allocating cloned `Rc<str>` values. `call_property` also borrows the method binding through the trait lookup.
- `src/flash/avm2/interpreter.rs:317,664,734` removes the unused VM parameter from `has_next` and inspects the existing object by reference.
- `src/flash/avm2/builtins.rs:825-833,1209-1216` removes the unused push-argument plumbing and closure wrapper from fixed-vector validation.
- `src/flash/avm2/value.rs:240-260` validates direct callers' radix range and builds ASCII output without UTF-8 or digit conversion panics.
- `src/flash/display.rs:7,1242` removes the unused native import and inert binding.
- `src/flash/graphics.rs:24-37` replaces the avoidable `last_mut().unwrap()` with indexed access after the explicit initialization branch.
- `src/flash/glyph_cache.rs:382` propagates a missing eviction bucket instead of panicking on a stale candidate.
- `src/flash/render.rs:833-835` handles an unexpectedly empty layer stack without `pop().unwrap()`.
- `src/flash/text_engine.rs:767,809` removes the unused ink-width accumulator and no-op arithmetic.
- `src/flash/text_record.rs:3,117` removes the unused `Value` import and inert expression.
- `src/flash/transform.rs:3,523` removes an unused setter import and inert expression.
- `src/float.rs:55-79` centralizes NaN quieting and operand precedence for the three scalar arithmetic helpers.

## Per-file runtime rationale

- ../float.rs Stored x86-compatible scalar arithmetic is used by gameplay/render numerical paths.
- ../loading.rs Resource read history, progress, gates, and coverage are called by startup/load systems.
- avm2.rs VM lifecycle, property resolution, coercion, calls, class construction, and GC hooks are entry points used by every AVM2 native.
- avm2/builtins.rs Built-in AS3 classes and methods are registered from installation and reached by bytecode/native calls.
- avm2/heap.rs Heap allocation and collection are used by Vm and Unit object creation.
- avm2/heap/tracing.rs Graph tracing is the collector implementation and owns object/scope reachability semantics.
- avm2/interpreter.rs Bytecode dispatch and opcode semantics are reached by Unit methods.
- avm2/name.rs Constant-pool namespace/name decoding feeds all property and class lookup.
- avm2/native_class.rs Native declaration translation constructs every registered class and member.
- avm2/object.rs Object, trait, class, and native representations are shared by all AVM2 code.
- avm2/unit.rs ABC decoding, method bodies, pools, defaults, and trait layout back the interpreter.
- avm2/value.rs Primitive conversion and number formatting are called from coercion and builtins.
- avm2/xml.rs XML/XMLList native methods are registered and invoked by bytecode.
- bitmap_resources.rs Iggy texture packs feed movie bitmap residency and renderer image bindings.
- bitmap.rs BitmapData native state is consumed by timeline/text/renderer paths.
- bounds.rs Display and graphics bounds support hit testing and DisplayObject bounds.
- display.rs Display tree mutation, properties, events, and native class installation are central runtime paths.
- events.rs Event listener storage, dispatch phases, and broadcast roots are called by player and display code.
- filter_passes.rs Filter pass planning feeds the renderer for blur and colour matrix records.
- filters.rs Filter native classes produce records consumed by display rendering.
- geom.rs Point, Rectangle, Matrix, and ColorTransform natives are installed and used by scripts.
- glyph_cache.rs Font atlas allocation and rasterization feed text rendering.
- graphics.rs Script drawing records shared shape layers for rendering and hit tests.
- hit.rs Mouse hit testing and drag state are called by player input dispatch.
- iggy_functions.rs Game-specific external/native functions are registered by the Flash player.
- keyboard.rs Keyboard state and native Keyboard accessors feed event dispatch.
- mouse.rs Pointer hit testing, rollover, focus, and mouse event dispatch feed the player loop.
- native_decl.rs Generated native declaration metadata is the source table for registration.
- native_table.rs Generated native address/class table is consumed by native_class registration.
- player.rs Loaded libraries, timelines, fonts, and shared player state are used by all Flash systems.
- raster.rs Texture decode fallback handles formats not directly uploaded.
- render.rs Display traversal and draw-list construction feed the GPU renderer.
- tessellate.rs Shape edge flattening and triangulation feed draw-list geometry.
- text_engine.rs Text runs, layout, HTML parsing, and glyph placement feed rendering and editing.
- text_record.rs Timeline edit-text and bitmap records initialize runtime display objects.
- text.rs Text and Font native registration exposes text engine state to scripts.
- three_d.rs Matrix3D and projection math backs 3D DisplayObject properties and rendering.
- timeline.rs Frame construction, scripts, labels, and goto state drive MovieClip playback.
- transform.rs Transform and Matrix3D native accessors mutate display transforms.
- utils.rs Timer, ExternalInterface, and Capabilities natives are installed and called by scripts.
- `src/flash/avm2/interpreter.rs:790-803,1324-1360` removes temporary `String` names and an unused qualified-name clone from `super` lookup while retaining cloned bindings only for the call's borrow-independent dispatch.
- `src/loading.rs:501-513` makes lease release total for a stale zero count, avoiding arithmetic underflow while preserving the one-owner retirement transition.
