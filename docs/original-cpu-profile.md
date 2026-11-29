# Original CPU system profiling

The original executable is profiled in place through the Steam AppID 403640
launch. The profiler attaches to the running `Dishonored2.exe` after the level
is loaded and never starts the executable directly.

## Engine timing markers

`analysis/profile_original_timing_markers.py` hooks the original
engine timing object at global RVA `0x2274708`, vtable slot `0xa0`. It records
paired type-0/type-1 marker entry and exit events per worker thread and marker
slot, attributes each completed scope to its first game-image caller, and uses
the same QPC clock and Present frame boundary. This preserves the engine's own
scope tags, caller RVAs, per-frame totals, thread ownership, and unmatched
markers alongside the function probe. The production marker capture does not
hook wait APIs and uses the direct interceptor return address for caller mapping
so the measurement does not add synchronization-probe overhead.

## Artifacts

- `artifacts/original-timing-markers-final.json` is the raw engine-marker trace.
- `artifacts/original-timing-markers-final-summary.json` maps marker callers to
  Ghidra functions.
- `artifacts/original-timing-markers-eotw-current.json` and its Markdown report
  contain the current Edge of the World system-boundary capture with readable
  roles derived from the decompiled caller bodies.
- `artifacts/original-present-control-current.json` and its Markdown report
  contain the current low-overhead Present-only control for the loaded Edge of
  the World save. It sends no input and does not claim to measure walking.

These captures measure the systems reached by the loaded level's frame schedule
and its balanced engine timing scopes. They do not claim that every one of the
115k decompiled leaf functions is a separate engine system. Function-entry
traces from earlier private probes are historical evidence and are intentionally
not listed as reproducible project tools.
