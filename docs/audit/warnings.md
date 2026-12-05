# Warning policy

`cargo check` and `cargo clippy` are expected to report nothing for
`--all-targets --features game`, and also for the default library build.

- Dead code in the feature-stripped library is suppressed once, crate-wide, with
  `cfg_attr(not(feature = "game"), expect(dead_code))`. The command-line tools
  link this library without the client, so every client-only item looks dead
  there; the `game` build is the one that must stay clean.
- `#![expect]` at the crate root covers the structural clippy lints whose shape
  is deliberate: native ABI argument lists, NaN-sensitive float comparisons and
  layout-preserving arithmetic. Each carries a reason. Removing the last case
  makes the build fail with an unfulfilled expectation instead of widening a
  suppression.
- Everything else is fixed at the call site.
- `unused_imports`, `unused_mut`, `unreachable_patterns` and `unreachable_code`
  are `deny`d so they cannot drift back.

No blanket `allow(warnings)` is used.
