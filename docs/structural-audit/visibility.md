# Visibility audit

This ledger covers every Rust file under `src/visibility` in the structural
worktree. Each file was read in full. `unchanged` means the existing
implementation was retained after checking its callers, cfg branches, and
data ownership. It does not mean the file was skipped.

| File | Review result | Structural decision and evidence |
| --- | --- | --- |
| `src/visibility/mod.rs` | unchanged | The file only exposes the Tome module. Removing or wrapping this declaration would add an API shim without changing ownership. |
| `src/visibility/tome/mod.rs` | refactored | The 1,192-line render-query section was moved to `render_query.rs`, leaving tree decoding, packed object data, local-cell traversal, portal coverage, and gate state in this module. Fixed-size byte decoding no longer uses `try_into().unwrap()`. Pending-list removal now handles the missing-entry case explicitly. |
| `src/visibility/tome/render_query.rs` | added by extraction | Owns `RenderQueryState`, render-job partitioning, AABB projection, depth/no-depth predicates, and ordinary direct query orchestration. The parent re-exports the existing public names, so callers retain their API while the global Tome module has one less mixed responsibility. The remaining `clone` calls copy an optional state for ownership or a per-query bitset required by traversal. |
| `src/visibility/tome/trees.rs` | reviewed, retained | Global and cell tree parsers validate table ranges, reachability, split axes, rank directories, and portal-code termination. The bounded portal-code walk is a data-format cycle guard, not an unconditional runtime branch. Query helpers call the extracted render-query API through the parent re-export. |
| `src/visibility/tome/cell_worklist.rs` | refactored | Linked-list mutation now returns `Result` and validates head, tail, neighbour, count, and cell-count invariants. Internal `unwrap`/`expect` calls were removed. The iterator terminates cleanly if corrupted scratch state is encountered. Callers propagate mutation failures instead of panicking. |
| `src/visibility/tome/portal_projection.rs` | reviewed, retained | The x86 and fallback projection paths are cfg alternatives for the same public function. Homogeneous W-crossing handling and the conservative depth mask are externally consumed by portal traversal, so the branches are live and cannot be replaced with a generic clipper without changing visibility. |
| `src/visibility/tome/portal_raster.rs` | reviewed, retained | The SIMD implementation and scalar cfg fallback implement the same four-edge 4x4 coverage contract. The unsafe block contains register-only SSE operations with initialized four-lane inputs. No ownership workaround or dead branch was found. |
| `src/visibility/tome/query_geometry.rs` | refactored | `query_matrix_winding_flip` now uses a fixed minor-column table instead of allocating a `Vec` for each determinant minor. Projection and segment predicates retain native arithmetic order because callers depend on reverse-depth and floating-point edge behavior. |
| `src/visibility/tome/shadow_caster.rs` | refactored | Fixed-size palette and mask reads no longer use slice conversion unwraps. Tome object ranges are borrowed by start/end instead of cloning `Range`. SIMD blocks remain isolated because they implement native reciprocal, truncation, and mask semantics. |
| `src/visibility/tome/simd_predicates.rs` | reviewed, retained | All unsafe blocks are register-only SSE or checked unaligned loads. Active plane indices are validated by the caller before this module indexes the plane table. Scalar replacement would alter NaN, signed-zero, or reciprocal behavior. |
| `src/visibility/tome/tome_sphere.rs` | reviewed, retained | Parsing validates cell/portal ranges and destination indices. Worker buffers are reusable query scratch and are cleared per sphere. The 2048 stack limit and output overflow code are part of the original query contract, not dead safeguards. |

## Verification performed

- `rg` checks found no `unwrap` or `expect` in the visibility Tome after the
  refactor.
- Public symbol names were searched across `src`, `examples`, and binaries
  before extraction. `pub use render_query::*` preserves the existing parent
  module path for those callers.
- `git diff --check -- src/visibility` was clean after formatting the changed
  files. A full Cargo build was deliberately deferred because the parent agent
  stopped concurrent builds sharing the worktree.
