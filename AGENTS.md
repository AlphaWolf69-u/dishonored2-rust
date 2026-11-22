# Agent guidance for the Dishonored 2 Rust rewrite

Keep this file short and operational. It is not a roadmap or a research log.

## Objective and evidence

- The objective is a faithful, playable Rust rewrite using assets from the user's installed Dishonored 2 copy.
- Use the Dishonored 2 Ghidra decompilation dump or MCP whenever a claim about an original mechanic depends on executable code. If Ghidra MCP is unavailable, find other way to use ghidra.
- `140166830` returns in the installed executable. The static dump falsely marks it as nonreturning; inspect caller assembly after that call before translating a diagnostic into a fatal error.
- Implement behavior in the rewrite only when it is supported by original game files, decompiled game code, or measured game behavior. Never invent or substitute any unsupported behavior, regardless of subsystem or implementation detail. If the original behavior is not yet understood, investigate it until it can be implemented from evidence.
- When correcting writing code, first trace how the original game handles the relevant path, then rewrite that behavior in Rust. A special case is not a replacement for the game's algorithm.
- Before starting any research or implementation step, quickly search the Rust rewrite source in `src/`, the existing executable probes and test cases in `analysis/` and `src/` for that original game function or behavior. Use `rg --no-ignore` for `analysis/` (normal ripgrep skips these local-only probes). Reuse work already verified against the game
- Never commit or publish copyrighted game data.

## Ownership and failure response

- Act as the owner of this project's implementation, tools, configuration, generated artifacts, and cleanup. Use the access available to do routine work yourself; do not shift it to the user.
- Treat unexpected behavior as a defect in you implementation or setup until evidence shows otherwise. Do not invoke an unclear engine or a rewrite design choice, environment restriction, or tool policy as an explanation without investigating and identifying the concrete cause. Then fix it.
- Diagnose failures to their root cause, repair the responsible code or setup, and verify the most optimal workflow works again. A copy, bypass, hard-coded exception, or temporary visual trick is not a completed fix; if one is unavoidable, stop and report to user.
- If you need to close the game or a rewrite, close it without asking the user. You are the boss.
- Do not stop working untill you implemented the thing you were asked to implement in its entierty, unless you cannot progress further or need some action from the user.

## Running-game research

- Prefer windowless acquisition checks for agent diagnostics. Never automatically restore or focus a diagnostic window, change the display mode, or fight Alt+Tab/minimization. Automatic visible diagnostic launches are disabled following the user's desktop disruption report.
- Verify loading changes through the existing windowless CPU and production-loader diagnostics before declaring a build ready. Compilation alone does not verify loading.

- Routine read-only diagnostics and closing agent-owned game processes are authorized. Do not automatically launch a visible original game or rewrite, focus/restore a window, or change display mode. A visible launch requires a current explicit user request; diagnostics otherwise remain windowless. Never use a focus helper or diagnostic override to bypass this restriction.
- Launch the original through Steam AppID `403640`, never directly through `Dishonored2.exe`: a direct launch enters the free trial.
- Don't try to control the game yourself, ask human to do it for you. Agents may ask the user to load a specific level or save, select a character or difficulty, move to a location, perform an action, or reproduce a sequence when user input or gameplay is needed. Do routine setup and captures yourself where available tools allow it.
- Use live debugging, breakpoints, memory inspection, and targeted instrumentation to capture function arguments, return values, object layouts, execution paths, and state changes. use the running game when it can resolve an uncertainty more efficiently than further static inspection.
- Be not afraid of corrupting the game/save files. Everything is already backed up.

## Working in this repository

- Write project text as UTF-8. Prefer `apply_patch`; never overwrite source or documentation with the Windows default code page.
- Build and test with the debug (dev) profile, or `cargo check` when only compilation matters. Use `--release` only for the main branch build the user tests from and for performance measurements (timings, frame rate, latency); the release profile uses LTO and takes several times longer.
- ChatGPT/Codex agents only (not Claude): do not check build progress, poll build sessions, inspect build logs/processes for progress, or spend time waiting for builds. For any heavy command that may outlive the current turn, launch `build-and-resume.ps1` windowless with the current `CODEX_THREAD_ID` and the full command in `-CargoArguments`. It records the output and uses `tools/codex-app-notify.mjs` to send the completion result through the desktop app's native `send_message_to_thread` channel. Continue useful project work while the command runs; read its final result only after its chat notification arrives or when the command is otherwise known to have ended.
- The main release invocation is `build --release --locked --features game --bin dishonored2-rust`; pass those arguments through the wrapper rather than launching a foreground release build.
- Game behavior is the naming default: name files, modules, types, functions, fields, constants, shaders and fixtures by responsibility without redundant `Native`, `Original`, `native_` or `original_` qualifiers. This also applies to project-authored dependency patches and diagnostic controls. Mark host integration or deliberate deviations explicitly (for example `bevy_backend`, `debug_` or `approximate_`); keep meaningful comparison provenance in comments and test descriptions. Preserve installed resource names and historical evidence paths.
- Prefer a general asset-format or engine-rule fix over addingdate object-name exceptions. If an exception is needed, record why it is specific.
- When a reported example exposes a class of failures (fish, shutters, pickups, rigid bodies, constraints, or anything else), investigate and implement the class-wide rule. State which asset and entity types are covered and which remain unsupported; do not present an example-specific parser as a complete systemic fix.
- Write a test only when its expected values come from outside the code under test: outputs of the original executable (oracle probes), live measurements of the running game, or installed game data. Never write circular tests that assert code returns what it already returns, tests for behavior you invented, or heuristic tests whose pass/fail threshold is an unsourced number. Spend the time on implementation and evidence instead.
- Keep performance measurable: distinguish startup cost, CPU time, GPU load, frame time, draw calls, and memory rather than guessing from FPS alone.
- Ghidra Large responses are preserved by the project extension under `artifacts/ghidra-tool-output/`; read the named capture or use a smaller Ghidra window to retrieve omitted text.
- DH2 Ghidra MCP uses the shared backend in `.pi/mcp.json`; `.pi/tools/ensure-ghidra.py` starts its single project owner automatically. Use `program: "Dishonored2.exe"`; do not switch projects during concurrent research. After an ACP update, run `node analysis/probe_pi_delegate_tools.mjs` to check that read-only delegates retain `codemode`, `tool_search`, and the `dh2_*` register tools.

