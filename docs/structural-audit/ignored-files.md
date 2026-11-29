# Ignored and local-file audit

The project intentionally keeps local research evidence outside version control. The audit covered every local file under the ignored research and runtime directories before cleanup.

| Location | Disposition | Evidence |
| --- | --- | --- |
| `analysis/` | Retained source scripts, reverse-engineering inputs, shader captures, extracted declarations, and evidence cited by the documentation. | The documentation references local analysis captures and the retained files include reusable inputs. |
| `artifacts/` | Retained research captures, extracted game data, RenderDoc captures, ETL traces, and reports. | The README and architecture notes use this directory for private diagnostics and parity evidence. |
| `reference/` | Retained the external reverse-engineering checkout. | It contains the original analysis tools and their inputs. |
| `bin/void-runtime.exe` | Retained. | It is a local runtime/build input and has no generated-cache naming pattern. |
| `config/rewrite.toml` and `mods/README.txt` | Retained. | They are local runtime configuration and mod-folder documentation. |
| `tools/codex-app-notify.mjs` | Retained. | The build wrapper invokes it for completion notifications. |
| `analysis/` generated outputs | Removed 3,388 disposable logs, compiler outputs, lock files, process markers, and temporary binaries. | These files were reproducible outputs with no source or runtime consumer. |
| Python `__pycache__` directories | Removed 41 bytecode files and three empty nested cache directories. | They are interpreter caches with no source consumer. |
| `target/` and other Cargo targets | Retained. | They are build caches used by the normal build workflow. |

No non-ignored untracked files remain. Ignored research evidence remains available locally because it is referenced by the project's research notes.
