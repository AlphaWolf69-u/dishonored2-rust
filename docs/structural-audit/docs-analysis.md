# Structural audit of non-source files

Every tracked path outside `src/`, `vendor/`, and `assets/shaders/` was read from top to bottom in this pass. The ledger records the disposition and the evidence used to keep or remove it. Vendored code and authored shaders have separate ledgers.

| Path | Lines | Disposition | Evidence and changes |
|---|---:|---|---|
| `.cbmignore` | 6 | retained project contract | Read fully. User/contributor/repository contract; stale references corrected where present. |
| `.gitignore` | 51 | refactored | Read fully. Corrected stale references or moved executable analysis into an explicit CLI entry point. |
| `AGENTS.md` | 95 | refactored | Read fully. Corrected stale references or moved executable analysis into an explicit CLI entry point. |
| `Cargo.lock` | 8,679 | retained build input | Read fully. Cargo dependency/feature graph and reproducible lockfile are required by --locked builds. |
| `Cargo.toml` | 154 | retained build input | Read fully. Cargo dependency/feature graph and reproducible lockfile are required by --locked builds. |
| `README.md` | 222 | refactored | Read fully. Corrected stale references or moved executable analysis into an explicit CLI entry point. |
| `analysis/generate_binding_tables.py` | 100 | refactored | Read fully. Corrected stale references or moved executable analysis into an explicit CLI entry point. |
| `analysis/generate_cvar_table.py` | 195 | refactored | Read fully. Corrected stale references or moved executable analysis into an explicit CLI entry point. |
| `analysis/generate_native_table.py` | 154 | refactored | Read fully. Corrected stale references or moved executable analysis into an explicit CLI entry point. |
| `analysis/generate_option_tables.py` | 96 | refactored | Read fully. Corrected stale references or moved executable analysis into an explicit CLI entry point. |
| `analysis/profile_original_timing_markers.py` | 193 | refactored | Read fully. Corrected stale references or moved executable analysis into an explicit CLI entry point. |
| `analysis/shadow_pcf_probe.py` | 302 | refactored | Read fully. Corrected stale references or moved executable analysis into an explicit CLI entry point. |
| `build-and-resume.ps1` | 104 | retained tool | Read fully. Build, notification, or Ghidra integration entry point with an active caller. |
| `build-game.ps1` | 59 | retained tool | Read fully. Build, notification, or Ghidra integration entry point with an active caller. |
| `docs/architecture.md` | 2,976 | retained guidance | Read fully. Documents behavior, format ownership, measurements, or known gaps referenced by source and contributor guidance. |
| `docs/audit/app.md` | 295 | retained evidence | Read fully. Audit evidence ledger with no runtime ownership; retained because source changes depend on its recorded provenance. |
| `docs/audit/assets-shaders.md` | 167 | retained evidence | Read fully. Audit evidence ledger with no runtime ownership; retained because source changes depend on its recorded provenance. |
| `docs/audit/assets.md` | 207 | retained evidence | Read fully. Audit evidence ledger with no runtime ownership; retained because source changes depend on its recorded provenance. |
| `docs/audit/docs-analysis.md` | 48 | refactored | Read fully. Corrected stale references or moved executable analysis into an explicit CLI entry point. |
| `docs/audit/gameplay.md` | 441 | retained evidence | Read fully. Audit evidence ledger with no runtime ownership; retained because source changes depend on its recorded provenance. |
| `docs/audit/physical-inventory.tsv` | 52,584 | deleted | Generated historical filesystem snapshot with no consumer. Replaced by compact docs/audit/docs-analysis.md record. |
| `docs/audit/physical-main-inventory.tsv` | 29,929 | deleted | Generated historical filesystem snapshot with no consumer. Replaced by compact docs/audit/docs-analysis.md record. |
| `docs/audit/platform-bin.md` | 64 | retained evidence | Read fully. Audit evidence ledger with no runtime ownership; retained because source changes depend on its recorded provenance. |
| `docs/audit/rendering.md` | 281 | retained evidence | Read fully. Audit evidence ledger with no runtime ownership; retained because source changes depend on its recorded provenance. |
| `docs/audit/vendor-bevy.md` | 347 | retained evidence | Read fully. Audit evidence ledger with no runtime ownership; retained because source changes depend on its recorded provenance. |
| `docs/audit/vendor-rest.md` | 617 | retained evidence | Read fully. Audit evidence ledger with no runtime ownership; retained because source changes depend on its recorded provenance. |
| `docs/audit/visibility-flash.md` | 74 | retained evidence | Read fully. Audit evidence ledger with no runtime ownership; retained because source changes depend on its recorded provenance. |
| `docs/flash.md` | 168 | retained guidance | Read fully. Documents behavior, format ownership, measurements, or known gaps referenced by source and contributor guidance. |
| `docs/loading.md` | 532 | retained guidance | Read fully. Documents behavior, format ownership, measurements, or known gaps referenced by source and contributor guidance. |
| `docs/memory-residency.md` | 204 | retained guidance | Read fully. Documents behavior, format ownership, measurements, or known gaps referenced by source and contributor guidance. |
| `docs/optimization-opportunities.md` | 5,577 | retained guidance | Read fully. Documents behavior, format ownership, measurements, or known gaps referenced by source and contributor guidance. |
| `docs/original-cpu-profile.md` | 35 | refactored | Read fully. Corrected stale references or moved executable analysis into an explicit CLI entry point. |
| `docs/original-defects.md` | 141 | retained guidance | Read fully. Documents behavior, format ownership, measurements, or known gaps referenced by source and contributor guidance. |
| `docs/rendering-gaps.md` | 1,375 | retained guidance | Read fully. Documents behavior, format ownership, measurements, or known gaps referenced by source and contributor guidance. |
| `docs/resource-duplication-audit.md` | 229 | retained guidance | Read fully. Documents behavior, format ownership, measurements, or known gaps referenced by source and contributor guidance. |
| `docs/resource-lifetimes.md` | 591 | retained guidance | Read fully. Documents behavior, format ownership, measurements, or known gaps referenced by source and contributor guidance. |
| `docs/resource-parity.md` | 26,424 | retained guidance | Read fully. Documents behavior, format ownership, measurements, or known gaps referenced by source and contributor guidance. |
| `docs/rewrite-folder.md` | 163 | retained guidance | Read fully. Documents behavior, format ownership, measurements, or known gaps referenced by source and contributor guidance. |
| `docs/settings.md` | 58 | retained guidance | Read fully. Documents behavior, format ownership, measurements, or known gaps referenced by source and contributor guidance. |
| `examples/beam_smoke.rs` | 205 | retained diagnostic | Read fully. Windowless diagnostic entry point exercising production code paths. |
| `examples/occlusion_query_check.rs` | 115 | retained diagnostic | Read fully. Windowless diagnostic entry point exercising production code paths. |
| `knowledge/ExportDecomp.java` | 154 | retained tool | Read fully. Build, notification, or Ghidra integration entry point with an active caller. |
| `tools/codex-app-notify.mjs` | 87 | retained tool | Read fully. Build, notification, or Ghidra integration entry point with an active caller. |

## Deletion evidence

`docs/audit/physical-inventory.tsv` and `docs/audit/physical-main-inventory.tsv` were generated filesystem snapshots. `rg` found no consumers other than the audit prose that described them. The second snapshot embedded the first snapshot as metadata. They were removed and replaced with the compact tracked `docs/audit/docs-analysis.md` record.

The pass did not delete runtime source, dependencies, authored shaders, or research evidence with an identified owner.
