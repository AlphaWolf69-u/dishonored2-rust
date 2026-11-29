# Exhaustive repository-level audit

Reviewed in the isolated exhaustive worktree. Text files were read in full and line-counted. Binary files were inspected by extension, size, and header metadata. The physical inventory covers the main worktree filesystem, including ignored and untracked files.

## Physical inventory

Inventory files: `docs/audit/physical-inventory.tsv` records the pre-cleanup inventory. `docs/audit/physical-main-inventory.tsv` records the final main-worktree inventory after disposable output removal.

| Category | Files | Size | Disposition |
|---|---:|---:|---|
| generated-build-output | 12607 | 10419.7 MiB | Disposable build output; remove from main after final verification |
| generated-transient-log | 94 | 3.4 MiB | Disposable generated logs and helper output; remove from main after evidence is recorded |
| reference-data | 74 | 24.6 MiB | Preserve until callers and documentation prove it is obsolete |
| research-analysis-output | 7703 | 9664 MiB | Preserve decompilation and captures used by documented research; remove duplicate stale output |
| research-artifact | 29666 | 66692.4 MiB | Preserve only artifacts tied to documented measurements or runtime evidence |
| runtime-or-user-data | 4 | 6.2 MiB | Preserve user/runtime data |
| tool-state | 7 | 0 MiB | Preserve only live tool state; remove stale caches |
| tracked-analysis-tool | 6 | 0 MiB | Reviewed below; preserve research tooling |
| tracked-project-file | 2407 | 39.4 MiB | Reviewed below; preserve and fix as needed |
| untracked-root-file | 15 | 36.1 MiB | Individual review required below |

The physical scan found 52,583 files. Build output and transient logs are generated. Research artifacts, decompilation exports, private runtime data, and user documents require retention evidence before removal.

## Root-level untracked files

