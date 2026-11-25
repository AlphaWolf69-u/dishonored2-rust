# Original CPU system profiling

The original executable is profiled in place through the Steam AppID 403640
launch. The profiler attaches to the running `Dishonored2.exe` after the level
is loaded and never starts the executable directly.

## Entry/exit capture

`analysis/profile_original_entry_exit.py` resolves the live DXGI Present method,
records the game-image caller chain, maps the return addresses to the Ghidra
function ranges in `analysis/decompiled/functions.tsv`, and expands those roots
through the static direct-call table in `analysis/decompiled/calls.tsv`.
It installs Frida `Interceptor` callbacks at each selected function entry and
exit. Each callback reads `QueryPerformanceCounter` in the game process. The
report contains inclusive and self nanoseconds, calls per frame, frame number,
thread ownership, Present frame intervals, and wait API totals.

The final representative capture was produced with:

```text
python analysis/profile_original_entry_exit.py --pid <Steam PID> \
  --discovery-seconds 1 --seconds 30 --expand-direct --include-marker-callers \
  --exclude-rva 0x157f40 --exclude-rva 0x61a0a0 \
  --output artifacts/original-entry-exit-profile-final.json
```

The two excluded RVAs are high-frequency timing helpers. Root-only, filtered
expanded, and marker-caller smoke captures all measured an 8.3342 ms median
frame. The unfiltered expansion raised the median to about 9.7 ms, so its
timings are retained as an overhead diagnostic and are not used as the
production result.

## Engine timing markers

`analysis/profile_original_timing_markers.py` additionally hooks the original
engine timing object at global RVA `0x2274708`, vtable slot `0xa0`. It records
paired type-0/type-1 marker entry and exit events per worker thread and marker
slot, attributes each completed scope to its first game-image caller, and uses
the same QPC clock and Present frame boundary. This preserves the engine's own
scope tags, caller RVAs, per-frame totals, thread ownership, and unmatched
markers alongside the function probe. The production marker capture does not
hook wait APIs and uses the direct interceptor return address for caller mapping
so the measurement does not add synchronization-probe overhead.

## Artifacts

- `artifacts/original-entry-exit-profile-final.json` is the raw per-frame
  function trace.
- `artifacts/original-entry-exit-profile-final-summary.json` is the mapped
  per-function summary with source chunks and overhead comparison.
- `artifacts/original-timing-markers-final.json` is the raw engine-marker trace.
- `artifacts/original-timing-markers-final-summary.json` maps marker callers to
  Ghidra functions.
- `artifacts/original-timing-markers-eotw-current.json` and its Markdown report
  contain the current Edge of the World system-boundary capture with readable
  roles derived from the decompiled caller bodies.
- `artifacts/original-present-control-current.json` and its Markdown report
  contain the current low-overhead Present-only control for the loaded Edge of
  the World save. It sends no input and does not claim to measure walking.

The function trace covered 3,601 Present frames over 30 seconds with 60
instrumented frame-stage and engine-timing-caller functions, 32 of which
produced activity in this level. The marker trace covered 3,703 frames and
recorded the balanced engine scopes separately. Function names remain Ghidra
IDs where the executable has no symbols. The report retains the RVA and source
chunk so a decompilation review can assign a semantic subsystem name without
guessing.

These captures measure the systems reached by the loaded level's frame schedule
and its balanced engine timing scopes. They do not claim that every one of the
115k decompiled leaf functions is a separate engine system. Leaf work is
included in its parent system's inclusive duration, while the selected entry
points also report self duration. The discarded walk probe installed 60 Frida
entry/exit hooks and changed the frame cadence, so its frame rate and function
table are not retained as performance evidence.
