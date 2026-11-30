# Warning audit

The project is checked with rustc warnings promoted to errors. Dead-code
expectations in the source are limited to data retained for serialized native
payloads, external callback boundaries, and diagnostic snapshots. Each
expectation carries a reason at the declaration it covers. Unused local state
and uncalled internal helpers are removed instead.

Clippy diagnostics are handled the same way. Numeric comparison lints cover
floating-point code whose NaN behavior is part of the native operation. FFI,
GPU layout, parser, and trace code may retain explicit argument or type shapes
when changing them would alter the external ABI or byte layout. These cases
use explicit crate-level `expect` entries with reasons, so removing the last
case makes the build fail with an unfulfilled expectation. The other lints are
fixed at their call sites. No `allow(warnings)` or vendor-warning blanket is
used.