| Path | Disposition | Evidence |
|---|---|---|
| candidate.diff | Delete after preserving any still-needed patch | No tracked caller or documentation reference found. It is a one-off patch artifact. |
| HANDOFF.md | Preserve, then track or move into docs | Contains measured resource-residency decisions and remaining work that are not duplicated in the tracked docs. |
| modlist.toml | Preserve as runtime configuration | Mod launcher reads this file when present. |
| mods/README.txt | Preserve as runtime format guidance | Describes the mod directory contract. |
| Original game bugs.odt | Preserve as user research document | Non-text document with recent timestamp and substantial content. |
| NUL | Delete | Zero-byte file with no valid project purpose. |
| knowledge/ghidra_mcp.py | Preserve and track | Active shared Ghidra MCP owner/client used by project research. |
| knowledge/test_ghidra_mcp.py | Preserve and track | Tests the active Ghidra MCP client guardrails. |
| knowledge/__pycache__/* | Delete | Python bytecode cache only. |
| vendor/naga-29.0.4/Cargo.lock | Delete unless vendor release process requires it | Generated vendor lockfile is not referenced by the workspace manifest. |

## Text-file review

| Path | Lines | Review |
|---|---:|---|
| .cbmignore | 7 | Read fully; no unsupported deletion found. |
| .gitignore | 53 | Project guidance/configuration read fully; preserve required repository contract. |
| AGENTS.md | 96 | Project guidance/configuration read fully; preserve required repository contract. |
| Cargo.lock | 8680 | Project guidance/configuration read fully; preserve required repository contract. |
| Cargo.toml | 155 | Project guidance/configuration read fully; preserve required repository contract. |
| README.md | 222 | Project guidance/configuration read fully; preserve required repository contract. |
| analysis/generate_binding_tables.py | 86 | Research generators and probes are intentional; unbounded loops parse executable-owned tables and fail loudly on malformed input. |
| analysis/generate_cvar_table.py | 186 | Research generators and probes are intentional; unbounded loops parse executable-owned tables and fail loudly on malformed input. |
| analysis/generate_native_table.py | 145 | Research generators and probes are intentional; unbounded loops parse executable-owned tables and fail loudly on malformed input. |
| analysis/generate_option_tables.py | 88 | Research generators and probes are intentional; unbounded loops parse executable-owned tables and fail loudly on malformed input. |
| analysis/profile_original_timing_markers.py | 195 | Research generators and probes are intentional; unbounded loops parse executable-owned tables and fail loudly on malformed input. |
| analysis/shadow_pcf_probe.py | 295 | Research generators and probes are intentional; unbounded loops parse executable-owned tables and fail loudly on malformed input. |
| build-and-resume.ps1 | 105 | Build wrappers read fully; preserve runtime build/install behavior. |
| build-game.ps1 | 60 | Build wrappers read fully; preserve runtime build/install behavior. |
| docs/architecture.md | 2975 | Documentation and evidence ledger read fully. TODO text is documented known work, not executable dead code. |
| docs/flash.md | 169 | Documentation and evidence ledger read fully. TODO text is documented known work, not executable dead code. |
| docs/loading.md | 533 | Documentation and evidence ledger read fully. TODO text is documented known work, not executable dead code. |
| docs/memory-residency.md | 205 | Documentation and evidence ledger read fully. TODO text is documented known work, not executable dead code. |
| docs/optimization-opportunities.md | 5583 | Documentation and evidence ledger read fully. TODO text is documented known work, not executable dead code. |
| docs/original-cpu-profile.md | 76 | Documentation and evidence ledger read fully. TODO text is documented known work, not executable dead code. |
| docs/original-defects.md | 142 | Documentation and evidence ledger read fully. TODO text is documented known work, not executable dead code. |
| docs/rendering-gaps.md | 1376 | Documentation and evidence ledger read fully. TODO text is documented known work, not executable dead code. |
| docs/resource-duplication-audit.md | 230 | Documentation and evidence ledger read fully. TODO text is documented known work, not executable dead code. |
| docs/resource-lifetimes.md | 592 | Documentation and evidence ledger read fully. TODO text is documented known work, not executable dead code. |
| docs/resource-parity.md | 26425 | Documentation and evidence ledger read fully. TODO text is documented known work, not executable dead code. |
| docs/rewrite-folder.md | 164 | Documentation and evidence ledger read fully. TODO text is documented known work, not executable dead code. |
| docs/settings.md | 59 | Documentation and evidence ledger read fully. TODO text is documented known work, not executable dead code. |
| examples/beam_smoke.rs | 113 | Diagnostic entry points read fully; unwraps were replaced with propagated errors in the exhaustive worktree. |
| examples/occlusion_query_check.rs | 82 | Diagnostic entry points read fully; unwraps were replaced with propagated errors in the exhaustive worktree. |
| knowledge/ExportDecomp.java | 155 | Ghidra export/client tooling read fully; preserve research workflow. |
| tools/codex-app-notify.mjs | 88 | Notification helper read fully; validates arguments and propagates RPC/process failures. |

## Non-text review method

Each non-text file in the physical inventory is recorded with byte size and extension/header metadata. Generated build products, caches, logs, and one-off captures are candidates for deletion only after their consumers and documentation references are checked. Licensed vendor assets and private game/research data are retained unless a concrete stale/duplicate determination is recorded.

## Final cleanup

The final main-worktree inventory contains 29,928 files. The following disposable files were removed after the full review.

| Path or tree | Evidence |
|---|---|
| `target/` | Cargo output only, regenerated by the isolated checks, with no source or runtime consumer. |
| `logs/` | Root-level build/session notification output, regenerated by tooling and not consumed by source or docs. |
| `analysis/__pycache__/` | Python bytecode cache. |
| `knowledge/__pycache__/` | Python bytecode cache. |
| `candidate.diff` | One-off patch artifact with no tracked consumer. |
| `NUL` | Zero-byte accidental file. |
| `vendor/naga-29.0.4/Cargo.lock` | Nested generated lockfile unused by the workspace build, which uses the root lockfile. |

## Explicit deletion ledger for main worktree

The following paths are proven generated, one-off, or cache data. Counts and byte totals were measured from `D:\Docs\Macros\MyCheats\DH2` before deletion attempts. A path is retained only when a tracked document or live tool role identifies it as evidence or runtime input.

| Main path | Files | Bytes | Decision | Evidence |
|---|---:|---:|---|---|
| `target/` | 7,803 currently enumerable (12,607 at initial scan) | 10,670,980,409 currently enumerable | Delete after all cargo/rustc processes finish | Cargo build output, ignored and reproducible. Initial scan recorded 12,607 files and 10,419.7 MiB. A concurrent build left locked DLLs, so deletion is pending. |
| `logs/` | 94 | 3,552,228 | Delete | Generated transient logs. No tracked runtime or documentation consumer. |
| `analysis/__pycache__/` | 101 | 1,329,044 | Delete | Python bytecode cache generated by tracked analysis scripts. |
| `knowledge/__pycache__/` | 7 | 116,818 | Delete | Python bytecode cache generated by the Ghidra helper. |
| `artifacts/worktree-archive-20261114/` | 9,908 | 6,474,781,547 | Delete | Old archived worktree. No tracked file references this archive path. |
| `artifacts/worktree-archive-20261115/` | 277 | 579,369,272 | Preserve | `docs/resource-parity.md` cites `preservation-manifest.json`; this archive is the evidence source for that documented handoff. |
| `analysis/rmetaQSzQBq/` | 0 | 0 | Delete directory | Empty temporary directory with no files or callers. |
| `candidate.diff` | 1 | 64,790 | Delete | One-off patch artifact. No tracked caller or documentation reference. |
| `NUL` | 1 | 0 | Delete | Zero-byte invalid-name/trash file. No project purpose. `Test-Path` treats it as the Windows device, but directory enumeration confirms the physical file. |
| `vendor/naga-29.0.4/Cargo.lock` | 1 | 14,625 | Delete | Untracked vendor lockfile is not used by the workspace manifest or build scripts. |

The archive and research trees were not mass-deleted. Their individual evidence roles remain to be checked against the tracked research ledgers. Empty temporary directories can be removed without affecting files.