## The smallest complete change

Take the first option that fully works:
2. Already in this codebase (a helper, component, service, pattern)? Use it the way the surrounding code does.
3. Standard library or a platform feature? Use it, unless the project has its own. A house component beats a native widget.
4. An installed dependency? Use it. Never add a dependency for a few lines.
5. Can it be one line a reader gets at a glance? One line.


## Resource parity

- Each resource class of the original (image, model, sound bank/source, decl, Iggy file, ...) has one owner module that ports its whole lifecycle from the decompilation: load, GPU upload, residency, streaming, unload, with the original's addresses cited. Other systems request resources from the owner; they never read, upload or cache them their own way.
- `docs/resource-parity.md` is the ledger: per class, its owner, its original lifecycle functions and each one's status (`ported`, `verified`, `blocked: <reason and next step>`, `host: <why the backend differs>`). Update it in the same change that touches an owner. `loading::tests` fails when a kind in the installed load lists has no ledger entry.
- Memory and load cost are compared with the original per memory tag (`TAG_IMAGE`, `TAG_SOUND`, ...), from captures of the original running the same level; the budgets live in `tests/fixtures/` and a regression past them fails a test. Never fix performance without first measuring how the original spends the same resource.
- Where Bevy or wgpu forces a different mechanism, mark the code `bevy_backend`/`approximate_`, state the original behavior it stands in for, and record it as `host:` in the ledger. It is never `ported`.

## Performance work

- The goal is the fastest rewrite with the original's output. Optimizations may change the original's algorithms, architecture, data layouts and scheduling when the rendered result and game behavior stay the same; mark the deviation in code (`bevy_backend`/`approximate_` naming or a comment naming the original behavior it replaces). Anything the player would notice (extra latency, lower precision) stays opt-in.
- Sweep a module completely while it is open; do not fix only its current bottleneck and leave known waste for a later visit. Check it for:
  1. work redone every frame although its inputs did not change (uploads, rebuilds, recomputation);
  2. work repeated within a frame (per draw or per bind group where once per pass suffices);
  3. locks, atomics or shared reference counts hit by several threads in hot loops;
  4. per-frame allocation and freeing (buffers, textures, bind groups, vectors);
  5. serial work or waits on a critical thread that could run in parallel, earlier, or off that thread;
  6. GPU structure: passes, clears, copies, barriers and draws beyond what the output needs or the original issues;
  7. whether the original's algorithm is itself a good one, or a better one gives the same output.
  Fix each finding, or record it in `docs/optimization-opportunities.md` with its estimated gain and the reason it waits.
- Before each change, write down the expected gain and where it should appear (function, thread, GPU pass).
- Measure only the code that changed, not whole-frame time: per-function CPU time from traces (`analysis/ab_function_costs.py`), per-pass GPU time, counts of uploads, lists or draws, averaged over hundreds of frames, with the change switched on and off in the same build. Whole-frame timings drift by about 0.5 ms between runs and hide most single changes
- A result >30% different from the prediction (smaller, larger, or in another place) means a mistake in the change or in the model of the code: find out which before keeping, reverting or moving on. Revert changes that measure no gain.
- Verify unchanged output after every change (matched-view screenshot, barrier and draw counts in a capture) and state the measured before and after values in the commit.


## Repository map

- `src/lib.rs` exposes shared code; `src/assets/` reads installed resources and
  original formats. `src/assets/level.rs` resolves native level companions.
- `src/rendering/` contains verified material, lighting, model and shadow rules;
  `src/rendering/bevy_backend/` integrates those rules with Bevy/GPU resources.
- `src/visibility/` implements understood Tome queries; `src/gameplay/` owns
  clocks, entity runtime and navigation; `src/platform/` owns system settings.
- `src/app/` composes the client in focused modules. `src/bin/` contains entry
  points and diagnostic tools, all using the same library.
- `tests/fixtures/` contains numerical comparisons; `assets/shaders/` contains
  rewrite-authored WGSL. `docs/architecture.md` documents boundaries and checks.
- `vendor/` contains licensed patched dependencies. `artifacts/`, `bin/`,
  `reference/`, and `.pi/` are local-only. No extraction is needed to launch.
