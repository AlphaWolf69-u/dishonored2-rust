# Optimization opportunities

## Active validation contract (2026-11-28)

The current optimization lane is debug-only and uses the isolated candidate
worktree. `main` is the control source and receives only individually retained
changes. Every candidate is opt-in through its own environment switch. The
current validation source has twelve candidate switches. `DH2_OPT_SCOPE_PROFILE` is a separate
diagnostic recorder switch and is enabled in both arms, so it is not counted as
a candidate.

The candidate `build-and-resume.ps1` wrapper now defaults to the diagnostic
debug executable and rejects `--release`, preventing an accidental build that
cannot provide the exact-scope evidence required by this lane.

`analysis/validate-opt-contract.ps1` checks that the twelve candidate switches
exist in source, the moving route, offscreen host, six timeline schedules, and
full item/ammo loadout markers are enabled, the batch labels match, and the
wrapper remains debug-only before a validation run.

A
control and a candidate are launched from the same executable, with every
candidate switch disabled in the control and exactly one enabled in the
candidate arm. This removes machine-load drift from the decision instead of
mistaking an unrelated faster run for a source improvement.

Before implementation, each row records the exact function or system being
changed, the predicted direction, and a numeric expected range. The replay
records that named scope, frame p50/p95/p99/max, full-frame timing, and the
equipment, visibility, residency, projectile, light, shadow, and resource
retirement counts. A candidate is retained only when the named scope improves
within the prediction, the full-frame tails do not regress, and the authored
output and resource lifecycle remain identical. A prediction outside the
30-percent tolerance is treated as a model error and investigated before any
retention decision.

The moving route admits every authored equipment entry and every available
ammunition dependency. It uses the normal selection and action input queue so
the measured frame work includes actual walking, equipment transitions, power
use, projectile paths, FX, audio, and retirement. A run with an incomplete
loadout or a stationary camera is invalid for this contract.

The 2026-11-29 validation correction found that `DH2_DEBUG_BENCHMARK_AUDIO=1`
was forcing `PlayerState::debug_free_fly` even when `DH2_BENCHMARK_WALK=1`.
That bypassed player movement and the equipment cycle while still producing
renderer frames. The moving route now keeps the player camera and uses the
placed-camera listener behavior only for fixed-view diagnostics. Its synthetic
900-frame/20-second warmup was also removed. Timing begins at the first fixed
step after the loading owner has admitted renderer and player-resource
readiness.

The loading gate now uses the same `ShadowCaptureReadiness >= 30` threshold as
the benchmark readiness gate. Prediction before this source change: the loading
movie will remain visible for the remaining initial forward-material admission,
then hand off directly to the playable player camera. The measured moving
workload, visibility counts, and resource retirement counts should remain
unchanged because this only moves the presentation boundary earlier or later.

### Audio publication and queue scratch batch (2026-11-29)

Prediction before implementation. The corrected moving route spends about 2.1 ms per frame in
audio systems, including `audio::update_playing_volume`, `audio::level::update`, and
`audio::play_events`. These ten candidates target repeated no-op writes and temporary collection
allocation without changing event order, listener admission, object retirement, or authored resource
lifetimes. Each has its own switch and exact inner scope. The expected direction is lower named-scope
time with unchanged sound-object, event, and retirement counts. No candidate is retained until its
named scope and full-frame tails improve in the same executable.

The previous FX/particle ten-way batch was rejected in full. Eight candidates regressed FPS or frame
tails, `fx-sound-owner-reuse` changed object counts and was invalid, and the two positive-FPS rows
had no valid candidate-specific scope while worsening either p50 or p95. Their switches and source
paths were removed before this audio batch, so this batch cannot retest them.
### World-model transformed-bounds reuse (pending measurement)

Prediction before implementation. `WorldModels::publish_poses` currently recomputes the same transformed model bounds that `shadow_bounds`, interaction queries, and projected-decal receiver publication request later in the frame. Caching the transformed bounds in each live model entry and invalidating it whenever the frame, scale, or descriptor changes should remove duplicate bound transforms. I expect a reduction in `world_models::publish_poses` and its dependent shadow/interaction preparation, with unchanged visibility, shadow, and decal inputs. The candidate must be compared with the same diagnostics-on moving all-ammo workload and retained only if the affected rows improve or remain within measurement noise with unchanged counts.

Result. The paired control reached 55.9 FPS with `post_update_schedule` 13.899 ms and `shadow_tome_gather` 0.575 ms. The bounds-cache candidate reached 53.0 FPS with `post_update_schedule` 15.020 ms and `shadow_tome_gather` 0.583 ms, while visibility counts also moved. The candidate is rejected and its source changes were removed.

### Avoid redundant initial model-bound transform (pending measurement)

Prediction before implementation. `publish_poses` calls `initial_placed_model_query`, which transforms the static placement bounds and then immediately overwrites both `input.bounds` and `input.region` with the current runtime bounds. Constructing the already-required `ModelQueryInput` directly should remove that unused transform per admitted model without changing flags, range, area cutoff, or visibility output. I expect a reduction localized to `world_models::publish_poses`; full frame time may move only within noise.

### World-FX owner pointer reuse (pending measurement)

Prediction before implementation. `WorldParticleState::advance` clones the stable `WorldSounds` owner and dynamic-effect `Arc` every advancing frame even when both owners are unchanged. Pointer comparison before replacement should preserve the same owner lifetimes while avoiding repeated atomic reference-count traffic. I expect a small reduction in `particle_view::advance_view_effects` and `world_particle_state::advance`, with no change to FX notifications, sound ownership, or active-effect counts.

## Offscreen benchmark pipelining and D3D12 debug layer — 2026-11-23

The offscreen benchmark host disabled Bevy's pipelined rendering, so main and
render worlds ran back to back. The visible client keeps pipelining, so
offscreen frame times were roughly main + render instead of the larger of the
two. Prediction: the p50 frame would fall from about 52 ms to about 28 ms, with
unchanged phase costs and counts. The host now keeps pipelining;
`DH2_DEBUG_SERIAL_OFFSCREEN=1` restores the serial step for comparisons with
earlier offscreen numbers. Runtime lifecycle observations remain serial.

Same debug executable, offscreen 1920x1080 EotW low-chaos two-waypoint walk,
diagnostics on, arms interleaved. Serial: 18.2 and 18.9 FPS, p50 53.59 and
52.17 ms. Pipelined: 32.4 and 34.0 FPS, p50 29.85 and 28.36 ms. Visible
6374/100172 in every arm. Accepted.

Debug builds inherited wgpu's `InstanceFlags::debugging()`, which enables the
D3D12 debug layer and validates every recorded command during encoder finish.
Prediction: `host_queue_submit` (14 ms) would fall to a few ms. Same executable
with `WGPU_VALIDATION=0 WGPU_DEBUG=0`: pipelined 40.6 and 41.5 FPS, p50 23.73
and 23.54 ms; `host_queue_submit` 15.0/14.5 -> 3.2/3.2 ms, `render_total`
27.1/25.9 -> 13.5/13.6 ms; visible counts unchanged. The launch now uses the
release instance flags in every profile; `WGPU_VALIDATION=1` / `WGPU_DEBUG=1`
opt back in for validation sessions. The main thread (about 22 ms, PostUpdate
dominated) is now the bound.

Render micro-batch, same session: particle instance/strip records packed as
whole words instead of byte iterators, particle material lookups by borrowed
name instead of a cloned String per draw, particle index-buffer and stencil
binds skipped when unchanged, and shadow draw counters added once per pass
instead of two shared atomics per draw. Prediction: `host_core3d_schedule` /
`host_camera_driver` 0.2-1 ms lower. Measured against the two validation-off
arms above: `render_total` 13.50/13.55 -> 13.35/13.06 ms, `host_camera_driver`
7.00/6.97 -> 6.93/6.77, `local_render` 1.78/1.85 -> 1.67/1.68; FPS 41.0/41.1,
visible counts unchanged. Smaller than predicted but not worse; retained.

`DH2_DEBUG_SYSTEM_TIMELINE=1` (diagnostic build with `--features bevy/trace`
and `bevy_ecs=info` in RUST_LOG) prints each system's mean start, duration and
end inside PostUpdate. The first run showed PostUpdate (~19 ms) as an almost
serial chain: physics -> model poses -> view effects -> visible-model streaming
-> world-model pose publication (2.3 ms, conflicts with the shadow CPU frame
through `WorldModels`) -> parallel shadow CPU (2.0) -> world shadow draws (1.9)
-> local light culling and local shadow draws (2.7) -> shadow frame publication.

## PostUpdate critical-path schedule — 2026-11-23

Bevy 0.19's multithreaded executor starts any other ready system ahead of a
ready exclusive one, and every explicit or auto-inserted `ApplyDeferred` is
exclusive. With the trace timeline the serial chain resolved to scheduling,
not work: (1) the fx_lights `ApplyDeferred` carried the `scene_published`
condition, so Bevy added a second sync point, and both waited for the 1.9 ms
world shadow draw preparation, delaying light culling and model shadow draws;
(2) `publish_poses` held `WorldModels` mutably through render-pose publication
although the shadow CPU frame reads only the entry bounds; (3) the auto sync
point after render poses blocked `particle_view::publish` (no entity reads)
until shadow preparation ended; (4) the audio chain ran ahead of transform
propagation and delayed visibility streaming, though audio reads only local
Transforms. Changes: the condition stays on `fx_lights::publish` and the sync
precedes world shadow draws; `publish_poses` publishes entries plus a
`WorldModelShadowBounds` snapshot and `publish_render_poses` runs beside shadow
preparation; `particle_view::publish` orders after render poses without a sync
point; the audio chain runs after `TransformSystems::Propagate`. Also: cached
local shadow sides no longer build discarded inputs, reused static layers are
not re-stored, and the WORLD mask AND works on 8-byte words.

Prediction: PostUpdate wall time 2-3 ms lower with unchanged counts. Trace
timeline: PostUpdate 20.15 -> 17.50 ms; streaming starts at 5.2 instead of 7.6
ms. Interleaved debug pair (control, candidate, candidate, control): FPS
42.1/41.7 -> 45.7/44.0, p50 23.27/23.53 -> 21.69/22.55 ms, p99 41.3/41.8 ->
25.9/27.6 ms, PostUpdate 19.95/20.18 -> 18.08/18.89 ms; visible 6374/100172
and visible lights [8, 10, 94, 17] in every arm. Retained.

Vegetation wind compute/upload split and hidden world-model view checks.
`update_vegetation_wind` held `Assets<ShaderBuffer>` mutably for its whole
0.78 ms, so it queued behind world shadow draw preparation; it now computes the
instance words from shared reads and `upload_vegetation_wind` only commits them
(words reset when a new instance table is built). `observe_visibility` queried
every surface of ~1,749 world models; a model not shown keeps every surface
Hidden, so it can no longer be view-visible and is skipped. Prediction: about
1 ms of PostUpdate wall time. A first pair ran while another session compiled
(12 rustc processes) and is discarded. Quiet interleaved pair: FPS 41.2/43.7 ->
44.6/44.7, PostUpdate 20.19/19.03 -> 18.43/18.44 ms; visible counts unchanged.
Retained.

Sync point before the parallel shadow CPU frame. `publish_poses` took
`Commands` only to send `AppExit` on error and `stream_visible_models` spawns
scene instances lazily; with both ordered before `prepare_parallel_shadow_cpu`
Bevy inserted an exclusive sync point that waited for unrelated systems (audio,
water). `publish_poses` now writes the exit message directly and the shadow CPU
frame (resources and camera only) follows streaming without a sync point.
Prediction 0.4-0.6 ms of PostUpdate. Quiet interleaved pair: FPS 48.4/48.1 ->
49.8/48.9, p50 20.47/20.63 -> 20.06/20.22 ms, PostUpdate 16.87/17.09 ->
16.36/16.72 ms; visible counts unchanged. The control arm ran 4 FPS faster than
the same executable an hour earlier (machine load), so only same-session
controls are compared. Retained.

Deferred shadow buffer writes, rejected. World and local shadow draw
preparation serialize on `Assets<ShaderBuffer>` and `WorldMatrices`. A
`DeferredAssets` writer (reserved handles for new buffers, staged copies for
rewritten ones, applied by a commit system) and a separate matrix-bank upload
let both preparations hold shared borrows. Prediction: about 0.6 ms off the
shadow tail. The trace timeline confirmed the overlap (local draws started 0.64
ms before world draws ended) for a net 0.4-0.6 ms. The first debug pair showed
47.2/45.7 -> 50.3/49.8 FPS, but a second pair gave controls 50.4/46.5 FPS and
one candidate 49.1 FPS; control spread (PostUpdate 16.2-17.6 ms) exceeded the
effect. The other candidate arm ended with DXGI_ERROR_DEVICE_REMOVED
(0x887A0005), the only device removal in about 45 runs that session. No
established gain and an unexplained device loss: reverted. If revisited, run it
with `WGPU_VALIDATION=1` first and confirm the device loss is unrelated.

The benchmark screenshot (`DH2_BENCHMARK_SCREENSHOT`) now reads the offscreen
host's final image, so matched-view pixel checks need no visible window. Two
runs of one executable at the EotW view differ in about 80k pixels by more than
8 levels (animated water, particles, clocks); compare candidates against that
noise floor, not against zero.

Visibility streaming scans. The texture-demand fold called a fallible
`update` per image entry although slot bounds and association errors are fixed
when the table is prepared; a clean table now takes an infallible fold. The
100k-entry bool counts and 64-instance block tests read eight bytes at a time.
Prediction 0.3-0.5 ms off `stream_visible_models`. Three interleaved arms per
side: `visibility_texture_demands` 0.657/0.658/0.640 -> 0.546/0.539/0.569 ms,
mapping 1.382/1.407/1.382 -> 1.228/1.230/1.284 ms, visibility total
1.800/1.860/1.814 -> 1.628/1.641/1.711 ms; visible 6374/100172 and diffuse
residency 4295/4295 in every arm. The gain (about 0.16 ms) is under half the
prediction: the instance update loop moved only 0.40 -> 0.38 ms, so the byte
scans cost less at opt-level 1 than estimated. Retained.

Shadow CPU frame follow-ups, rejected or dropped after measurement:
- Running the cascade projection queries beside the caster gather: the
  `shadow_world_query` span is 0.06 ms per frame (its projection cache hits),
  so there is nothing to overlap. Not implemented.
- Twelve instead of the original eight aligned caster gather jobs (merged hits
  are identical for any count). Same executable, three interleaved arms each:
  `shadow_tome_gather` 1.433/1.329/1.524 ms (8) vs 1.320/1.305/1.285 ms (12),
  about 0.13 ms where a third (about 0.45 ms) was predicted. The gather is not
  bound by its job count (job imbalance or its serial merge); the original
  count is kept. Next step there: time each job and the merge separately.
- World-model admission (`advance_after_materials`) runs every frame because
  prototypes prewarmed without a scope have no owners, which
  `admission_pending` counts as pending even while entries reference them. It
  is an exclusive system, so it remains a schedule barrier whatever the
  predicate says; its 0.2 ms body sits inside the already serial
  usable-effects chain. Left unchanged.
- Open: `simulate_effects` (about 0.55 ms) starts only when
  `prepare_parallel_shadow_cpu` ends, about 0.8 ms after its last ordered
  predecessor (`particle_view::publish`) finished, and the fx_lights sync and
  world shadow draws wait behind it. Ruled out by measurement or inspection:
  data conflicts (PostUpdate ambiguity report lists none between them), auto
  sync points (no predecessor has deferred parameters; ignoring the render-pose
  sync for `publish_shader_clocks` changed nothing), the executor running on
  the main thread (bevy_ecs 0.19 uses `scope_with_executor(false, ..)`), and
  compute-pool saturation by the caster gather (4 jobs instead of 8: simulation
  still starts 0.13 ms after the shadow frame ends). Next: record the executor's
  ready-set per system (bevy_ecs is not vendored; a timeline of when each
  system becomes ready versus when it starts) to find what holds it.
- Foldhash for the per-frame physics lookup maps (`shared_indices`,
  `rigid_placements`, `initial_rigid_frames`, `animated_collision`) and
  map lookups instead of nested key-string rebuilding in
  `usable_effects::publish`. Three interleaved debug arms per side:
  `physics_frame` 1.578/1.680/2.370 -> 1.581/1.705/1.813 ms, PostUpdate
  16.22/16.49/17.78 -> 16.46/16.69/17.04 ms; no gain (the usable-effects slow
  path does not run on most walk frames, and hashing is not what the physics
  frame pays for). Reverted.

Hot predicates from a 40-second stack sample (1,548 rounds) of the walk.
The caster gather's leaves were `plane_minimum` (82 samples),
`object_distance_rejection_mask` (42) and Tome `word` (29): per-object SSE
helpers left as calls at opt-level 1. They and `sum_yxzw` are now
`#[inline(always)]`. A third of the view-FX step was particle collision against
level triangles (`TriangleBatch::hits` filter and `closest_on_triangle`);
`Triangle::overlaps` now tests the box first, per axis, before the filter and
owner lookups (pure predicates, same result). Three interleaved debug arms per
side: `shadow_tome_gather` 1.561/1.475/1.467 -> 1.436/1.362/1.426 ms,
`parallel_cpu` 2.315/2.202/2.190 -> 2.176/2.080/2.174 ms; PostUpdate and
frame time within run spread; visible counts unchanged. Retained.

Word-skipping the shadow packet gather's mask scan (`WorldMesh::
gather_shadow_packets_with_auxiliary`, 49 samples in the 40-second capture).
Three arms per side: world draws 1.968/1.948/2.052 -> 1.937/1.976/1.878 ms,
local draws 1.678/1.745/1.781 -> 1.618/1.771/1.664 ms; overlapping, no
established gain. Reverted.

Exact-name fast path in `PhysicsScene::entity_frame`. In the 40-second
capture 37 of `publish_poses`' 80 samples were `entity_frame` itself, called
for each of about 1,749 live world-model entries per frame; its identity check
lowercased both names byte by byte. Exact equality (a memory compare) now runs
first; the case-insensitive compare remains for differing spellings, so the
result is unchanged. `DH2_DEBUG_LEGACY_NAME_COMPARE=1` restores the old order.
Same trace executable, system timeline, arms legacy/fast/fast/legacy:
`publish_poses` 1.344/1.488 ms (legacy) vs 1.123/1.100 ms (fast). Retained.

Model caster collection allocated a `surfaces` vector per caster source per
frame (collected through cloned `Result`s); one scratch vector now serves every
source with the same values and first-error order. Three arms per side:
`model_collect` 0.919/0.932/0.955 -> 0.551/0.553/0.568 ms; visible counts
unchanged. Retained.

Batch (one trace build, runtime switch for attribution):
- Rigid world-model transforms are rewritten only when the frame, basis or
  scale changed (`DH2_DEBUG_LEGACY_RIGID_WRITES=1` restores every-frame
  writes). Timeline, arms legacy/new/new/legacy: `publish_render_poses`
  1.189/1.176 -> 0.463/0.431 ms, `mark_dirty_trees` 0.111/0.116 ->
  0.088/0.077 ms. PostUpdate wall time is unchanged (15.74-15.88 ms): render
  poses already run beside the shadow CPU frame, so this is worker CPU saved,
  not critical path.
- The attachment `Models` map uses foldhash and `ComponentPool::get` is
  `#[inline]`. `publish_poses` measured 0.94-1.12 ms against 1.10-1.12 ms
  earlier the same session; equal at worst, identical results. Retained.

Batch (one trace build, control/candidate/candidate/control timelines):
- `stream_visible_models` computes placed-model area queries (pure) on a
  worker beside the texture-demand fold (`scope_with_executor(false, ..)`, so
  the waiting thread runs no unrelated pool work) and applies the accepted
  groups after the fold and light outputs in the original order, so the last
  demand submitter and error steps are unchanged. `stream_visible_models`
  1.589/1.638 -> 1.225/1.245 ms; visible 6374/100172, diffuse residency
  4295/4295 and mip upgrades 568 in every arm.
- Entity `Name` equality and `NameQuery` lookups compare exactly before
  case-insensitively (same result). `publish_poses` 0.991/1.130 ->
  0.962/0.976 ms; other rows within spread. Retained.

Deferred shadow buffer writes, retried and retained. The earlier rejection
rested on one DXGI_ERROR_DEVICE_REMOVED in a candidate arm. The same change
ran a full walk with `WGPU_VALIDATION=1` (D3D12 debug layer and wgpu
validation): no validation errors and no device loss, so the device removal
was not caused by this buffer handling. World and local shadow draw
preparation now stage buffer writes (`DeferredAssets`, committed by
`commit_shadow_buffer_writes`) and read the matrix bank uploaded by
`upload_world_matrices`, so they no longer serialize on
`Assets<ShaderBuffer>`. Same-session pair, three interleaved arms each against
a main build: FPS 53.1/49.7/50.7 -> 53.3/53.3/54.0, PostUpdate
15.15/16.30/15.90 -> 15.08/15.03/14.81 ms; visible counts unchanged.

Std `HashMap`/`HashSet` (SipHash) replaced by hashbrown's (foldhash)
throughout `src/` (about 280 files; `DefaultHasher`/`RandomState` uses that
compute hashes deliberately are unchanged). Iteration order was already
per-run random under std. Pair against the deferred-buffer build: FPS
54.8/55.6/54.4 -> 56.6/55.9/53.9, PostUpdate 14.62/14.35/14.71 ->
14.16/14.37/14.97 ms; within spread, equal or better, identical results.

World-mesh object range validation cached. `gather_shadow_packets_with_auxiliary`
checked every object's visibility range on each call (once per directional
layer and per local shadow side each frame); the mesh is immutable after load,
so the result is computed once (`object_ranges_valid`). Also forced inlining of
`ShadowObjectDistanceQuery::accepts`. Three interleaved arms per side against
main: local draws 2.080/1.923/1.454 -> 1.377/1.830/1.124 ms, PostUpdate
15.21/14.93/14.14 -> 13.88/14.76/13.93 ms, FPS 53.1/54.1/56.6 ->
57.3/54.6/57.4; `shadow_tome_gather` unchanged (1.72/1.69/1.84 vs
1.88/1.65/1.74 ms), so the inline hint itself gained nothing measurable.
Retained.

Compact triangle keys for particle collision, rejected. The per-candidate
filter in `TriangleBatch::hits` was 18 of 93 view-FX samples; a 32-byte
box/owner/filter array instead of full 76-byte triangle records was expected
to cut memory traffic. Same trace executable with a legacy switch, arms
legacy/keys/keys/legacy: `advance_view_effects` 1.262/1.321 ms (legacy) vs
1.292/1.275 ms (keys); no difference, so the test is not memory bound.
Reverted.

Rejected in one batch (three interleaved arms / two trace timelines):
- Vegetation wind centre samples memoised per frame: `update_vegetation_wind`
  0.897/0.942 ms vs 0.871-0.895 ms in earlier same-night timelines; sources
  rarely share centres on this map. Reverted.
- `PreparedRecordCache::new` building sorted, deduplicated ID vectors instead
  of three hash sets: `shadow_prepare_records` 2.883/2.834/2.917 ->
  3.085/2.943/3.043 ms (worse; sorting costs more than the foldhash sets).
  Reverted.

Shadow job balance (`DH2_DEBUG_JOB_TIMES=1`, per-job means over 300 frames):
caster gather jobs 0:0.66 1:0.56 2:0.45 3:0.88 4:0.67 5:0.28 6:0.68 7:0.70 ms
and a 0.28 ms serial merge inside a 1.70 ms `shadow_tome_gather` span; world
shadow layer plans 0:0.34 1:0.21 2:0.37 3:0.73 ms in parallel, then serial
builds 0:0.02 1:0.04 2:0.15 3:0.58 ms inside a 2.13 ms `world_draws` span.
About 0.5-0.6 ms of each span is outside the measured jobs (dispatch or
waiting for workers): next to investigate. Layer 3 (far cascade) dominates
both its plan and its build.

Cascade remap table: the gather merge mapped each hit's logical cascade bits
through a per-hit fold; a 2^active lookup table built once per frame gives the
same masks (`DH2_DEBUG_LEGACY_CASCADE_REMAP=1` restores the fold). Same
executable, arms legacy/table/table/legacy: merge 0.267/0.291/0.314 and
0.272/0.289/0.301 ms vs 0.250/0.278/0.282 and 0.247/0.273/0.287 ms (about
7 percent of the merge). Retained.

Scope waiters no longer tick the compute pool. Job start delays showed the
gather jobs starting within 0.11 ms and finishing by about 0.98 ms while the
gather scope took 1.40 ms: Bevy's `scope()` lets the waiting thread run
unrelated compute-pool tasks and return late (the earlier "Keep Bevy scope
waiters from running Tome query jobs" row). The five per-frame shadow scopes
(caster gather, layer preparation, local projections, world mask parts and
the render thread's directional encoding) now use `scope_with_executor(false,
None, ..)`; `DH2_DEBUG_LEGACY_SCOPE_TICK=1` restores ticking. Same executable,
arms legacy/new interleaved three each: gather scope 1.47/1.40/1.37-1.56 ->
1.09-1.25 ms, `shadow_tome_gather` 1.809/1.673/1.707 -> 1.525/1.447/1.454 ms,
world draws 2.152/2.196/2.299 -> 2.083/1.952/2.010 ms, local draws
2.018/2.057/2.283 -> 1.648/1.877/1.958 ms, `render_total` 13.61/13.75/13.84 ->
13.34/12.91/12.89 ms, PostUpdate 15.35/15.24/15.86 -> 14.94/14.76/14.91 ms, FPS
52.4/52.9/51.1 -> 53.8/54.5/54.1; visible counts unchanged. Retained.

The same waiter rule on the remaining per-frame scopes: audio source
preparation, early Tome query jobs, particle systems, and the vendored
renderer's GPU preprocessing batching (two scopes), chunked render passes and
`bevy_pbr` mesh preparation. Same executable, switch covering all scopes,
three arms each: FPS 56.4/52.0/56.1 (legacy) vs 55.8/55.1/55.9, `prepare`
1.190/1.232/1.181 vs 1.147/1.206/1.140 ms; equal or slightly better. The
command-buffer finishing scope (`render_context` take) got worse without
ticking (`host_queue_submit` 2.977/3.503/2.966 vs 3.132/3.222/3.170 ms): there
the render thread usefully helps finish encoders, so it keeps Bevy's default.

With non-ticking waiters the gather jobs started up to 0.32 ms after the scope
(workers busy with concurrent systems) and the scope was bounded by the
slowest job's start plus duration. The waiting thread now runs last frame's
slowest gather job itself (`spawn_on_scope`); hits are still merged in job
order (`DH2_DEBUG_LEGACY_GATHER_CALLER=1` spawns every job). Same executable,
three arms each: `shadow_tome_gather` 1.445/1.572/1.464 -> 1.407/1.379/1.407
ms, gather scope 1.08-1.25 -> 0.98-1.11 ms; visible counts unchanged.
Retained.

Raw-word shadow uploads, rejected. `upload_shadow_values` encodes `u32` and
`[u32; 8]` arrays through encase, then compares bytes with the live buffer;
their storage encoding equals their memory (a verification run asserting both
encodings matched found no difference). Same executable, arms legacy/raw
three each: layer 3 build 0.565/0.612/0.609 vs 0.570/0.571/0.589 ms, world
draws 2.021/2.183/2.046 vs 2.029/2.027/2.061 ms; no gain. Encoding is not the
far cascade's build cost. Reverted.

Environment switches. Literal `DH2_*` reads were cached per call site
(`env_is!` / `env_present!` in src/lib.rs; 446 reads). Three arms each against
the previous build: FPS 53.0/51.7/51.7 -> 57.1/51.3/52.9, PostUpdate
15.20/15.56/15.56 -> 13.93/15.71/15.25 ms; inconclusive, equal or better.
Most of the switches were then removed outright: 444 distinct `DH2_*`
variables were read, nearly all debug overrides, legacy A/B, verify and trace
toggles of finished experiments. 352 were deleted with their non-default
branches, helpers and three debug-only files (about 7,900 lines); 92 remain
(configuration, benchmark harness, the profiles and timelines in use, and
diagnostics wired into the runtime-lifecycle and action harnesses). An
offscreen walk after the removal kept visible 6374/100172, lights
[80, 44, 395, 91] / [8, 10, 94, 17], diffuse residency 4295/4295, 568 mip
upgrades and the same shadow atlases, at 57.2 FPS.

Effect simulation no longer waits for the shadow CPU frame. A low-threshold
system timeline (rows down to 0.005 ms) resolved the earlier open question:
(1) `audio::stimulus::scheduled` was an exclusive system although it reads
only `WorldSounds`, `LiveEntities`, `PhysicsScene` and appends to
`EntityEvents`; a ready exclusive system in Bevy 0.19 waits for running
systems and holds back later-registered ready ones. It is now an ordinary
system with the same loop (the `&mut World` entry stays for exclusive callers).
(2) `simulate_effects` started together with `publish_shader_clocks`, i.e. at
the shared sync point after render-pose publication, which waited for the
1.7 ms shadow CPU frame; simulation reads resources only, so its five edges
now ignore deferred commands. Trace timeline: the audio chain ends at 6.0
instead of 9.05 ms, simulation starts at 7.53 (right after
`particle_view::publish`) beside the shadow CPU frame, world shadow draws
start right after it, and PostUpdate 14.02 -> 12.61 ms. Normal debug build,
three interleaved arms each: FPS 57.0/55.7/55.0 -> 57.2/57.5/58.6, p50
17.48/17.87/18.09 -> 17.42/17.35/17.01 ms, PostUpdate 14.03/14.44/14.64 ->
13.98/13.88/13.58 ms; visible and light counts unchanged. The trace build
overstates scheduling gains (its per-system span cost lengthens the chain).

Local light culling's Tome sphere query (`cull_small_local_lights`, 0.9 ms,
now on the critical local-shadow branch) spent its samples in
`sphere_intersects_portal`, `SphereCellGraph::query` and the bounds-checked
`tome::float` read; those per-portal helpers and `sphere_portal_gates_allow`
are now `#[inline(always)]`. Three interleaved arms each: `sphere_query_ms`
0.918/0.827/0.746 -> 0.584/0.547/0.565, PostUpdate 13.79/14.22/13.60 ->
13.68/14.03/13.60 ms; visible and light counts unchanged. Retained.

## Heart idle sensor guard — 2026-11-23

Prediction before measurement. `heart::update_frame` was projecting every
registered sensor row and advancing every Heart owner on every gameplay frame,
including frames with no Heart use request, no registered rune/charm rows, no
equipped Heart and no active bark device. The guard keeps the existing path
when any of those authored states is live and skips only the provably idle
case. It should remove the Heart system's roughly 0.47 ms/frame cost on the
saved EotW view without changing Heart behavior.

Accepted after a same-view debug replay. FPS rose from 17.8 to 19.2, p50 frame
time fell from 55.014 ms to 51.163 ms, and visible models, diffuse residency,
light counts and camera input matched. A follow-up profile run measured 19.4
FPS and a 50.990 ms p50. The source guard is retained.

## Particle shadow proxy lookup — 2026-11-23

Prediction before measurement. Particle shadow publication searched every
prepared proxy for each FX surface's source/material identity. A frame-local
map keyed by those immutable identities should make collection linear in the
published surfaces and preserve the same mesh, material and bounds records.
Same-view debug replay accepted the candidate. FPS rose from 19.2 to 19.6,
p50 frame time fell from 51.163 ms to 50.177 ms, visible models and diffuse
residency matched, and directional cache rewrites fell from about 647 to
about 414 per layer while shadow output remained populated.

The follow-up borrowed-key revision avoided transient String-key cloning. Its
same-view replay measured 19.7 FPS and 50.309 ms p50 with the same visible,
residency and shadow-output counts, so it is retained as the final form.

## Active FX-slot sort cache — 2026-11-23

Prediction before measurement. The world-FX owner rebuilt and sorted the
active slot list from its handle map every frame, even when no FX instance was
started or retired. Retaining the sorted list until a handle mutation keeps
the same ascending update order while removing that repeated sort. The
affected cost should appear inside `world_particle_state::advance`, with
unchanged active handles, draw counts, and effect order.

Paired same-executable validation measured 20.0 FPS and 49.87 ms p50 with the
cache versus 19.8 FPS and 50.45 ms p50 with the legacy per-frame rebuild.
PostUpdate fell from 21.87 to 21.38 ms, while visibility and diffuse residency
remained 6374/100172 and 4295/4295. The cache is retained.

## Projected-decal candidate-list cache — 2026-11-23

Prediction before measurement. Projected-decal preparation repeatedly called
the same material-selection predicate for every receiver/projection pair.
Persistent ordered candidate lists keyed by proxy material, world class and
receiver opacity preserve projection order and depth-box filtering while
avoiding repeated scans and temporary vectors. Diagnostics-on debug validation
measured 20.0 FPS and 50.00 ms p50 with visibility 6374/100172 and diffuse
residency 4295/4295. The candidate is retained for the next paired workload.

## Shadow model-collection lookup — 2026-11-22

Prediction before measurement. `collect_model_casters` appeared to rescan each
source's retained render-instance range once per shadow surface. A temporary
surface-to-instance map was tested against the original first-match lookup.
Rejected after the paired actual debug executable replay. `model_collect` rose
from 0.898 to 1.022 ms, while shadow counts, PostUpdate and frame rate did not
improve. The map was removed.

## HUD worker gameplay wait — 2026-11-22

Prediction before measurement. The normal gameplay path waits synchronously
for the asynchronous HUD worker's `HudFrame` event, while `hud_in_flight` is
already retained and prevents a second tick from being sent. Returning from
that receive loop on an empty queue during ordinary gameplay removes the main
thread stall and lets the next frame consume the worker result. Pause and
modal UI retain the existing synchronous handoff. The measured
`hud_movie_wait` scope is expected to fall from about 2.27 ms to the event
poll cost, with HUD draw frames and gameplay resource counts unchanged.
`DH2_LEGACY_HUD_WAIT=1` keeps the blocking path for the paired A/B.

Accepted after a fresh actual debug executable pair on the same offscreen
walk. `hud_movie_wait` fell from 2.333 ms to 0.000 ms per measured frame,
while PostUpdate fell from 19.014 to 18.848 ms. FPS rose from 20.2 to 21.2
and p50 frame time fell from 48.514 to 46.329 ms. Visible instances,
diffuse residency, light counts, shadow submissions and world-model query
counts matched. The candidate retains blocking handoff for open and modal UI.

Fresh pre-feature control rebaseline. A temporary `db5bf17b` worktree used the
same offscreen host, Edge of the World level, two-waypoint walk, 1920×1080
target and 40-second warmup. Its two control arms measured 21.0 and 20.9 FPS
with p50 frame times of 47.080 and 47.225 ms. The current source's HUD-control
arm measured 20.2 FPS and 48.514 ms p50, while the retained HUD wait fix
measured 21.2 FPS and 46.329 ms p50. Shadow submissions were 3,155.8 and
3,097.1 draws in the pre-feature controls versus 3,239.7 and 3,239.0 in the
current arms. These are matched offscreen relative measurements. The earlier
90-FPS claim has no valid capture metadata in the current workspace and is not
used as a numeric acceptance baseline.

## Published world-model iteration and owner fast path — 2026-11-22

Prediction before measurement. `WorldModels::publish_poses` would scan every
entry and call `Models::has` before updating a published model. A retained
live-ID scratch was expected to remove the pending-entry scan and one hash
lookup per published model. A second candidate skipped the attachment render,
identity and joint lookups for world-owned models whose render list is empty.

Rejected after paired hidden debug replays with the same current visibility
policy. The live-ID candidate changed the measured visibility scope from
1,724,225,160 to 1,715,978,880 thread cycles over 400 frames (-0.48%), with
the same 12,000 queries, zero accepted models, visible count 6,374/100,172,
and shadow/resource counts. FPS was 34.5 versus 34.7 and p50 frame time was
27.738 versus 27.944 ms, which does not establish a gain. The owner fast path
raised the same scope to 1,767,642,205 cycles and the combined arm used
1,748,297,950 cycles. PostUpdate was 22.256 ms in the control, 22.832 ms for
the owner candidate, and 22.304 ms for the combined arm. Both changes were
removed.

World-FX empty-chain gating, prediction before measurement. The expanded
world-FX instance carries twelve family heads, and the candidate skipped each
empty family updater while preserving nonempty-chain order and RNG use.
Rejected after a same-executable offscreen pair. The control measured 35.6 FPS,
21.755 ms PostUpdate and p50 27.194 ms. The candidate measured 33.4 FPS,
23.094 ms PostUpdate and p50 28.982 ms. Visibility, draw, texture and shadow
counts matched, but the result moved in the wrong direction, so the candidate
was removed.

## Pier gameplay-schedule isolation — 2026-11-22

Prediction before measurement. The player-active pier profile spends 2.929 ms
in Update and 16.002 ms in PostUpdate, while the pre-gameplay release artifact
has no equivalent gameplay schedule. Temporarily suppressing the feature-owned
Update/PostUpdate groups was intended to isolate their direct CPU cost. The
offscreen suppression arm did not reach the renderer-ready boundary, so it
produced no FPS or CPU result and was discarded. The normal control completed
at 23.0 FPS in the debug build with a 22.327 ms PostUpdate schedule. This is a
debug-only control and is not comparable with the release measurements. No
production scheduling change is retained from this probe.

No-AI grenade-phase guard, prediction before measurement. `ai_managers` invokes
the grenade/AI bridge on every gameplay frame, and that bridge removes and
reinserts `PhysicsScene`, `LiveEntities` and `EntityEvents` before checking its
queues and component rosters. Levels without authored AI, active grenades,
queued cues or timed danger work can return before those structural owner
transfers. The expected gain is limited to the owner handoff and empty phase
checks on those levels. Active AI and grenade rosters continue through the
existing path unchanged. Measure the affected `ai_managers`/grenade scope and
the player-active pier profile before retaining it. Rejected after the paired
debug replay on the saved pier view. Control was 23.0 FPS with 22.883 ms
PostUpdate and 2.221 ms physics, while the guard was 22.6 FPS with 22.791 ms
PostUpdate and 1.863 ms physics. The physics difference did not survive into
the frame result, and the guard is removed.

Empty world-model publication guard, prediction before measurement. The player
active pier profile contains zero `WorldModels` entries, yet
`WorldModels::publish_poses` still calls the shared attachment `Models::update`
path every frame. In the debug direct profile that scope averaged 3.325 ms for
the empty owner. Returning only when both the owner entry table and its live
model table are empty preserves retirement and publication work for nonempty
owners. The affected scope should drop to the guard cost and the same-view
draw, visibility and texture-demand counts must remain unchanged.

World-model range precheck, prediction before measurement. The authored query
function checks `in_model_region` before traversing the Tome, but the runtime
publisher currently constructs and enters the full `visibility_and_area` path
for every admitted world model. Repeat that exact predicate immediately after
the existing region construction and skip the Tome traversal when the model is
outside its authored range. The saved pier has 1,749 published runtime models,
so the affected query scope should fall in proportion to the out-of-range
models. Accepted visibility, area, texture demand and draw counts remain under
the same `model_visible_area_pixels` rule.

Rejected after the paired debug replay. The precheck changed the direct scope
from 3.325 ms to 3.244 ms, within replay noise, so it was removed.

Hidden world-model render publication, prediction before measurement. The pier
contains 1,749 published runtime models whose `Models::visible` flag is false.
`Models::update` still recomputes probe lighting, transforms, skin palettes and
render resources for those hidden models every frame. Keep their frame and
world bounds current for callbacks, while skipping render publication work
until the model is visible. The direct profile's 5.102 ms `models_update`
scope should fall substantially. Hidden surface visibility, model frames and
retirement ownership must remain unchanged.

Accepted in the paired debug replay. `models_update` fell from 5.102 ms to
0.204 ms per frame, and the complete `publish_poses` scope fell from 3.325 ms
to 0.747 ms in the same offscreen workload. Runtime entries remained 1,749,
published models 1,749, and the final draw visibility remained 357/100172.
The debug benchmark rose from 22.4 to 25.8 FPS. The retained change skips
render publication for models whose authored visibility flag is false while
keeping their frame and bounds current.

Fresh release repeat on 2026-11-22 used the saved pier camera, 1920x1080,
40 seconds of warmup and 25 seconds measured, with no visible window. The two
identical runs measured 46.9 and 46.5 FPS, with p50 frame times of 21.037 and
21.023 ms. Main averaged 14.525 and 14.571 ms, while PostUpdate averaged
11.654 and 11.661 ms. Both runs kept 357/100172 visible draws, 4,374/4,374
resident diffuse images, 399,504 shader-buffer bytes per frame and the same
directional shadow draw counts. The absolute offscreen FPS is a controlled
rewrite measurement, not a claim about the user's visible desktop FPS.

Animated-bounds admission, prediction before measurement. Hidden animated
models that neither draw nor cast shadows should not update their render AABB.
The frame and bounds used by interactions remain owned by the world-model
publisher. Rejected after two fresh release runs. The candidate measured 47.1
and 46.7 FPS with 20.900 and 21.056 ms p50 frames, while the preceding pair
measured 46.9 and 46.5 FPS with 21.037 and 21.023 ms p50 frames. PostUpdate
was 11.643 and 11.748 ms in the candidate versus 11.654 and 11.661 ms in the
control pair. Visibility, residency, shader-buffer and shadow counts matched,
but the frame result did not establish a gain, so the condition was removed.

Fresh moving-pier control comparison. The saved pre-feature `db5bf17` release
and the current release used the same two-waypoint walk, 1920x1080 viewport,
shadow preset and current local configuration. The control measured 42.6 FPS
with a 23.269 ms p50 frame, 4,267/100,172 visible instances, 1,255.9 shadow
draws per directional submission and 1,518,232 shadow triangles. The current
release measured 34.4 FPS with a 29.158 ms p50 frame, 4,428/100,172 visible
instances, 1,510.5 shadow draws and 1,801,946 shadow triangles. Both paths
uploaded the same 399,504-byte probe buffer each frame. This identifies the
remaining regression as moving-scene dynamic model/shadow work, rather than a
fixed-camera measurement artifact. The control checkout was temporary and was
removed after the comparison.

## Havok particle collision candidates — 2026-11-21

The optimized Blink arrival replay parked the main thread in Bevy's executor for one 37.88 ms wait. The worker that woke it spent 37 of 38 nearby CPU samples inside Havok particle simulation, including 21 in cached static collision. The host triangle grid rebuilt and sorted its immutable candidate list for every particle query, even when successive particles covered the same cells. The installed game performs separate leaf/contact evaluation (`140fc1370` / `140fe3360`), so the optimization shares the host's coarse list. Prediction before editing. The batch will rebuild once per run of identical cell ranges and preserve each query's exact AABB, owner and filter checks, ordered triangle keys and material results. The baseline's number of adjacent equal ranges predicts the exact number of removed gathers. Any timing reduction should appear in static particle candidate gathering and the affected PostUpdate worker.

The debug Blink replay compared 4,069 candidate lists with zero mismatches. The 1920×1080 same-executable release comparison (`87e88001`, SHA256 `b8978c6dcf16fe04b18bef497c8b67771318e0db06963c0d35a1d3c933e67a09`) ran legacy/current/current/legacy, with normal level retirement in all four runs. Between cast preparation and arrival the two runs per arm made exactly 480 queries. Grid list rebuilds fell from 480 to 407, and gathering used 432,000,026 vs 404,818,083 thread cycles (6.29%). Rebuilds fall by more than cycles because each skipped list has its own cost and the aggregate includes the fixed cost of the observation path. The third PostUpdate after travel remained conspicuous, with 86.23/99.57 ms on the legacy arm and 80.37/95.35 ms on the batched arm. These four individual timings do not establish FPS or parity with the installed game.

Next candidate, prediction before editing. The saved critical-thread trace contains 21 sort samples with the particle collision functions lower in the same stack. Reduce the triangle records sent to the sort by rejecting each cell entry against the exact collision bounds and active owner/filter on collection. This can cost more eligibility checks if the candidate occurs in several cells, and trades the batched arm's 15.2% skipped gathers for a much shorter sort. Both arms retain the same stage scratch buffer, exact ordered matching keys, Havok contact arithmetic, quad pairing and materials. Expected 25–40% fewer cycles in the two static collision passes for the arrival interval. Record raw entries and entries sorted for the same queries, and retain the change only after comparing the actual ordered results and measuring the complete static collision passes in the optimized executable.

The development replay compared all 4,130 ordered hit lists with zero mismatches. The arrival interval sorted 3,940,759 of 5,984,255 raw triangle entries (65.85%). This establishes that only about a third of the raw entries can be culled in this case. The first model overestimated the opportunity because the control already avoids the adjacent gathers, and the candidate checks duplicate entries before deduplication. The optimized comparison times both entire static passes to include that cost.

Rejected as a Blink optimization. The same optimized comparison executable (SHA256 `5114ed6f5cabd205f4eab984e6c707c879d98636a482f106229cbe2bad2b1fa6`) completed all four runs and retired normally. The pass used 1,060,088 vs 1,055,468 cycles per arrival query, with the two paired comparisons in opposite directions. Collection and ordering increased from 528,756 to 609,693 cycles per query (15.3%) even as its sort processed fewer entries. Repeating collection on adjacent cell ranges and checking duplicate keys before the sort offset the work removed. The development parity result stands. The early-filtering path has been removed from the candidate code.

Ordered key-set candidate, prediction before editing. The heavy cast interval visits about 23,747 raw triangle entries per query. Each leaf key fits the immutable level-map index. Mark each occupied word once and emit keys by ascending group, word and bit, so duplicate entries and ordering require no sort over the full list. Small lists continue to use the existing sorter. Restore reuse across matching cell ranges and keep the exact owner, filter, AABB and narrowphase sequence. The representative 1,550,605-triangle level needs 196,864 bytes for the set if used. One retained set and worklist belong to the existing level FX pool, instead of retaining a worklist for every stage. Predict 20–35% fewer cycles within static collision during Blink's arrival interval, with no changes to the ordered leaf lists or GPU workload. Measure the full static passes against the faster measured control, compare key vectors on the same query inputs, and record capacity through the actual level owner.

The development Blink replay verified 3,991 ordered key vectors with zero mismatches and exited through normal level retirement. It collected 26,030,399 raw keys across 3,312 rebuilds. The set ordered 2,539 rebuilds, and 113,220 keys used the ordinary sorter on the remaining short lists. The peak reported capacity of the one shared set and worklist was 1,662,208 bytes, excluding the comparison-only buffer. These are work and capacity observations from one replay.

The 1920×1080 release sequence ran control, bit set, bit set, control in binary `BF3190D5665C6EAF0BD936E2022038A4DFC4191626F6843E210E070CCC4EC728`. All four Blink replays completed level retirement. Between cast preparation and arrival, the measured static collision passes used 1,292,694 thread cycles per query in the control (475 queries) and 557,904 with the bit set (490 queries), a 56.8% reduction. The reduction exceeded the prediction. The arrival interval supplied 15,739 raw keys per query in the control and 11,637 in the candidate, so pass totals include different work. The directly affected candidate-gather scope also fell from 41.17 to 9.25 cycles per raw key. Peak capacity of the shared scratch increased from 1,465,344 to 1,662,208 bytes. This counts one pooled scratch allocation in both arms. The third frame after travel showed 97.78 and 109.30 ms in PostUpdate in the control, and 72.82 and 65.53 ms with the bit set. The hitch remains. Evidence is `dh2-particle-order-release-{current-a,bitmap-b,bitmap-c,current-d}.log` in the Windows temporary directory. These timings describe the measured replay and do not establish whole-frame performance parity.

## Ocean CPU readback publication — 2026-11-21

Prediction before editing. `HeadQueries::record` will remove four completed-ring clones per ocean frame. Each nonempty clone allocates and copies 16 bytes per stored sample, even when that ring has no new result. The replacement copies only the GPU-mapped sample prefix into the existing shared CPU ring when its actual result completes, keeping the previous tail. This removes 64 KiB of reserved private CPU ring capacity per active ocean renderer. Expect lower CPU cycles inside ocean result publication when any completed ring is nonempty. The four GPU buffers, submission count, waits, sample values, and simulation receipt order should match the control.

The same debug executable completed 447 and 442 GPU readbacks in the two 640×360 waterfront replays. Completed-ring clones fell from 45,568 samples (729,088 bytes) to zero. The measured readback and publication scope averaged 17,505 and 10,367 thread cycles per observed frame. The 1920×1080 release comparison completed 597 actual readbacks per arm over 600 frames. Sample clones fell from 61,168 (978,688 bytes) to zero, and the measured scope went from 9,432,570 to 5,328,540 thread cycles (43.51%). Both release runs retired the session normally.

## Hidden runtime model visibility — 2026-11-21

Prediction before measurement. `WorldModels::publish_poses` will issue zero view queries for hidden models. The removed query count should equal the number of admitted hidden models in the measured frames. Move and Show still consume current transforms. Hidden models contribute zero visible draws and zero texture area requests under both policies. Pose and draw publication remain on the existing owners. The cost reduction should appear in the measured visibility loop, with no claimed change to view fidelity, GPU passes or pose work.

The same debug executable issued 2,113 and 30 runtime model queries per frame on the 640×360 waterfront replay, with zero accepted runtime models per frame in both arms. The measured loop averaged 4,497,867 and 3,920,659 thread cycles per frame over 370 and 365 frames. The 1920×1080 release comparison repeated those per-frame counts over 400 frames in each arm and used 1,311,086,068 and 1,097,413,625 thread cycles (16.30%) in the same scope.

Both release comparisons used `3b122d04` (`886C05339CC60172FD8E0784ECE742CF9E0B370CD1FE53CAD1E88B8AFBD449E0`), Edge of the World, and the same waterfront route. Perf figures describe the measured scopes. The visible count covers runtime models in that loop.

## Blink arrival timing — 2026-11-21

In the 640×360 production debug replay, the last travelling frame and the third frame afterward took 69.66 and 143.44 ms in the main schedule. The existing physics scope rose 5.43 ms and the render scope 5.98 ms. The player update took under 0.4 ms in both frames. The saved November 19 instruction capture also found predominantly waiting main-thread samples before recharge. A second debug replay measured 3.47→3.42 ms for HUD receive wait and 4.29→3.22 ms for main-view Tome jobs across a 66.95→149.60 ms main-schedule change. The profiler also records each main schedule's wall time to locate the remaining gap.

The 1920×1080 release replay measured the main schedule at 52.02→93.77 ms and PostUpdate at 46.53→87.70 ms at the same transition. The physics scope fell from 21.43 to 17.67 ms. The observed spike is inside PostUpdate. The affected replay completed normal level retirement.

## Global caster immutable plane validation — 2026-11-18

Prediction before implementation: **7.5% fewer thread cycles in GlobalShadowCasterScratch::gather**, expected range5–10%. The existing passive trace assigns115.24 aggregate CPU ms/s to that function;8.64 CPU ms/s is a model, not an achieved saving or frame-time claim. Investigate a result outside5.25–9.75% before accepting; zero gain requires rejection. The gather already validates every initial active-index list and constructs every reduced list from0..plane_count. Only this proven domain can bypass repeated index validation; public/main-view validation, exact MINPS arithmetic, bounds, NaNs, ordered IDs and cascade masks remain unchanged. No camera/depth cache policy changes.

Verified 2026-11-18 with the same optimized binary: 6,144 calls per variant,
alternating A/B and B/A batches. Baseline used 4,815,201,643 thread cycles;
candidate used 4,377,205,764, a 9.096% reduction in this function. The aggregate
is within 30% of the 7.5% prediction. Ordered IDs and cascade masks match all
eight jobs of each capture before/after measurement; saved original job-0
outputs match all 1,754 / 7 / 38 rows. Decode, allocation of expected rows,
formatting and comparisons are outside the timed loop. Binary SHA256:
14d756791bcb2275b3ac99d9bab4b585cc45fb45e84129f3a738d3583738e5eb.
Raw local evidence: analysis/gameplay-repair-20261116/gather-release-summary.json.
This is not an FPS or whole-frame result.

The first capture's 11.541% gain exceeded the central prediction by over30%,
so its input model was investigated before acceptance. Its different Tome has
70,753 objects and executes 31,652 primary plus 22,856 cascade predicates;
the Dust District Tome has104,096 objects and executes38,362+4,056 or
38,366+8,840. Thus the first removes54,508 repeated validations while scanning
fewer objects, versus42,418/47,206. Reduced list lengths are[8,6,6,6,6] versus
[9,6,6,6,6]. The extra cascade-survivor work explains its larger removed share;
the independent input decoder reproduces original row counts1,754/7/38.
Dust District gains are7.635%/7.961%. No stale query or camera reuse is added.

Opened-module sweep, deferred findings:

Direction-header candidate prediction, before applying:4% fewer aggregate
gather cycles beyond the accepted plane validation; first capture approximately
7%, Dust District A1.5%, B4.5%. Optimized code still performs seven fixed-header
helper calls per primary survivor, including a repeated+0x13c read; actual
captures execute69,741 /14,784 /41,370 such calls. Direction face/bin arithmetic
is already hoisted and must remain unchanged. The proposed change borrows one
stack header per gather, reading each scalar only at its first reached use;
indexed table reads stay checked and lazy malformed-input behavior remains.
One canonical algorithm serves checked and lazy read policies. Same-binary A/B
must isolate the new header against the kept plane optimization, check ordered
outputs for all24 jobs and the saved original rows, and verify that the compiled
control still contains its old helper calls. Investigate a result over30% from
the prediction; revert no gain. No new allocation, persistent cache or table
copy is proposed.

Verified 2026-11-18 with optimized binary SHA256
e83f09d49d73106f322c43a9428d8a75f95f0dc0fcdd65013299a98a572bdb91:
the kept-plane control used5,286,225,162 thread cycles and the lazy-header
candidate5,088,065,485 over6,144 calls each, a3.7486% reduction. All three
variants preserve every ordered ID/mask across24 jobs and the three original
goldens. Fresh matching-PDB assembly confirms the control retains its seven
fixed-header calls, including both+0x13c reads; the candidate replaces them
with first-use reads and keeps all three indexed reads. Case gains are
5.5831%,1.3533%,3.9965%, each within30% of its declared7%,1.5%,4.5% prediction.
Evidence: analysis/gameplay-repair-20261116/direction-header-evidence-20261118.

Limits: the candidate adds initialized-bit branches and318 bytes of code;
several sparse jobs regress. Dust A's AB-order aggregate is−0.53%, BA+3.24%;
Dust B's corresponding values are+1.84%/+6.12%. Raw negative jobs/blocks are
retained, with no unsupported claim about their cause. The measured aggregate
is not a guarantee for every sparse job, nor an FPS/whole-frame result. Do not
compound this number with measurements from a different binary.

- CasterDirection repeats immutable header/direction metadata loads. Potential gain is small/unmeasured; inspect generated code before another certificate since LLVM may hoist them already. Preserve both packed formats and malformed-offset errors.
- Plane sign masks are recomputed per box. Preparing the source's exact22-plane masks may remove comparisons but adds scratch traffic; measure independently before changing SIMD layout or arithmetic.
- Fresh global queries copy eight job slices into independently owned cache rows. Up to eight allocations and8*sum(hit_count) bytes copied per cache miss are concrete; time is unmeasured. Buffer moves/reuse need verified snapshot lease ownership. Scratch cannot alias a retained result, and stale-camera reuse is forbidden.
- Eight scratch outputs reserve full object_count although each aligned job visits roughly an eighth. Potential reserved capacity saving approaches7*object_count*sizeof(GlobalShadowCasterHit); resident-byte saving is not established. Size from actual job ranges and measure lifecycle separately.
- CellTree already streams packed runs into fixed stack batches. Bounded fixed-width unpacking might help but needs generated-code evidence and exact truncated-record handling; no decoded whole-level duplicate is proposed.

Findings of the module sweeps in `AGENTS.md` ("Performance work") that were
not fixed while the module was open. Each entry: what, where, measured or
estimated gain, what it must keep equal to the original, and why it waits.
Remove an entry when it is implemented and measured.

## FX source-readiness scan cache (candidate, 2026-11-28)

`app::usable_effects::publish` currently reconstructs a local source-readiness
memo on every frame, then walks each prepared source's effects and sound event
names again. The current diagnostics-on moving trace attributes roughly
4--6 ms/frame to this function, with larger worst-frame samples. A persistent
cache keyed by source identity and the existing resource, material-binding,
prewarm, image-count, and ready-audio state should remove those repeated scans
after the source roster settles. Prediction before implementation: the exact
`usable_effects::publish` timing should fall by 0.8--2.0 ms/frame and its
worst samples should fall by at least 2 ms, with no change to active FX,
sound admission, image residency, visible count, or resource retirement.
The cache must be invalidated when the wanted-source revision changes or any
readiness stamp changes. It must remain opt-in until a same-binary control and
candidate pair confirms the affected-function gain and unchanged output.
The switch is `DH2_OPT_FX_SOURCE_READY_PERSISTENT`; the existing
`DH2_OPT_FX_SOURCE_READY_MEMO` remains a separate per-publication control.

The first same-binary replay showed the expected local reduction in two
captured `usable_effects::publish` frames (5.155 -> 4.777 ms and 2.838 ->
2.438 ms), but it is not a valid retained result. The control and candidate
ended with different visibility and diffuse capacities (4867/100172 and
4388/4413 versus 4972/100172 and 4389/4416), so the switch remains opt-in and
receives no whole-frame credit until a parity-valid replay is available.

The preceding `DH2_OPT_FRAME_LIMIT_CACHE` pair was rejected. Its control
measured 41.0 FPS with p50/p95/p99/max frame times of 22.659/43.100/59.276/
85.213 ms, while the candidate measured 41.9 FPS and 22.015/42.543/57.661/
91.387 ms. Visibility differed (4780 versus 4923) and diffuse capacity
differed (4412 versus 4415), so the apparent gain is not attributable to the
cache. The switch remains opt-in and the candidate receives no performance
credit.

## Animated world-bounds index (candidate, 2026-11-28)

`equipment_attachment::Models::publish_animated_bounds` scans every live
model and then filters to animated world models on every PostUpdate. The
candidate retains the animated world-model IDs at admission and removes them
at retirement, so bounds publication visits only applicable models.
Prediction: the exact bounds-publication portion of
`world_models::publish_render_poses` falls by 0.1--0.5 ms/frame on the loaded
walk, with unchanged Aabb values, visibility, model count, and retirement.
`DH2_OPT_ANIMATED_BOUNDS_INDEX` remains opt-in until its own control/candidate
pair confirms the scoped timing and output counts.

## Attachment render lookup index (candidate, 2026-11-28)

Prediction before implementation. `equipment_attachment::Models::update`
currently scans every arm render for each live attachment, comparing the
parent entity and authored model name. `DH2_OPT_ATTACHMENT_RENDER_INDEX=1`
builds one per-publication index and preserves the original first-match rule
for duplicate keys. The exact attachment-update scope is predicted to fall by
0.1--0.6 ms/frame on the full-loadout moving workload, with lower worst-frame
samples when several live attachments are present. Arm identity, joint rows,
visibility, bounds, shadow palettes, and retirement ownership must remain
identical. The candidate remains opt-in until a same-binary control/candidate
replay records exact scope timing, worst-frame timing, full-frame percentiles,
and unchanged resource counts.

## Dynamic FX snapshot membership index (candidate, 2026-11-28)

Prediction before implementation. `world_particle_state::sync_dynamic`
currently checks each retained dynamic owner against every entry in the new
snapshot with a nested linear search. `DH2_OPT_FX_SNAPSHOT_INDEX=1` builds a
borrowed `(owner, revision)` set once per changed snapshot and preserves the
same removal order and exact matching keys. The exact `sync_dynamic` scope is
predicted to fall by 0.05--0.35 ms on dynamic-effect frames and to reduce
worst-frame spikes when several projectile, power, and world-FX owners are
active. Dynamic effect creation, pose updates, retirement, sound ownership,
and resource counts must remain unchanged. The candidate remains opt-in until
its own same-binary control/candidate replay records exact scope and full-frame
timings plus equal fidelity/resource counts.

## Direct world-model query construction (candidate, 2026-11-28)

Prediction before implementation. `world_models::publish_poses` computes a
transformed bound inside `initial_placed_model_query`, then immediately
overwrites both `ModelQueryInput::bounds` and `region` with the current runtime
bound and range. `DH2_OPT_MODEL_QUERY_DIRECT=1` constructs the same flags and
fills the current bound directly, leaving the existing range and area query
unchanged. The exact `world_models::publish_poses` scope is predicted to fall
by 0.1--0.8 ms/frame, with the largest reduction on frames admitting many
visible models. Visibility, area cutoffs, light/shadow counts, and retirement
state must match exactly. This candidate remains opt-in until its own same
binary control/candidate replay reports the affected timing, worst-frame and
full-frame percentiles, and equal fidelity/resource counts.

Screen quad parameter staging, 2026-11-17:

- Existing `screen_effects::passes::DistortionPasses::record_vectors` allocates
  the stride-padded material byte vector plus a temporary byte vector for each
  underwater quad. An owner-retained eight-slot staging array can eliminate at
  least `1 + draws.len()` temporary allocations on frames with quads, preserving
  the 224-byte material records and alignment exactly. The added fullscreen FX
  contribution already uploads a fixed 368-byte stack block with no heap
  allocation. This existing quad staging optimization waits for separately
  measured CPU upload costs and numerical/material regression checks; no
  performance claim is made by the current fidelity change.

FX light receiver transport, 2026-11-17:

- `app/setup` reserves the existing local-shadow sampling buffer for the placed
  sources plus the native 128 FX light slots. `shadow_pass/local` still clears
  and uploads the whole buffer. Relative to the placed-only allocation, each
  existing upload adds exactly `64 * (next_power_of_two(placed_count + 128) -
  next_power_of_two(max(placed_count, 1)))` bytes, even when FX slots are idle.
  Reusing `ShaderBufferPatches` could eliminate unchanged suffix writes; the
  possible transport saving is that byte count per upload, not a measured time
  or FPS gain. It waits for verification of source-index stability, withdrawal
  and stale-tail safety in the completed dynamic-light path. The initial fixed
  reservation avoids replacing buffers at flash start; no separate light
  buffer or per-flash allocation was added. Measure only this clear/upload
  function before keeping a later optimization.

SurfaceImpact resource-demand audit, 2026-11-17:

- Implemented, pending combined validation (2026-11-17): `app/water_impacts` no longer scans all material/water combinations or reserves their FX during startup. Source651020 selects only the accepted first-submersion pair: body material-table entry0 or body+6a through092c10, and water declaration+68/+70 according to isOcean+8c. NULL explicitly uses08b6d0/142283fd8's `default_preset` declaration (descriptor142283fc8;0932d0 binds the same lease to materialID0); this correct fallback is preserved. Accepted packets retain the actual two canonical `Arc<Definition>` leases. The existing ContactFX owner resolves only encountered pairs through002c60 and starts them through the same EffectRequests/ticket/tail path. ContactDatabase is borrowed from the actual ContactSounds result prepared on the existing background map worker; no second acquire on the UI thread, metadata worker/hop, reread or additional resource cache occurs. Audio output/mute do not gate metadata, and absent PhysicsScene means genuinely no water-impact work rather than fabricated readiness. Prediction: zero Cartesian startup reservations and zero impact-time material metadata reads, with identical source/default identities, selected effects, packet/RNG/force order, acknowledgment and activation/tails. No FPS/CPU-time/MB gain is measured. Coordinating-worker compilation and full loading/gameplay verification remain pending; this worker ran no builds, tests or launches.

GPU regression audit, 2026-11-17 (read-only renderer review):

- Current release walking sample with GPU timeline enabled:
  `analysis/gameplay-repair-20261116/gpu-passes.log`,
  317 measured frames at 1920x1080. GPU timeline reports 16.976 ms busy and
  6.942 ms between measured systems (23.918 ms total). Broad system costs are
  `render_atmosphere` 4.380 ms, `prepare_scene_depth` 1.882 ms,
  `render_screen_shadow` 1.805 ms, directional shadows 2.264 ms and main opaque
  3.487 ms. These are system boundaries, not individual effect timings. In
  particular, atmosphere includes ocean/water colour, refraction/SSR,
  underwater effects, radial rays and composition; scene-depth preparation
  includes water depth, ocean work, boat masks and alpha-depth copies. The gap
  is not identified as CPU work or diagnostic overhead by this measurement.
  The saved original 5.19 ms fixture is not a matched walking comparison.
- Profiling overhead is uncontrolled in this sample. In
  `vendor/bevy_render-0.19.1/src/renderer/gpu_timeline.rs`, each `mark` creates
  and finishes its own command encoder containing a timestamp. The
  `render_context.rs` system flush adds two such command buffers around every
  system that emitted commands. Frame start additionally submits a standalone
  timestamp buffer directly; frame end adds query resolve, readback copy and
  asynchronous mapping through a four-buffer ring. This changes command-list
  count, submission shape, CPU work and potentially driver/GPU synchronization.
  The implementation does not explicitly wait for GPU completion, but absence
  of an explicit wait does not establish negligible overhead. These system
  intervals and gaps describe the instrumented submission stream; neither its
  observed FPS nor its busy/gap split proves a normal-game GPU bottleneck or
  reproduces the user's FPS loss without an otherwise identical
  timeline-disabled control. `RUNTIME_VIEW`
  counters advance three times per image frame in the observed run and must
  not be used as FPS counters.
- One same-executable timeline-disabled control completed at
  `analysis/gameplay-repair-20261116/gpu-disabled-control.log` (SHA256
  D33D552654F9087E8EC528661D23F7BCBEC56DF7CE9FBA1FD804F74966F67256).
  Existing timeline-on application benchmark: 317 frames / 9.00 s, 35.2 FPS;
  disabled: 324 / 9.02 s, 35.9 FPS. Median/p95/p99 frame times changed from
  27.220/35.002/40.883 ms to 26.715/33.854/38.405 ms. This one control did not
  restore high application throughput; it does not quantify normal GPU busy
  time or prove a particular bottleneck. Both used the same 1920x1080 walking
  route, 6-second warmup and 15-second total timer (about 9 measured seconds).
  Final camera Y differed (188.853 vs 189.902) and visible instances differed
  (4,606 vs 4,773), limiting a fine-grained overhead estimate. The disabled log
  has zero timestamps/resolves/readbacks and a completed benchmark without an
  invalid-rendering report. The result helper retained an unavailable/null
  process exit code and incorrectly rejected the expected zero-sample timeline
  summary; its raw `valid_control: false` is preserved rather than relabeled as
  a verified clean exit. Helper bookkeeping was corrected afterward without
  another run. This is not a comparison with the original game.
- No excessive fog sample count or resolution was established: the active
  downsample default is 1 (half-size world fog), projected shadow sampling is
  eight taps, local scattering traverses actual tile lists capped at 32 lights
  per type with eight shadow steps, and the two-direction filter follows
  original `307530`. The old 64-ray experiment is not active. Screen shadows
  retain the original full-resolution output. The historical second opaque
  colour pass is absent: `ensure_screen_depth_source` inserts a depth prepass,
  then the normal opaque colour pass runs once. Lowering quality is not an
  optimization justified by this audit.
- Proven unused work: `bevy_backend/sun_rays.rs` constructs a private
  `DepthPyramid` from `alpha.full` in `SunRays::new`, creates a view restricted
  to mip 0 (`mip_level_count: Some(1)`), and rebuilds all four mips in
  `SunRays::prepare` on each active frame. Both actual consumers bind that
  single-mip view: `dh2_fog_sun_mask.wgsl:57` and
  `dh2_fog_rays.wgsl:58` sample level 0 only. The installed shader evidence in
  `analysis/fog-rays-shaders.decl:61` and `:195` likewise explicitly samples
  level 0 for sun depth and turbulence depth. This proves no lower-mip
  consumer in this owner; it does not prove that its current depth arithmetic
  is interchangeable with another owner's depth target.
- Candidate same-output change: give this owner a first-mip-only producer,
  preserving the current first-level texel arithmetic, RGBA16F rounding,
  allocation padding, active extent, scale and sampling. The shared producer
  in `coarse_depth.rs:237` currently dispatches one fused four-level kernel;
  this is not three removable dispatches. Remove its unused lower-level
  reductions/stores only in the SunRays variant; keep the common four-level
  owner for actual mip consumers. Do not alias the opaque coarse pyramid:
  this owner's source is the post-water alpha depth. Prediction: identical
  SunRays inputs/output with fewer lower-mip operations/stores and less private
  texture storage. No GPU-time saving has been measured, and this small
  finding does not explain the reported halving of FPS. Implementation waits
  for the renderer owner and targeted measurement.
- Existing deeper measurement paths: `analysis/renderdoc_timings.py` already
  captures an injected original-game target and replays `EventGPUDuration`
  counters into per-event/marker-path CSV without screenshots; it accepts
  `DH2_RDC_MODE`, `DH2_RDC_PID`, `DH2_RDC_CAPTURE` and target-name overrides.
  This is an external capture path, not a resident per-effect timestamp hook,
  and requires an already instrumented compatible process. Existing
  `analysis/record_rgp_capture.ps1` can collect per-pass RGP data, but currently
  launches a visible process and terminates it afterward, so must not be used
  unchanged for an unattended hidden run. `DH2_GPU_TIMELINE=1` and
  `analysis/gameplay-repair-20261116/profile-gpu-passes.ps1` provide only the
  broad system timings above. Fog and screen-shadow render-pass descriptors
  have `timestamp_writes: None`; no existing effect-specific internal timer
  was found in those owners. GPU event capture can subdivide their existing
  labeled passes without generating renderer code or changing effect quality.

Resource lifetime audit follow-ups (full owner inventory and evidence in
`resource-lifetimes.md`):

- Live-movie cycle collection and original weak listeners/Dictionary keys are
  implemented. Sustained menu collection exposed excessive temporary adjacency
  allocations; contiguous edges and the existing pointer-key hasher remove that
  work without changing weak-reference collection timing. Same-build release
  comparison measured 4.862 -> 3.238 ms mean over 29 pause collections per mode
  (172 objects reclaimed in both); further reduction must preserve those
  semantics. No live-heap savings were observed in loading movies, whereas
  pause movies did produce cyclic garbage.
- Some backend caches retain the last view's bindings/area-light handles until
  destination preparation replaces them, while viewport capacity intentionally
  persists. Trace the outgoing-world boundary separately from settled memory
  before tightening release: expected gain is a lower transition peak, not a
  steady-state saving. Keep compiled pipelines and reusable viewport capacity;
  existing shadow static-cache accumulation was already fixed and measured.

- Resolved: Wwise inherited property chains now use immutable flat Arc slices
  with weak actor lookup. Same-binary three-map runs removed 26,280,144 EotW /
  26,479,152 Dust live chain allocation bytes (excluding weak lookup metadata),
  with identical content/request fingerprints and EotW return counts. The flat
  runtime iteration layout is retained; this is not an audio-thread CPU claim.
- Navigation candidates still allocate a temporary Vec per query, as before.
  At roughly 1.4 microseconds/query in the measured release walk, reusable
  per-worker scratch is a low priority. Shared mutable scratch would serialize
  concurrent queries; measure actual allocator CPU before adding ownership
  machinery. The immutable triangle/cell backing is now packed, with no
  per-query compressed-mesh decoding.
- UI gradient ramps remain cached by immutable content across movie opens.
  Constant authored ramps reuse their texture, but an animated sequence of
  distinct ramps could grow that cache. No growth was measured in this audit;
  inspect a real animated-ramp workload and the GDraw ramp lifetime before
  imposing eviction that could add re-uploads. Obsolete bitmap/glyph textures
  now release on movie close; their IDs/generations cannot be reused.

| Opportunity | Where | Gain | Keeps | Status |
|---|---|---|---|---|
| Share parsed immutable Iggy libraries between players | `assets::iggy::acquire`, called by `flash::Player::load_installed` | repeated acquisition returns the same parsed file/relocation identity | separate AVM2/timeline/host state and requesting-player context | resolved: the cache now owns `Rc<IggyFile>`, not raw bytes reparsed per player. Three-map logs retain the same shared font/common/controller/particle library identities. No further raw-byte cache replacement is needed |
| Publish glyph cache changes without copying an entire page | `flash::glyph_cache`, `bevy_backend::flash_ui` | GPU updates only the changed bordered rectangle; one GPU texture per page | immutable CPU page version referenced by each in-flight draw list | GPU finding resolved: dirty-base/version tracking updates rectangles and uses a full update only after skipped history; stale versions retire. CPU `Arc::make_mut` snapshots are intentional when an older extracted frame still owns that version, and incur no copy when exclusive. Removing them without equivalent version storage would corrupt in-flight draws; no CPU copy reduction is claimed |
| Borrow descriptor arrays during FX acquisition | `assets::fx::descriptor_list`, `particles::world_sources` | removes transient generic field/string copies per expanded descriptor; no claimed resident saving | partial-edit constructor defaults for omitted array slots, order and deferred errors | resolved: the same descriptor decoder now returns borrowed Cow field slices through its input lifetime. Both three-map modes selected 941 arrays / 616 entries with identical metadata capacity and particle identities; cloned syntax bytes fell 631,105 -> 0. Empty/default slots and authored ordering remain unchanged |
| Borrow event nodes and link lists from shared graph definitions | `gameplay::effects::{graph,instances}` | eliminates a node/subtree clone per dispatched action and a link-vector clone per emitted output | event ordering, per-instance variable/gate writes and declaration ownership | resolved: step/emit/insertion borrow nodes and output links through a local definition Arc; entry iteration is borrowed across both passes. Source d372bf8 completed the three-map client route. Mutable variables, queues and owner overrides remain instance-local; no CPU-time claim |
| Static collision kept as installed hknp compressed meshes, decoded per query | `gameplay::navigation`, `assets::physworld` | memory: about 216 MB resident at eotw level ready (the 1.55M-triangle copy and its 4 m cell hash) | identical triangles, materials and filters per query (checked on 400 eotw probes) | decided 2026-11-03: keep the decoded triangles. Per-query decoding cost 391 ms/s of CPU on the walk against about 10 ms/s for the copy; a later version walking the mesh's hkcdSimdTree (FUN_141262020: 112-byte nodes, leaves `section << 9 \| primitive << 1 \| 1`) was never measured in game. Revisit only with a cost close to the copy's |
| Prepare the level's listed sound events on all cores | `app::audio::prepare_all` | load: 31 s single-threaded estimate to the measured parallel time (release) | the same prepared events and media | implemented 2026-10-28 (the original prepares them on its load thread) |
| Upload a texture's subresources from one staging buffer | `vendor/bevy_render` `RenderDevice::create_texture_with_data` | peak memory: 4.4 GB of D3D12 staging at level ready (64 KiB minimum per write) | identical texels (`texture_upload_tests`) | implemented 2026-10-31 (9f02587): staging at level ready 158 -> 17 MB |
| Build the world geometry and materials on several threads | `app::setup` world object loop | load: 55-113 s debug, 8 s release single-threaded | the same meshes, materials and instance order | recorded |
| Load the level while the loading screen plays | `app::launch`, `app::setup` | load screen instead of a frozen window for the whole load (about 116 s release) | the same load order and gates | recorded; the original also loads behind its loading screen |
| Visibility diagnostics text only when it is logged | `app::visibility_queries` `diagnostics.pending`, `app::performance::finish_streaming_diagnostics` | about 0.05 ms per frame (two long `format!` strings, a scan of every mesh entity and of 4094 image slots) | the F8 report's 120-frame history | recorded: the F8 history keeps every frame's text; it needs a structured per-frame record formatted only on F8 |
| Keep Bevy scope waiters from running Tome query jobs | `vendor/bevy_render` `write_batched_instance_buffers` and other render-world systems that wait on a `ComputeTaskPool::scope` | 0.30 ms per frame on the render critical path in the eotw sweep (0.89 ms with 6 compute workers): a waiting scope ticks the compute pool and runs a whole Tome query job (about 0.75 ms) inline | the same query jobs and outputs | recorded: needs finer jobs or a scope wait that runs only its own tasks; Bevy's scopes are not vendored |
| Placed-model visibility in parallel or behind a coarse cull | `app::view_geometry::query_placed_models` | 0.28 ms per frame serial on the visibility critical path (static and moving camera) | the same accepted groups and areas, in group order | recorded: per-group tests are independent; a scope on the shared pool risks running unrelated long tasks on this critical thread, as the early Tome query found |
| Texture demand and instance update without full-list scans | `PreparedTextureDemands::submit`, the `stream_visible_models` update loop | 0.30 + 0.33 ms per frame (merged query list with duplicates times images; a 100k-instance scan) | the same per-slot maximum areas and visibility changes | recorded |
| Phase draws carry their mesh ranges instead of looking them up | `vendor/bevy_render` `RenderCommandState::draw`, `bevy_pbr` `DrawMesh`/`SetMeshBindGroup` | the main opaque pass and early prepass spend ~145 ms/s (about 1.6 ms per frame) on Bevy-side per-draw work for ~3200 draws: parameter fetches, entity and mesh hash lookups, slab lookups; wgpu encoding is only ~5 ms/s | identical draw commands in the same order | tried 2026-10-31: a dense table of resident mesh allocations replaced three hash probes per lookup (verified exact over a level run) but measured no total gain (148.9 -> 140.5 -> 148.6 ms/s, within noise): the lookups cost cache misses, which a dense array also takes; reverted. Also tried: draw commands taking the mesh ID and slabs from the phase item keys (verified exact): SetMeshBindGroup 30.6 -> 11.2 ms/s but DrawMesh 45.8 -> 61.4, total unchanged (152.5) - the first touch of each of ~3200 meshes' render data per draw misses cache wherever it happens; reverted. Next: keep each mesh's draw data (vertex/index buffer, ranges, index format and count) in the retained bins, which are only rebuilt for changed entities, so a draw reads it from the bin instead of from per-mesh tables. 2026-11-01 (dbe0ab7): the chunks of each pass now record concurrently with per-worker draw-function copies, which took ~0.8-0.9 ms off the render critical path (static and moving); the per-draw cost itself is unchanged and the retained-bin idea still applies to total CPU |
| Decode looping or repeated sound media once | `assets::wwise::VorbisCursor` (lewton) on the audio callback | 70-80 ms/s of audio-thread CPU while sounds play (sweeping-camera trace) | identical PCM | recorded: needs a memory budget for decoded PCM; compare with how the original streams and caches decoded media. 2026-11-01 sweep traces: decoding comes in bursts of a full core per 20 ms window (median 2 ms), and the 2% slowest frames coincide with them (audio thread 16 ms/frame in slow frames vs 1.7). Not loop wraps: seeking by Ogg page on a wrap (exact once page granules are mapped to recorded true frame indices, since the converted Ogg's granules are not frame indices across block-size changes) changed nothing (86.5 vs 87.4 ms/s) because looping media loop the whole file, so a wrap only reopens at frame 0; reverted. Cause found and fixed (51752cc): at a whole-file loop's seam the resampler's reads alternated between the last and first frames, and each alternation reopened the decoder and re-decoded the whole stream (blocks of 110-157 ms, 5800-8600 packets for 11 voices); the cursor now keeps the first 8192 frames. Sweep: Vorbis 106 -> 57 ms/s, worst 20 ms window 20 -> 4 ms, slow frames 17 -> 8 |
| Ocean per-patch bind groups | `bevy_backend::ocean_scene` | ocean recording ~23 ms/s (sweeping camera) was measured with 148 frustum-culled patches x2 passes; the patch list now uses the original's query path (1403007e0: ARK_RENDERPASS_CULL_OCEAN flag renderer+5fa360, read live as set at eotw) and matches the original's live 134-node tree there (`eotw_ocean_query_culling_matches_running_original`). The shared uniform is serialized once per frame; the bind groups are still recreated each frame | the original's per-patch constant updates | re-measure the ocean recording cost with the query-culled list, then retain bind groups across frames when the patch count is unchanged |
| Indirect mesh drawing (`DH2_DIRECT_MESH_DRAWS=0`) | `vendor/bevy_render` `write_binned_instance_buffers`, `bevy_pbr` `prepare_preprocess_bind_groups` | measured 2026-11-01 at the eotw static view: 58 fps vs direct 98. Two `queue.write_buffer` per multidrawable batch set every frame (each a new D3D12 staging resource, 305 ms/s) and one `unpack_bins` bind group per batch set every frame (149 ms/s). Uploading only changed batch sets brought indirect to 85 fps; caching the bind groups measured no frame gain; both reverted because direct stays ahead: indirect GPU busy 7.8 ms vs 6.5 (`unpack_bins` ~1.1 ms) with the same ~3.5 ms CPU wait | identical images (GPU culling must keep every visible mesh) | recorded: indirect only wins if the CPU wait falls below ~2 ms; the upload-only-when-changed fix also does nothing for a moving camera, where bins change every frame |
| Shadow record preparation while the camera moves | `bevy_backend::shadow_pass::prepare_shadow_records` | 0.18 ms/frame static, 0.91 sweeping (render prepare, ahead of the graph): mesh allocation lookups 20 ms/s, alpha/vegetation bind groups 17 ms/s, the rest per-record work. Measured 2026-11-01: the mesh allocation memo never hits (hits=0 over a whole run) - its epoch includes allocator and RenderAssets change ticks, and 4 meshes are freed and reallocated every frame (below); keying it on a free/slab-reallocation counter and keeping entries 300 frames still gave hits=0. Retaining bindings for 120 submissions gave no gain: the world visible-index buffer in every binding key is a new GPU buffer ~1.2 times per frame (890 new assets from the cascade path's immutable cached-slice generations, 859 from `local_shadow_updates` `build_world_layer` without upload slots, per sweep run) | identical records and bindings | mesh allocation memo implemented 2026-11-02: entries drop per freed mesh (MeshAllocator::freed_meshes) or on a slab buffer replacement instead of on any allocator change; walk: prepare_shadow_records 94.8 -> 58.8 ms/s, fresh 29.5 -> <1.5 ms/s. Cascade static generations written in place 2026-11-02 (one live generation per cascade, so its visible-ID buffer and bind groups survive): walk 71.8 -> 46.6 ms/s (0.71 -> 0.44 ms/frame), world alpha/vegetation bind group creation and drops ~24 ms/s -> below 1.5. Remaining: the image-keyed binding lookups (~10 ms/s) and per-record work |
| Directional static shadow caches that last longer than one frame | `render::render_shadow::parallel_shadow_slice_plan`, `bevy_backend::shadow_pass::directional::encode_layer` | directional shadows are the largest GPU pass while moving (2.06 ms mean on the eotw walk, 4.1 ms in the busiest frame). The original's partial slice update (r_shadowParallelPartialSliceUpdate) redraws each cached cascade's static casters every other frame and reuses the cache only for the frame between: 2129-2130 cache rewrites per cascade in a 30 s walk, 672 in a 10 s static view | the original's shadow pixels | recorded 2026-11-02: an atlas layer can never be left as it is (tried: skip the restore and transfer when the layer already holds an unchanged cache with no dynamic casters; 0 skips, reverted), because the cache generation changes every second frame. The static pass also takes the current time (animated vegetation casters) and the cascade projection follows the camera, so a longer-lived cache (texel-snapped cascades redrawing only newly exposed strips, or static vegetation split out) would change pixels: a design decision, not a same-output optimization. Reusing the cache when an update would draw exactly what it holds (same cascade clip and caster mask; vegetation drawn per frame with the current clock) was measured first on the walk (2026-11-02): the clip was unchanged in 89/93/94% of cascade 1/2/3 rewrites, but the caster mask only in 16/6/2% (it follows the camera's receiver volume, object distance and coarse depth), so it would save ~40 of ~2400 shadow draws per frame and was not implemented. Fixed-size scrolling cascades wait until the rewrite is feature-complete. Open: the share of rewrites whose new mask is a subset of the cached one, and whether each culling term (receiver planes, distance, coarse depth) leaves extra cached casters invisible on screen |
| First-person arms skinned on the GPU | `app::player_arms::update_player_arms`, vendored `bevy_pbr` mesh/prepass vertex shaders | walking: arms skinning 1.3-1.4 ms per frame of main-thread waits (after e6901f4's parallel skinning) plus 0.43 ms of mesh upload on the render thread (after df8da1d); the body model alone is 10391 vertices | the installed skin VS blend (eight byte weights, weightY then MAD weightX, Z/W, second quartet; edge_skeleton::vertex_skin_matrix) | implemented 2026-11-02: bind-pose streams with joints 4..7 in DH2_JointIndexB/WeightB, the DH2_SKIN8 blend in the vendored mesh and prepass shaders (installed order; bitangent = cross(skinned N, T) x sign), the palette published as joint transforms with identity inverse binds. Rest pose matches the CPU-skinned screenshot (arms identical in an 8x diff). Deterministic walk: arm skinning 1.08 -> 0 ms/frame, allocate_and_free_meshes 0.41 -> 0.04, mean frame 10.74 -> 10.18 ms, fps 84.8 -> 88.3; opaque pass 1.874 -> 1.898 ms and prepass 0.391 -> 0.396 ms (within walk variance) |
| CPU-skinned physics placements re-uploaded every frame | `app::physics_skinning::pose_physics_systems` | 4 meshes `modified` every frame (Assets<Mesh>::get_mut + apply_rest_pose), so Bevy re-extracts, frees and reallocates them each frame (`allocate_and_free_meshes` ~0.23 ms/frame) and invalidates any slab-based memo | identical deformed vertices | identical poses skipped 2026-11-02 (the placement keeps its last palette; resting bodies no longer re-skin or re-upload): eotw camera path, skinning 0.13 -> 0.03 ms/frame. Open: GPU skinning from the published palette for bodies that do move |
| Wwise virtual voices (below-threshold behaviour) | `app::audio::graph` `Runtime::frame_inner` | eotw sweep with benchmark audio: audio thread 175 -> 163 ms/s (Sound::sample 75.8 -> 71.4, voice filters 14.1 -> 10.9); 72 one-shot fly/mosquito voices start beyond their attenuation range and stay virtual, while the cost is dominated by audible Vorbis loops | the original's audible output (connections at or below the -96.3 dB threshold) and voice lifetimes | implemented 2026-11-01 (1410fcf50 audibility, 1410fdda0 kill/virtual/return, 1411609c0/141161c80 return modes, 1410dd720 resolution); not covered: voices above two channels (unrouted). The Wwise instance limiter (141115880) is not ported; when it is, threshold-virtual voices (PBI+0x1f8 bit 0, set by 141106180) must stay out of its count |

- `rendering/bevy_backend/particle_meshes.rs`: `by_key` and its per-key lists
  are allocated during each publication; retaining the grouping scratch would
  remove O(active material/source pairs) small allocations per frame. No byte
  or CPU saving has been measured. Waits for a targeted publication A/B; this
  pass does not alter grouping or draw order while adding another direct-surface
  owner. GPU instance/lighting buffers already grow only when required.

- Projected decal receiver publication: shares geometry/palettes but currently
  rebuilds visible receiver transforms and temporary packet lists each frame.
  Cache immutable classification/mesh-layout metadata and reuse list capacity
  after the connected path is verified. Do not gate acquisition on previous-frame
  effect activity: that would delay a newly started effect by one frame.
  Gain is proportional to visible receiver count; not measured yet.
- Direct projected receivers need Bevy's skinned mesh bind-group layout even
  though projection programs borrow the current palette through their own group.
  The host proxy has no independent skeleton. Fixed: `DirectMeshSkin` selects
  the shared skinned binding; palette ownership stays with the source skin and
  no duplicate proxy joint records are allocated.

- Projected decal receiver GPU upload: the connected blood-splat diagnostic
  publishes 4,928 receiver records although only one depth-box proxy is drawn.
  At 64 bytes each this is 315,392 bytes/frame; that depth-box draw needs only
  one 64-byte receiver. Build receiver records lazily when an admitted pair
  actually references them, reusing the per-frame remap scratch. Prediction for
  this view: 4,928 -> 1 records and 315,392 -> 64 uploaded receiver bytes, with
  the same projection, pair count and draw. Implemented with a reused receiver
  index scratch. Measured in the same executable: 315,392 -> 64 receiver
  buffer bytes, one 36-index/one-instance depth-box draw in both modes. The
  predicted byte saving was exact; admission, record calculation and draw
  order are unchanged. Retained.

- Projected decal CPU packet preparation still checks every visible receiver
  per material/layout proxy before rejecting non-overlapping projections. Cache
  immutable classification and use the prepared projection target lists to
  visit only potential receivers after measuring this loop; expected work is
  proportional to admitted targets rather than total visible meshes. This is
  recorded separately from sparse GPU publication, whose byte saving is known.
  Host phase proxies also retain zero-count submissions while inactive to
  admit effects immediately without a one-frame visibility handoff delay.


## Loading scene publication

World-lifetime audit: shadow target caches were keyed by image identity and
survived every world. An actual three-map client run retained 60/121/182 MiB
of directional static-cache textures (3/6/9 owners). Map teardown now releases
world targets and descriptors while retaining compiled pipelines. This is a
lifetime correction required by the persistent runtime; expected live cache
count is three after each destination load. Quality-driven target replacement
inside one world can also leave obsolete target IDs until the world unloads;
pruning those against live render assets is a separate opportunity requiring a
quality-change capture, rather than changing the ordinary shadow hot path here.

`app::level_prepare` now moves archive parsing and map CPU acquisition off the
window/event thread. `app::setup` and audio startup still build their Bevy assets
synchronously after publication. Existing release load traces (`residency-expanded`
and `residency-profile-baseline`, local artifacts) put scene construction at
roughly 7–9 seconds including initial image reads; this can hold the last loading
frame during that phase. Incremental publication would improve event/animation
responsiveness rather than reduce the underlying parser/mesh work. It requires
separating CPU cooking from main-world Assets/Commands publication while keeping
one handle allocator and image owner; a second application/device or private
copy of its asset stores would break ownership. This remains a host scheduling
limitation, not a claim of complete asynchronous scene construction.


The repeated-map production client now retains three directional cache textures
at every load. After correcting suspended custom asset cleanup, weak atlas
associations and outgoing view ownership, the fourth EotW load reserves
3620 MiB across 18 GPU blocks versus 5156 MiB / 23 blocks before; both have
2763 MiB live allocations. Common-before-map upload staging preserves resource
acquisition order without changing allocator block policy or adding gameplay
passes. This measures transition residency, not walking CPU time. Per-world
visibility, decal, alpha-depth and instance-to-image scratch is invalidated
explicitly when its scene owner is added; raw allocator addresses alone cannot
identify a replacement world. Detailed client evidence is in docs/loading.md.


Loading responsiveness follow-up supersedes the synchronous scene-cooking
limitation above: the setup body now prepares payloads/commands on the map
acquisition worker through the live allocators, then publishes once. Initial
base-mip reads also move off the window thread while GPU upload ownership stays
unchanged. The separate audio preparation and shadow-target/static-caster constructors
also move through their same helpers on that worker. Publication and backend
uploads still require measurements: moving meshes alone was not evidence that
every loading stall had gone away. GPU image uploads use the configured soft
budget during loading, restored to the prior host policy before gameplay.

Targeted dev Dust loading trace (`loading-phases-dust`) measures asset publication
3.543 ms, entity publication 2.310 ms and remaining Startup 5.519 ms. Remaining
loading hitches are in backend PrepareAssets (721.466 ms) and the first
transparent draw stage (638.575 ms), not synchronous scene setup. Investigate
which asset types participate in the soft upload budget and first-use draw
initialization before changing them. These are dev diagnostic spans, not
release gameplay CPU or FPS measurements; no walking-performance gain is claimed.

The precise backend trace (`loading-backend-dust`) attributes 691.558 ms to
mesh allocation/upload and 581.237 ms to particle material acquisition, not
ordinary transparent drawing. Expected host change: limit extraction before
the mesh allocator consumes payloads, using the existing loading byte budget;
shader buffers must report their byte size to participate too. Preserve pending
Modified events until actual extraction. Ordinary gameplay has no byte budget.
Particle loading acquires one new material/state variant per frame (cached
variants do not consume the quota), rather than constructing the whole list
inside one draw-stage call. Expected maximum work scales with one admitted
batch or one oversized asset/variant, rather than the whole map. The loading
gate stays closed until the unchanged resource set is complete. A diagnostic
switch restores unbounded acquisition in the same binary for comparison.

Particle image duplication was fixed by the resource lifetime audit: level-scoped
compiled chains and one backend texture per acquired identity, independently of
material/state/sampler. Release EotW: 190 -> 59 uploads, 43,785,808 -> 16,046,296
uploaded bytes, image acquisition/upload CPU 37.240 -> 11.323 ms. The common
image-registry baseline and per-tag original snapshot are recorded in
`resource-lifetimes.md`; cross-family image identity/streaming remains partial.

The transition trace (`loading-teardown`) disproves the hypothesis that deep
world-resource destruction causes the remaining one-second blank interval:
entities take 1.374 / 2.746 ms, publication reset 39.257 / 48.000 ms, total
`LevelLifetime::clear` 86.754 / 96.303 ms. After that, contact-sound `FromWorld`
construction reacquired the destination manifest and contact/sound declarations
on the window thread. This finding is resolved: `AudioPreparation` acquires
that same map-scoped owner on its existing worker, publication supplies it before
map systems run, and unload resets mutable state without reacquisition. The
recorded production run placed 837–866 ms of acquisition on the worker and
measured 117–130 ms transition intervals, with initial/return handoffs succeeding.
See resource-parity.md, Responsive loading and load fade. No new work is queued
for the old one-second main-thread acquisition hypothesis.

Texture streamer module sweep: request flag/order storage now belongs to the
level's FrameRequests; production diagnostics reported growth only on its initial
fill across 1,200 frames. Completion/mailbox vectors still deserve allocation
profiling before any scratch refactor; no bytes or CPU gain is assumed. Unused
diagnostic result formatting is guarded by its enabled history branch. The
actual render submission budget is implemented in report_prepared_diffuse_images
from 14030d1e0, not just at main-world staging. Same-binary 4096/32 KB runs both
submitted 367 jobs / 169,213,952 bytes; the largest observed render frame fell
5,767,168 -> 2,097,152 bytes at the lower limit, with the permitted oversized
final job. This closes the missing upload-budget finding without changing total
submitted data. Settings use the existing generation cache.



## Archive acquisition owner sweep

Manifest lookup now has an implementation batch that uses the retained
catalogue container location and filters selected-index metadata by requested
ids before allocating record names. Production loading/count validation completed with exit 0: discovery scans
are zero, and retained bootstrap/common/EotW records are 1774/27040/21713.
Removed work is whole patch-index discovery parsing and retention/decoding
of unrelated IndexEntry records; no walking-frame gain is claimed.

The adjacent reader changes are implemented: Catalog::read reuses the selected
entry for kind reporting and payload access; catalogue-owned exclusive readers
reuse physical container handles and cached immutable extents. Native container
ownership is 140068720 / 14006a680 / 14006a310. Locks cover checkout/return only,
with independent cursors for concurrent IO/decode. The production three-map
route reported 95,232 acquisitions, 16 opens and 95,216 reuses; no extra payload
cache. This establishes removed operations, not CPU-time or RAM savings.

Shadow target sweep: source-absent atlas wrappers and auxiliary arrays now
retire before revision reuse. Actual three-map loading retired no target within
one map; no GPU-memory reduction is assigned. Resource bindings, mesh allocator
entries and alpha materials already have invalidation/pruning. A live quality
or resolution replacement still needs residency coverage; do not infer it from
map teardown or add a second cleanup for caches already pruned.


UI owner sweep: per-display/per-submission image leases and map-class registry
purge now replace perpetual strong map-image caching. Shared bootstrap/common
identities stay resident. Worker Close also releases its private last_frame,
which otherwise kept a closed movie's library-image/draw references alive until
next Open. Cross-domain scene/UI/particle canonical identity is still separate
work; this change does not claim that unification. Cohesive production retirement completed with exit 0: purges released 2 then 1
registry entries over three maps, with zero live wrapper entries at purge.
No CPU timing or RSS claim is assigned.

Setup model temporary ownership: model_cache/md6_cache are only referenced
through the placement summary, but remain allocated until setup returns after
water/FX/particle acquisition. Their decoded surface vectors are staging, while
published mesh/query/skinning owners hold runtime backing independently.
Implemented retirement before later acquisition: the three-map production run
released vertex/index capacities 30,158,970 / 26,266,368 / 30,158,970 bytes,
excluding metadata and allocator overhead. This removes overlapping live staging;
it is not an observed RSS or gameplay CPU saving. Native model input closes
at 14025aa00's exit; runtime geometry lifetime is a separate owner.


Particle owner sweep for shared image streaming: material image-view changes must
refresh bindings while preserving uniforms and pipelines. ParticlePass now keys
pipelines by draw state, accumulation, distortion and effective lighting mode;
this pass's formats/layout/shader stay fixed. Sampler-driven material rebuilding
reuses those pipeline identities. Production requests 72/94/72 used 18/16/18 unique pipelines (54/78/54 reuses);
no CPU-time claim follows from counts. The subsequent shared 2D route includes
metadata acquisition, scene slots/uploads, demand and binding refresh, with its
production execution completed with exit 0 over EotW/Dust/EotW. The cache-only
retirement follow-up reduced registered 2D identities 57/48/57 -> 54/48/54;
volume uploads remained 9/10/9. Combined binding-refresh counts do not isolate
sampler refresh, which remains unmeasured. All 102 installed bimage7 volumes
have one complete authored mip and no separate levels; there is no missing
finer volume payload to request. This establishes ownership/count changes,
not a targeted CPU-time or total VRAM saving.


Inline image packing sweep: the temporary packed inline chain between BIM
validation and per-mip upload buffers is removed. The common borrowed visitor
retains the existing validation; production A/B matched 4,959 image/target
identities and removed 1,101,966,556 cumulative copying bytes (16 MiB largest
removed temporary). Required owned buffers remain across the IO/render boundary.
Full-mip Image publication still assembles the final contiguous payload from
those owned mip buffers; changing that ownership needs a coherent whole-chain
transfer rather than another duplicate parser or per-mip shared-reference work.
Expected remaining opportunity is one packing copy for whole-chain consumers,
not an assumed resident-memory or walking-CPU reduction. This remaining packing copy is now resolved: direct whole-image preparation
removed 80,400 intermediate mip buffers / 1,102,175,452 cumulative payload bytes
in the three-map comparison, with all 4,963 output identities matching CRC,
descriptors and final bytes. Streaming jobs retain their per-mip payloads.


Particle program lifetime sweep: CameraGpu now retains an Arc of immutable
shader/layout/pipeline objects across maps, keyed by target formats. Active
ParticlePass owns mutable buffers and image/material bindings separately. No
per-frame mutex, added pipeline lookup or pipeline-map copy is introduced.
Same-build EotW/Dust/EotW recreate/reuse production comparison created 52 -> 18
pipelines and 3 -> 1 shader/layout sets, with unchanged image upload counts/
bytes. Dust and the return map created no new states. This closes repeated
map shader compilation for this owner; other pass shader/device residency and
physical allocation accounting remain distinct work.


Probe owner sweep: raw primary/reflection sample vectors and cell occluder
indices survived after CellGeometry construction, with no gameplay readers.
Explicit gameplay preparation retirement now releases 23,425,664 / 19,970,016 /
23,425,664 capacity bytes across EotW/Dust/EotW. Prepared query cells/quads and
probe counts match the retain control; lighting coefficients, spatial planes/
neighbors/tetrahedra and reflection metadata remain live. No per-query decoding
or CPU timing change was introduced. The underlying PRB parser stays complete
for standalone acquisition/inspection. This closes that retained-staging defect.


Typed-image owner sweep (c9b2206, accepted 2026-11-04): source ownership, common
scope and Cube/CubeArray view reuse remove four redundant caustics uploads over
EotW/Dust/EotW (5,592,064 cumulative payload bytes). Used cube/array staging
retires 36,700,160 capacity bytes; one persistent procedural factory replaces
six (ten texture uploads / 1,315,840 bytes avoided). TLF borrow-upload staging
removes exactly four allocations per preparation, with equal first-map required
upload volume. No CPU/GPU time claim. Source descriptors/payload CRCs match.

Former ocean-mask finding (resolved below): earlier versions had a separate
2D upload map and retained compressed CPU chains. The current shared image
owner preserves inline view selection, registers separately indexed mips with
the streamer and hands committed views to ocean consumers. The original EotW
waterfront observation found no finer demand in 900 samples; that observation
is not a claim about every camera or map. Unused prefetched typed sky staging
remains outside the 36,700,160-byte staging-retirement result.


Resolution-retirement finding resolved (14909a0): a culled ocean colour pass
returned before validating viewport targets, so old foam/HDR bindings pinned
960x540 main colour, water depth and opaque inputs. Pre-admission invalidation
removes exactly 21,954,560 B of live GPU allocations at three larger-size
snapshots in a same-binary Dust comparison. Both clients exit 0; finer image
bytes and mip upgrades match at every snapshot. Unchanged-size frames only
compare the cached extent; wave simulation/history, images and size-independent
program/buffer capacity remain. No extra passes or CPU-time claim. This covers
resolution replacement for the observed owners, not unmeasured quality changes.


Water material sweep (d8c086f): removed unread declaration/MAIN-name/options
storage after bank preparation. Root, world and model consumers share parameter
scopes only for the same material/selected program; differing alpha-program
defaults remain separate. Three-map same-binary construction count 12 -> 4,
24,237 -> 8,079 cumulative owned structure/vector bytes, all 12 fingerprints
match. The temporary acquisition map drops before play; no runtime hashing,
locks or reference-count operation was added to view evaluation. This is a
small correctness/ownership cleanup, with no CPU-time or process-RAM claim.


Fixed ocean-mask ownership resolved (0c9e97b): removed OceanScene's private image
uploader and the retained compressed-chain table. ResidentImages supplies fixed
inline handles through normal render-only asset extraction. Three-map shared
acquisitions 17 -> 6 / 14,252,368 -> 5,854,544 cumulative bytes, all seven source
descriptors/content fingerprints match; ocean CPU payload backing is zero at
all three ready snapshots. The later environment-image audit registered separately indexed finer mips
with the shared streamer while preserving inline views by default; the sampled
original EotW waterfront showed zero demand throughout. A diagnostic demand
confirmed view handoff on EotW and Curator boat, as recorded in the parity ledger.


Streaming-owner sweep resolved: direct receiver-to-ready transfer and
map-scoped reusable upload scratch removed the measured temporary batch
capacity and most bookkeeping growth; completed-read paths are borrowed. The
same-build four-level comparison, generation releases and matching image
signatures are recorded in `resource-parity.md`.

`upload_compressed_mips` also creates and submits a command encoder for every
replacement that copies an existing GPU mip chain. The maximum avoidable
submission count is one per such replacement; the actual time and potential
batching benefit are unmeasured. A batching change must preserve the ordering
between each copy, `write_texture` and completion acknowledgement, and must
first be compared with the installed upload path. It is not part of the
current allocation changes.


Material acquisition overlap resolved: the caster passes a single temporary
source buffer to the next matching colour-material resolution. The measured
EotW / Dust / EotW route removed 3,943 reads and 3,464,990 decoded source
bytes, retaining at most 3,073 bytes in that handoff. Admission, source and
colour-resolution input fingerprints match the separate-read control. Loose
overlays retain separate reads. This is acquisition IO and temporary buffer
capacity, not a frame-time or process-RSS measurement.


Sound declaration acquisition overlap resolved: one shared common/level text
owner supplies contact and sound-event preparation. EotW / Dust / EotW
contact reads 28,180 -> 10,162 and decoded bytes 4,428,182 -> 1,611,850;
sound-event reads 5,040 -> 0. Contact and resolved-event fingerprints match.
Mutable overlays retain the separate read path. These are acquisition counts,
not a claim about frame time or process RSS.

Declaration overlay discovery resolved: the production EotW / Dust / EotW
client skipped exactly 9,009 common declaration checks and two bootstrap
manifest checks when the overlay set was empty. Contact and sound signatures
matched the earlier client. Existing per-path checks remain when overlays are
present; there is no claimed gameplay-frame or CPU-time gain.


Material-source handoff prediction (before implementation): world setup often
requests caster admission immediately before resolving the same material for
colour. Keep only the most recent successful caster source until the next
admission or colour request, and transfer it only when its full path matches.
This is a single temporary byte buffer, not a session or map-resident raw
material cache. Bypass the handoff if overlays are enabled. On EotW / Dust /
EotW, each matched transfer should eliminate exactly one archive read and its
source bytes; unmatched sources follow the old path. Measure transfers,
source bytes and source/admission fingerprints in the same production client
with handoff enabled and disabled, and track the largest held source capacity.
No frame-time or process-RSS gain is predicted.


Ocean environment view ownership comparison: a prior production Institute
camera path crossed from the world environment into the exterior area.
Retiring names outside the active selection removed one `_white` view lease;
that builtin remains shared and resident, so this does not establish a GPU
allocation saving. The selected views and source fingerprints matched. Do not
add four path comparisons per frame and retain another set of names for this
observed result. A stale view after an independently streamed inactive image
replacement remains a conditional possibility, but no normal producer was
observed in the waterfront capture. Evidence: local
`artifacts/ocean-area-final-comparison.json` and its paired client logs.


Archive overlay lookup prediction (before implementation): every
`Catalog::overlay_file` call currently normalizes a path even when the
catalog contains no overlay files. The three-map production client recorded
at least 72,704 archive reader acquisitions, each preceded by an overlay
lookup, with an empty overlay set. The material handoff in the next client
removes up to 3,943 of those reads, and the arm-rig handoff removes more;
expect roughly 68,000–73,000 remaining acquisitions at a comparable checkpoint,
with additional overlay lookups outside those acquisitions. Returning
immediately for an empty set removes their path-string allocations without
changing archive reads, lookup results, or the nonempty-overlay path. This
affects resource acquisition, including late reads; count calls and compare
resource fingerprints rather than infer whole-frame speed or RSS savings.


Player arm rig handoff prediction (before implementation): `load_arm`
loads and parses each arm rig, then `load_body` loads both rigs a second
time for Midnight scene aliases and skeleton validation. The original
resource lookup `1400607f0` reuses acquired definitions; `1407021d0`
constructs per-instance animation state separately. Return only each first rig's aliases and rest pose with its arm and borrow
them during scene preparation. For the ordinary two-arm
player this removes exactly two of five rig loads per level (body plus two
loads for each arm become body plus one per arm), including each repeated
skeleton, MD6 and animset source. Both rig values were already needed during
setup; these inputs release after scene preparation. The first arm's scene
inputs are kept slightly earlier while the second arm is constructed, so a
lower peak RSS is not assumed. If overlays are present,
keep separate reads so a live modified file is not silently cached. Compare
actual source reads, rig content and scene/clip fingerprints in a matched
production sequence. No gameplay-frame or process-RSS gain is predicted.


Player arm scene aliases: the EotW / Dust / EotW Corvo production client
requested exactly 200 animation paths per load, with 200 distinct paths on each
load. Thus the proposed alias-map handoff cannot save any of those measured
clip requests and has not been added. Other characters and scene graphs were
not exercised. Evidence: `artifacts/material-handoff-shared.err` animation
acquisition records.


Loading read-history allocation prediction (before implementation): the
host progress approximation normalizes every acquired path into two new
strings and allocates a kind string before attempting a HashSet insertion,
even for paths already present. Normalized lowercase paths can be looked up
by reference; allocate a stored path only on first insertion, and allocate
a kind only on its first use. Paths needing normalization retain the same
ASCII case and separator rules. The three-map client already observed tens
of thousands of archive acquisitions and far fewer distinct history names,
so repeated canonical reads should need zero path/kind allocations instead
of at least three each. Count borrowed paths, new identities and kind
insertions in a production comparison with the former allocation behavior
selectable; both modes derive late-read decisions from insertion, so the
control is not a byte-for-byte copy of the former implementation. Verify
progress, late-read identities and resource fingerprints. A diagnostic
thread-cycle counter around only `loading::read` will compare average work
per read; expect it not to increase, and investigate a change over 30% in
either direction. The counter adds the same instrumentation to both modes
and cycles are not elapsed time. No process-RSS or gameplay-frame gain is
assumed from allocation counts.


Physics-material source overlap is resolved: the three-map production route
reduced physics source reads 749 -> 62 and initial contact reads by 45, with
matching resolved material and contact signatures. World, collision, machinery
and startup still resolve typed values separately; a shared parsed-value owner
would need its own memory and affected-CPU measurements before it is justified.

Animation, Iggy, UI bitmap, localization and render-parameter caches return
resident resources for the same catalog. The original registry lookup
`1400607f0` / `14005feb0` likewise returns an existing identity. In-place mod
edits alone do not establish a reload boundary; do not bypass those caches
without evidence for one. Mutable load-list and map-info acquisition have
separate handling because they are descriptors rather than resident payloads.

Trigger-shape source ownership: immutable HKX source and parsed schema now
release after physics scene initialization, once the root mass result is
retained. Query geometry, bounds and headers remain; mutable shapes retain
their source. The EotW / Dust clients released 7,090,184 / 6,253,494 bytes of
source and schema capacities, with matching geometry and mass fingerprints.
The cached mass field has its own per-shape cost; these are not net RSS
measurements. The release comparison subsequently measured 205,954,140 ->
229,400,255 thread cycles (11.4% more) for trigger acquisition plus source
retirement over EotW / Dust return / EotW. This preparation cost is separate
from gameplay-frame CPU. The shape-sharing work below addresses repeated reads
and parsing; measure its net cost before claiming that it offsets this increase.

Trigger source-retirement prediction: the prior installed-data audit found
5,576 trigger shape assets across 36 worlds and no mutable ones. After scene
initialization, capture each immutable root's mass-property result, including
any deferred error, and release the source bytes and schema while keeping the
query geometry, header and bounds. Mutable sources must remain live. Predict
one released source/schema per immutable shape and unchanged collision/query
and mass values; one additional mass-property lookup per immutable shape is
startup work. Compare actual released capacities and affected acquisition CPU
in same-build retained/released clients. Counts across all installed worlds do
not represent simultaneous residency or a process-RSS saving.

Before the release CPU measurement, the expected cost of those extra lookups
is less than 30% of trigger shape acquisition, which already parses each HKX
and constructs query geometry. Measure acquisition and retirement on the
loading thread separately, then investigate if their combined cost differs by
more than that bound. This is a startup prediction, not a gameplay-FPS claim.

Trigger acquisition overlap prediction: area/wind preparation reads shape
files through `TriggerVolume::load`, while the physics scene separately reads
trigger shape files into `TriggerAssets`. The original trigger initializer
`140779530` calls `14008c840`, which acquires the shape through the shared
resource registry `1400607f0`. At least one path is expected to
overlap in EotW because both are derived from authored trigger placements.
Record successful paths and source-byte fingerprints in a production route
before proposing a shared owner; different trigger recipes or geometry needs
may mean the apparent overlap does not exist. No saving is assumed until
the path overlap and output requirements are measured.

Trigger acquisition overlap result: the four-map production route found
400 / 184 / 31 / 400 repeated reads after matching path, size and CRC;
the potential avoided decoded bytes total 5,983,276. EotW's 204 distinct
area/wind shapes all reappear in physics, and 196 of them are also reread by
the other area/wind consumer. The original `140779530 -> 14008c840 ->
1400607f0` resolves a shared shape identity. A shared preparation owner must
keep the different world-space volume and physics query representations,
retain sources until all consumers have finished, and avoid adding unbounded
or cross-map source residency. Measure peak source/schema capacity and the
affected acquisition CPU as well as matching shape output fingerprints.
Evidence: local `artifacts/trigger-overlap-comparison.json`.

Trigger shared-source prediction before implementation: retain one immutable
HKX source and parsed schema for each shape first requested by area loading,
share it with matching physics and wind preparation, and drop the preparation
owner after wind preparation. Do not retain new physics-only or late-wind
shapes in that owner; mutable overlays retain separate acquisitions. The
measured route should avoid exactly 1,015 reads and 5,983,276 cumulative
decoded bytes, with unchanged area, wind and physics shape data. In the four
sampled maps every volume source also appears in physics, so the shared source
and physics leases should refer to the same allocation rather than duplicate
it. Count cache capacity, final sole-owner releases, per-consumer source
fingerprints and changed acquisition CPU; other maps can have unmatched
sources, so a universal peak-memory reduction is not assumed.

The production comparison avoided 1,013 reads and 5,973,956 decoded bytes.
The difference from the prediction is two wind-only inputs: water-volume
shapes are excluded from ordinary area preparation, so those inputs were not
available in the early-area cache. Source CRCs and the ordered area, wind and
physics results matched. The final cache releases were 204 / 92 / 15 / 204
sole-owned sources for EotW / Dust / Dust return / EotW. A same-binary release
comparison for EotW / Dust return / EotW, including source retirement, measured
trigger acquisition plus retirement at 193,581,570 -> 147,945,420 thread
cycles. The adjacent area-preparation totals were 171,343,830 -> 177,449,860
cycles. Together these affected preparation spans fell about 10.8%; neither
measurement is gameplay-frame time. Parent-layer sharing was enabled in both
modes and is measured separately. Evidence: local
`artifacts/shape-parent-perf-comparison.json`.

Area-environment acquisition prediction: `level_prepare` resolves every
authored environment volume once for the area selection and again for the
physics/environment list. The previous production route created 204 / 92 /
204 ordinary area shapes; each required a resolved environment in both passes.
Reusing the first resolved volume list for area preparation should eliminate
at least 500 repeated resolutions over that route, while retaining the same
area order, trigger geometry, profiles and separate live consumers. Water
volumes may add to that count. Mutable overlays require the previous separate
reads. Compare resolution/read counts and ordered profile/area signatures in
the same production sequence; this is loading work, not a frame-time or RSS
prediction.

Area-environment acquisition result: the same-binary three-map clients matched
all ordered geometry and profile signatures; resolutions fell 1,000 -> 500,
inherited reads 2,636 -> 1,318 and cumulative decoded bytes 19,793,854 ->
9,896,927. This is load I/O, not an RSS or frame-time measurement. A targeted
release CPU comparison remains pending.

Environment-volume residency prediction: after area preparation, the live
`EnvironmentVolumes` consumers read only placement identity/position, water
classification and surface material. Full placement strings and resolved
parameter layers remain duplicated alongside `AreaEnvironment` without a
runtime reader in those consumers. Move the parameters into the area owner,
publish only the fields used by physics, setup and water, and release the
remaining preparation data. Ordinary areas should avoid one parameter clone;
water profiles' unconsumed parameter layers should release entirely. Compare
the retained field capacities, resolved area/profile fingerprints and water
selection in real map transitions. This predicts lower live owner storage,
not an exact RSS or frame-time change; count actual data before reporting it.

Environment-volume residency result: retained/compact four-map clients
matched area geometry, compact volume values including Dust return's water
profile, trigger/physics and other recorded resource fingerprints. The
counted source-profile/placement capacities plus source-to-runtime vector
capacity change were 11,403,356 / 5,441,286 / 936,718 / 11,403,356 bytes
for EotW / Dust / Dust return / EotW. The area parameter capacities matched;
these are owner allocation capacities, not process RSS or a camera-in-water
selection measurement. Local evidence: `artifacts/compact-volume-comparison.json`.

Water selection allocation: `app::water_scene` converts the selected
volume's `surface_material` from `&str` to a new `Arc<str>` on each query
publication. A volume-owned Arc could replace that allocation with a reference
clone, preserving the material string and selection order. The gain is one
allocation per completed publication with a selected material; the actual
publication frequency and affected CPU have not yet been measured. Verify
selection and measure the affected function over a moving underwater workload
before changing this per-frame path.

Localization values: `assets::lang::StringTable` stores a separate owned copy
of each translated value in both the key and numeric-ID maps. Sharing one
immutable value between the two indexes could remove approximately one value
allocation per entry, offset by the shared-owner header and representation
cost. The original's ID lookup is `1401653e0`. Count actual translated value
bytes and profile both lookup paths before choosing a representation; keeping
borrowed `&str` results and lookup behavior is required, and no memory or CPU
saving is yet measured.
An installed-data scan counted 6,226 uncomplicated Russian entries containing
1,026,738 UTF-8 value bytes; escaped or otherwise complex entries are excluded.
Those values are duplicated by the current two-map parser. This is a lower
bound on logical duplicated text, not the net saving after shared-owner and
allocator overhead. Evidence: local `artifacts/language-value-inventory.json`.
The existing original EotW capture reports 547,888 bytes under LANGDICT; its
fixture does not identify the active language, so it is not a comparable
Russian-table budget.
Before the ownership change, predict that sharing each immutable value will
remove roughly one full translated-value allocation per entry, offset by the
shared allocation header and different hash-map slot widths. Lookup remains
one hash-map search followed by a borrowed string view, with no runtime lock or
reference-count change; compare the two lookup paths on installed values and
measure table capacity before claiming net savings.
The first same-binary release diagnostic on the Russian table measured 6,226
entries, 2,530,346 bytes of former value-string capacity, and 1,026,738
shared UTF-8 payload bytes. The current toolchain lays out the corresponding
Arc allocations at 1,148,208 bytes including headers and alignment; the
value allocations therefore request 1,382,138 fewer bytes, excluding
allocator bookkeeping and process RSS. Both map value slots also shrink
from String to Arc<str>; their physical bucket sizes are not included here.
In one 16-sweep diagnostic over installed keys, key lookups measured
29,449,350 -> 22,949,640 thread cycles and ID lookups 6,306,265 ->
5,395,635. A repeat measured 31,738,731 -> 23,562,945 for keys and
5,440,890 -> 3,539,725 for IDs; another run was 30,447,374 -> 23,042,880
and 9,642,675 -> 6,033,265. Numeric-ID differences vary, and smaller map
slots and different hash-table seeds can affect cache behavior; the runs
show no detected lookup regression but do not establish a fixed speedup.
These are affected lookup spans, not frame time. Original
LANGDICT capture language is not identified and cannot be used as a
same-language memory comparison. Evidence: local language-perf logs.
The same parser also clones every original key into a temporary collision map
and computes its ID twice. Moving the key into the map through its entry API
should remove one key allocation and one key-hash computation per parsed
non-colliding entry, while retaining the original key in collision errors.
That changes startup parsing only, not lookup. Count entries and verify the
collision behavior and output against installed data before accepting it.
The follow-up diagnostic on the 6,226 installed Russian keys removed 6,226
temporary key clones; isolated index preparation measured 3,726,310 ->
2,902,970 thread cycles, and a repeat 5,781,860 -> 3,577,770. These are
short startup spans rather than frame timings. The same error message uses
the retained original key for collisions; that error path was reviewed in
source, not exercised by the successful installed-table run.
Localization key lookup also allocates a lowercase String even for keys
that are already lowercase. Borrowing such keys could avoid one allocation
per qualifying call, but would add a byte scan; the actual key mix, call
frequency and affected CPU are not measured. Profile those before changing
this hot lookup, preserving ASCII-only case semantics and missing-key behavior.

Area containment work: environment tracks independently traverse the same
area list and call `contains` for their current point. Reusing one ordered
selection per view/update could remove repeated geometry queries, but the
affected CPU time and the number of genuinely shared points are unmeasured.
Track timing and positions first; preserve query timing, area precedence and
independent camera/body views before changing this gameplay-frame path.

Environment declaration layers: each profile currently owns its parsed
inheritance layers as separate strings and vectors. A shared parent declaration
is expected to occur in more than one EotW profile. Count distinct layer
content, duplicate capacities and actual owner lifetimes before considering
sharing; preserve per-profile layer order and hot-path parameter lookup cost.
No resident saving is claimed from inheritance depth alone.

Environment parent preparation prediction: direct installed entity-text
inspection found 204 Edge of the World area environment strings using two
immediate parent names (119 and 85 entries), plus one separate shrine entry.
Dust has 92 area entries using eight immediate parents plus one shrine entry;
Dust return has 16 entries using four parents. A level-scoped cache of parsed
immutable parent layers should avoid at least 202 + 84 + 12 + 202 = 500
immediate-parent reads on the four-level route, with additional savings for
shared ancestors. Root inline parameters remain per volume. Clone the parsed
layers into the existing live representation so layer precedence, consumers
and gameplay lookup do not change; release the temporary cache at the end of
preparation. Bypass sharing for mutable overlays. Compare full profile/area
signatures and changed loading CPU; temporary cache capacity and persistent
profile memory are separate measurements. Evidence: local
`artifacts/environment-parent-scan.json`.

A subsequent installed-data scan found 2,853 environment strings across all
36 map entity files, with at least 2,738 repeated immediate-parent occurrences
within their respective maps (the report retains at most 20 parent names per
map). This establishes a broad candidate, not a measured saving or proof of
runtime equivalence for all maps. Evidence: local
`artifacts/environment-parent-all-maps.json`.

Map-info fallback ownership prediction: when an indexed declaration cannot
be read, `disable_index` permanently switches this registry to reference scans
and clears its index and declaration table. Its `resolved` table is then
never read again but still pins prior declaration Arcs. Clearing that table at
the same transition should release only cache-owned references; existing
callers keep their leases. The normal indexed path gains no work. This is an
error/fallback lifetime correction, not a predicted gameplay CPU improvement.
Replacing the unused resolved map with an empty map, instead of only clearing
its entries, also releases its bucket allocation at that transition. The size
depends on the number of earlier lookups and has not been measured.

Physics-material targeted CPU prediction: the shared path eliminates 687 of
749 observed source reads over the three-map route, while adding source-map
lookups and temporary string copies. CPU cycles inside the changed reader
should fall overall; its archive I/O wait and the separate declaration parser
are not whole-frame measurements. Measure the reader on both modes in the same
client executable and investigate a result more than 30% away from that model.


Archive / rig / read-history production result: the no-overlay route
skipped normalization for at least 68,608 archive acquisitions. Player rig
loads fell 15 -> 9, with counted skeleton and decoded declaration inputs
6,736,494 -> 3,984,234 bytes and matching unique rig fingerprints. At the
last pre-play checkpoint, read-history normalization operations fell
68,608 -> 282 and kind-key allocations 68,608 -> 138; the new run also
made 36 fewer total reads due to the rig handoff. The changed function's
instrumented thread cycles per read were 7,714 -> 5,541 in one run per
mode; cycles are not elapsed time. Progress snapshots and all recorded
resource fingerprints matched. Full values and limits are in the parity
ledger and local `artifacts/archive-overlay-comparison.json`.

Contact declaration text handoff prediction: all 11,165 installed resources
in the physics-material, sound-event and contact-FX declaration classes are
ASCII with no bytes requiring the 140135f70 signed-byte normalization. The
current reader borrows the decoded archive bytes, then allocates and copies a
String. Reusing the owned archive buffer for that fast case can avoid that
copy; non-ASCII/control input must use the existing normalization path.
Archive buffers reserve an extra probe byte, so shrink the retained text to
its previous capacity and measure the realloc/copy cost rather than claim all
allocations disappear. On the recorded first EotW load, contact acquisition
read 9,346 declarations / 1,472,416 decoded bytes; expect most payloads
to use the direct path. Compare exact
ordered declaration fingerprints, text capacities and affected-function CPU
with the former copy path in the same production executable. No gameplay-frame
or resident-memory saving is predicted. Installed-data inventory:
`artifacts/contact-text-inventory.json`.

Contact database reuse prediction: the installed common manifest lists one
ContactSystemDB and the installed catalog contains one such declaration,
`default_db.decl`, with 7,407 authored records and 433,879 decoded bytes.
`ContactSounds::Definitions::load` currently reads and parses it anew per map;
1400661e0 preloads common resources and 1400607f0 resolves their existing
identities. One immutable catalog-scoped Arc should reduce EotW / Dust / EotW
from three reads/parses to one (867,758 cumulative decoded bytes avoided),
while keeping per-map contact chains/effect state independent. Replacing the
catalog must release the prior cache lease; an editable database overlay keeps
the old per-acquisition behavior. Compare database fingerprints and actual
contact outputs, acquisition CPU and identity/lifetime over real transitions.
The parsed common database stays resident between maps, so this is a reuse
and startup-cost prediction, not a claim of lower between-map live bytes.

Contact declaration buffer result: four-map production diagnostics matched
contact text, physics, sound, material, animation, UI and probe signatures;
retained text capacities also matched. In the release EotW / Dust return /
EotW run, the allocator moved 9,826 of 9,827 supposedly reused buffers during
capacity trimming. Conversion CPU cycles were 15,582,221 -> 14,430,922, but
this still performs nearly all copies and the small single-run difference does
not justify the extra path. The change was reverted. Evidence: local
`artifacts/contact-copy-comparison.json` and `artifacts/contact-copy-perf-*.err`.

Contact lookup temporary allocation prediction: `ContactDatabase::effect`
constructs a material-pair path with `format!` and then allocates a second
String to lowercase it for each pair considered. Lowercasing the first String
in place preserves the exact ASCII case rule and should remove one temporary
allocation per examined pair. The original uses 140003cd0 for pair-name
construction. Its gameplay call frequency and affected CPU are unmeasured;
measure the changed lookup during moving gameplay before claiming a speedup.

Contact database reuse result: on EotW / Dust / Dust return / EotW, the
baseline read and parsed four times; the shared owner read and parsed once,
avoiding 1,301,637 cumulative decoded bytes. All four source fingerprints
were 3c118c31 and parsed 7,407-entry fingerprints were 9c8476f2; the shared
owner identity remained the same, and recorded physics, contact, sound,
material, probe, 800 animation and 430 UI bitmap fingerprints matched. The
308,145 bytes of retained value String capacities exclude hash buckets and
allocator overhead. A three-load same-binary release comparison measured
26,196,065 -> 9,042,530 acquisition thread cycles. This is loading-thread
work, not frame time; the database remains resident between maps. Mutable
loose database overlays retain separate reads; that branch was source-reviewed,
not exercised by these installed-data runs. Evidence: local
`artifacts/contact-db-comparison.json` and `artifacts/contact-db-perf-*.err`.

Contact lookup allocation result: the established moving-player route recorded
186 baseline and 179 candidate lookups, each examining one material pair; all
recorded input/effect fingerprints matched. The affected lookup averaged about
6,847 -> 6,592 thread cycles per call with per-call sampling overhead included.
The roughly 3.7% difference is too small to establish a useful gain in these
unequal runs, so the in-place lowercase candidate was discarded. No frame-time
claim is made. Evidence: local `artifacts/contact-walk-*.err`.

Initial probe-buffer staging prediction: `app::setup` creates a ShaderBuffer
from `records.clone()`, but `MaterialResolver::upload_probe_records` replaces
that data after all per-instance records are appended and before the setup
asset batch is published. No production code reads that initial buffer in
between. Bevy's `ShaderBuffer::from` serializes into a temporary buffer and
copies it into the asset; the EotW initial 3,312 records are 476,928 bytes.
Reserve the same handle with an empty descriptor and fill it once at the
existing final handoff. Predict removal of the initial record clone and two
serialized 476,928-byte buffers, while final buffer bytes, descriptor and GPU
upload stay unchanged. Validate both direct and worker setup publication,
final buffer fingerprints and counts, and affected setup CPU; this is a
transient allocation result, not the separate 14.9 MB live-buffer question.
The existing vertex-probe asset uses render-world ownership as a host mapping
of original probe GPU preparation (1402b15e0).

Probe-buffer residency investigation: EotW reports 103,489 per-instance SH
records; including the sentinel, its CPU ShaderBuffer contains 14,902,560
bytes. Dust's 151,633 records correspond to 21,835,296 bytes. The existing
`ShaderBufferPatches` needs those bytes to compare and apply 144-byte updates
for moving models and arms; simply marking this buffer render-only would make
those updates fail. The original `14035bca0` destroys both backing pointers of
its indirect-lighting structured buffer; the EotW INDIRECT_LIGHTING tag is
61,751,560 bytes for the wider subsystem, not a direct budget for this buffer.
A possible host representation would upload the full initial buffer once, then
retain exact previous values only for offsets that actually receive dynamic
updates. First use of an uncached offset may require one redundant GPU write;
capacity checks, writes before GPU preparation, overlapping updates, map teardown
and eventual GPU asset loss must remain correct. Measure actual moving offsets,
unchanged/changed writes and affected CPU/GPU work before deciding whether this
saves memory without a performance or fidelity regression. Do not discard the
full backing until those lifecycle paths are handled and measured.
The existing render-side pending-patch queue retains an entry while its GPU
asset is absent, with no outgoing-level cancellation. The existing render-world level-release acknowledgement runs after outgoing
producers stop, and can clear this level-owned queue there. The main-world
queue must also be cleared at teardown: its usual First-schedule reset is
gated during loading. Predict zero retained pending or extracted patches for
an abandoned old buffer and no change to current-level writes. Verify the
transition ordering and exercise the production route; do not rely on a
one-frame cancellation message while rendering is gated.

World matrix upload prediction: `WorldMatrices::get_or_upload` creates one
immutable 48-byte-per-instance GPU stream shared by world shadow and water
consumers; those consumers only retain its handle. The level's independently
owned source matrices remain available to CPU queries. Bevy currently retains
a second full serialized CPU ShaderBuffer after upload. Moving this one-shot
buffer to render-world ownership should release precisely 48 times the uploaded
matrix count in CPU buffer length after extraction, with the same uploaded bytes,
one GPU buffer and no gameplay-frame work. This is a host resource-lifetime
optimization, not a claim about the original's internal matrix layout.
Original metadata 14150e060 names a world-matrix buffer view, 14155b100
identifies arkMat3x4 as 48 bytes, and world teardown is 1400410f0; compare buffer identities and upload
fingerprints and measure actual retained capacities before keeping the change.

Initial probe-buffer staging result: on EotW / Dust / Dust return / EotW,
final probe buffer byte lengths and CRCs matched (14,902,560 / 089f05a5,
21,835,296 / d496779e, 7,066,368 / 62ff7f7f, 14,902,560 / 089f05a5);
upload counts for these byte lengths and the recorded resource fingerprints
matched. In a three-load release comparison, initialization of the discarded
staging buffer used 1,713,495 -> 4,935 loading-thread cycles. The ordinary
worker-based production setup was exercised; the direct setup handoff was
source-reviewed. These numbers describe staging work, not gameplay frame
time or process RSS. Local evidence: `artifacts/probe-staging-comparison.json`
and `artifacts/probe-staging-perf-*.err`.

Reflection buffer sweep: `app::environment_reflection` also creates
immutable plane, cube-index and water-probe-info ShaderBuffers. Production
consumers appear to retain GPU handles only; the probe set keeps independent
CPU query data. If confirmed through acquisition and transition, the same
render-world handoff can retire their serialized CPU payloads without changing
GPU bytes or frame work. From the existing EotW trace (104 reflection cubes and 3,312 primary probes),
the encoded plane, cube-index and water-probe-info buffers are expected to be
6,672, 416 and 26,496 bytes respectively if the water consumer is present.
Verify those counts and output fingerprints in the production acquisition
before keeping the change; these are much smaller than the world-matrix and
per-instance lighting buffers.

Physics-shape loading-history prediction: the three-map production trace
retains 685 physhape path identities (75,998 String-capacity bytes) before
the first transition and 1,152 (122,949 bytes) by the third. The temporary
HKX source owner, scene collision data, environment volumes, machinery and
physics world are all level-owned; decoded collision geometry can outlive its
source, so retire the path identities only after all outgoing level resources
and publications are released. Original resource class purge is 140060180.
The installed common list contains 116 physics-shape names; preserve that
scope while checking whether those shapes have a session owner. Prediction:
the first outgoing level releases its map-only shape names, returning to a
map no longer precredits those released names, and later acquisitions
re-register them. Common resources stay untouched. Compare count/capacity, acquisition progress,
shape/physics fingerprints and live owner scope across the four-map route.
This changes loading progress/history memory, not physics geometry or per-frame
CPU. Verify no session-scoped shape owner survives before keeping the change.

Loading-history path storage investigation: the four-level trace reaches
22,515 recorded paths with 1,889,380 bytes of String capacities, excluding
hash tables. The catalog already owns a normalized archive path table and
resolves an index during each successful read. A history representation keyed
by catalog identity and existing archive entry index may avoid retaining a
second String per indexed path; loose overlay-only entries still need stable
names. Predict no change to actual resource ownership or GPU work, and lower
history allocation only for paths proven present in that catalog. Before any
change, measure indexed versus overlay-only reads, preserve kind and catalog
isolation, and account for the index lookup cost in manifest progress and
owner-driven forget. Loading read-history CPU must be measured at the changed
functions; do not claim that all 1.89 MB can be removed.

The archive index contains about one million names in packed storage, so a
one-bit-per-entry residency map would have a roughly 125 KB bit payload at
that scale, versus the 1.89 MB path capacities observed in history alone.
This is only a design bound: counts by kind, coverage reports, the bootstrap
reads before level selection, catalog replacement and owner-driven single-path
and whole-kind retirement all need exact handling. `Catalog::read` currently
records overlay reads only when an indexed entry also exists, and
`read_prefix` follows a different reporting path; preserve or explicitly
resolve those semantics. No implementation or CPU saving is claimed yet.

Archive lookup normalization prediction: `Catalog::entry` currently calls
`replace` and `to_ascii_lowercase` for every lookup, even when the input
already contains no backslashes or ASCII uppercase. A borrowed fast path for
those canonical paths should remove both temporary String operations while
keeping the existing normalization for other inputs and the same binary
search and resource identity. Prior loading-history diagnostics counted
68,326 canonical path reads out of 68,608 in one three-level run, though
Catalog::entry has additional callers and its actual mix must be measured.
Measure only the affected lookup's thread cycles and canonical/noncanonical
counts with both paths in one production build, compare acquisition
fingerprints and overlay behavior, and check no gameplay-frame regression on
streaming call sites. This predicts transient allocation and lookup CPU
reduction, not a resident-memory or GPU saving.

Installed-manifest scope check: `common.mapResources` names 116 physhape
and 108 massprops records. EotW's and Dust's map-specific lists name 1,431
and 1,293 physhape records respectively; those lists share 384 names with
each other and none with the common list. The 622 unique paths observed in
the four-level area/physics/wind ShapeSources trace include no common-list
physhape. Other HKX consumers read through different code, so this does not
prove that common shapes are unused by those consumers or other maps. Do not
discard all shape history at a map transition; measure complete shape paths
and implement ownership according to scope.

World matrix staging prediction: `ShaderBuffer::from(matrices.to_vec())`
clones all matrix rows, encodes them into a temporary Vec, and copies that Vec
again into the asset. The dependency's `ShaderBuffer::set_data` can encode a
borrowed slice into the asset's final Vec directly. Predict removal of two
temporary full-buffer allocations and copies while preserving every encoded
byte, final GPU upload and source matrix ownership. Compare per-map byte
fingerprints, upload counts and affected loading-thread cycles. This is
transient memory/loading CPU, distinct from the retained CPU-copy reduction.

Reflection staging sweep: each of the three small immutable reflection
buffers also uses `ShaderBuffer::from`, which copies the encoded Vec once
before upload. The predicted EotW temporary copy is 33,584 bytes in total
when the water consumer is present. This is much smaller than the matrix
stream; keep the straightforward code until production byte counts and
affected loading cost establish whether an additional shared serializer
helper is worthwhile.

Original scope qualification: the conditional 36-type promotion table at
`142280ee0`, used by `1400661e0` for eligible map loads, includes
`massprops` but not `physhape`. Common/init loads take a different branch;
constructor `14005e740` also derives lifetime from the active allocation
scope. Therefore list membership alone does not establish a resource's
lifetime. Use the actual owner/scope evidence when implementing retirement,
and do not apply the same rule to shapes and mass properties.

`14006a910` confirms the distinction: it pushes heap 2 around
`1400661e0` for a named map, but does not push that heap for init or common.
A map-listed physhape is absent from the conditional promotion table; the
common/init entries inherit their caller's active scope. This supports
separating map and common shape identities, while leaving the inherited
common scope to be traced instead of assuming it.

All installed manifest scopes: 36 map lists contain 12,457 distinct
physhape paths (24,660 distinct per-map name occurrences; 4,316 paths
occur in at least two maps) and 6,377 distinct massprops paths (18,106
per-map name occurrences; 4,127 recur).
No map list repeats a common-list path of either kind; init names neither
kind. This is installed-list coverage, not evidence that every listed
resource is actually acquired or held simultaneously. Local inventory:
`artifacts/shape-manifest-scopes.json`.

Actual four-level ShapeSources requests were narrower than the manifests:
EotW / Dust / Dust return / EotW used 332 / 259 / 33 / 332 distinct paths.
Dust and Dust return each requested just one path seen in a previous map
(18,612 decoded source bytes); returning to EotW reread its 332 paths,
1,516,640 decoded bytes, after its previous map owner was released. Keeping
all former EotW parsed sources just for return would retain their source and
schema between maps; the prior EotW trace counted approximately 1.5 MB source
capacity and 5.6 MB schema capacity. This is a workload-specific tradeoff,
not evidence that the original holds these map-class shapes across teardown.

Particle-image name normalization sweep: both `ParticleImages::image` and
`volume` own the String returned by `image_load_resource`, then call
`replace` and `to_ascii_lowercase` before storing the shared key. In-place
ASCII lowercasing and conditional slash replacement could avoid temporary
Strings while preserving intrinsic image names and exact normalization.
The four-level client recorded only 108 / 148 / 67 / 108 image requests;
the likely impact is loading-only and small. Measure the affected path and
all resolved image identities before adding a separate normalization helper;
the higher-volume archive lookup is being addressed first.

Image resolver duplicate lookup: when `image_load_resource` is passed an
already indexed name, it calls `Catalog::contains(name)` and then checks the
same name again before returning it. On an immutable catalog, returning the
already confirmed name can remove the second lookup without changing the
fallback decision. Mutable overlays may change between checks and need their
existing behavior unless a coherent snapshot is established. Request frequency
and affected lookup CPU are unmeasured; compare resolved identities and
fallbacks on installed data before retaining any change.

Physics-shape cross-owner audit: `ShapeSources` shares immutable area,
trigger and wind HKX sources during level preparation, but static model
collision in `app::view_geometry::load_model_havok` separately reads and
parses its own paths, including aliases. Original trigger acquisition `140779530` and model-body acquisition
`140808ea0` both call `14008c840 -> 1400607f0` on the same physhape
registry at `142bf8670`. Compare
actual per-level model-source and machinery wind-source names, bytes and
fingerprints against the existing ShapeSources trace before considering a
common acquisition owner;
preserve alias transforms and the derived triangle lifetime. No overlap or
saving is assumed before that inventory.

Sparse probe-buffer result: the four-level development comparison produced
matching initial buffer CRCs and no missed changed records in the instrumented
control. At the EotW checkpoint the sparse pages plus directory used 141,180
counted bytes instead of the 14,902,560-byte full CPU data buffer; Dust used
199,332 instead of 21,835,296 bytes. These are allocation payload capacities,
not RSS. In the same-binary 75-second walking comparison, the backed control
recorded 341,342 updates and 279,582,567 targeted thread cycles (819 per call);
the sparse version recorded 345,565 updates and 346,604,744 cycles (1,003 per
call). This timer excluded part of the sparse wrapper and included sampling
overhead, so it does not establish the complete per-call cost. The two runs had 103 first-record writes and no observed
redundant first write; the control audit found no missed changes. The savings
do not meet the no-performance-regression requirement, so the sparse-buffer
change is discarded. Initial staging elimination and outgoing queue cleanup
are independent. Local evidence: `artifacts/probe-sparse-walk-*.err` and
`artifacts/probe-sparse-comparison.json`.

Machinery wind-shape reuse prediction: in the real Dust level the machinery
recipe loader reads ten wind-shape sources but only two distinct paths; all ten
have identical length and checksum for their respective paths. The same
per-body loop also reads mass properties using that same shape key, so those
ten requests necessarily include at least eight repeated mass-property reads.
The original `14008be50` checks for an existing property on a physics shape
and constructs `14008b830` only when absent. A level-preparation cache
keyed by the authored shape path should reduce those ten wind reads/parses
to two and avoid 17,056 cumulative decoded source bytes; cache the immutable
principal mass value before per-body overrides. Share the immutable aero-face
and hull arrays between recipes and runtime bodies, while keeping mass,
speed, motion, activation and trigger state per body. Do not cache mutable
overlay data. Predict no per-frame refcount operations and identical per-body
geometry, masses and wind outputs. Measure per-map requests/read counts,
affected acquisition CPU, retained capacities and output fingerprints in
paired production clients before keeping this change.

Archive lookup first release result: four-level clients made 336,410
lookups, 335,946 already canonical, in each mode. Of sampled canonical
lookups, the control used 11,164,472 cycles / 5,253 samples and the borrowed
path used 10,249,009 / 5,254 (about 8% lower per sample). The 464 sampled
noncanonical lookups used 1,380,153 -> 1,555,992 cycles, about 13% higher.
Those are affected-function thread cycles including instrumentation, not
frame time; this first candidate failed the no-regression requirement. The
fallback now replaces backslashes into one owned String and lowercases it
in place, rather than allocating a second String after the initial scan.
Predict identical normalized bytes and no fallback slowdown; repeat both
canonical and noncanonical measurements before keeping it. Local evidence:
`artifacts/immutable-perf-separate.err` and `artifacts/immutable-perf-shared.err`.

World-matrix production result: EotW / Dust / Dust return / EotW encoded
4,507,776 / 6,887,376 / 2,301,360 / 4,507,776 bytes, respectively. CRCs
matched across old and new encoders (02e24cfb / 7c1f69fd / 16df2b5d /
02e24cfb), and the matching buffer-size GPU upload counts were unchanged.
The retained CPU data payload is removed after extraction, while the
independent source matrices remain for queries. Four loading-thread
serialization samples totaled 34,816,810 -> 11,531,730 cycles, with two
full-size staging allocations/copies eliminated. This is not a gameplay
frame-time or process-RSS result. Reflection buffer CRCs and exact expected
sizes also matched; their combined EotW CPU data length was 33,584 bytes.
Production output signatures for physics, contact, material, animation,
UI bitmap and probes matched in the development comparison. Local evidence:
`artifacts/immutable-buffer-results.json` and `artifacts/immutable-perf-*.err`.

Image resolver inventory: on EotW / Dust / Dust return / EotW the real
client made 25,310 image-resolution requests, of which 216 (0.85%) were
already direct resource names. Both runs recorded the same counts. Removing
the second existence check would affect only those 216 calls on an immutable
catalog, so it is not being retained without evidence of a meaningful gain.
The fallback and mutable-overlay behavior remain unchanged. Evidence: local
`artifacts/immutable-buffers-*.err`.

Cross-owner shape inventory: the four-level production trace recorded
370 / 309 / 49 / 370 model-shape reads; none of their paths overlapped that
level's area/physics/wind ShapeSources requests. Dust additionally made ten
machinery wind-shape reads for two distinct paths, also with no overlap
against the area cache. One common-list coin shape appeared in the complete
history and was read by the model path three times across the sequence
(2,132 decoded bytes each). Do not add a broad cross-owner cache solely on
the area/model hypothesis; the repeated machinery inputs have their own
measured same-owner reuse, and common-shape retention needs its own CPU and
memory accounting. Evidence: local `artifacts/immutable-buffers-shared.err`.

Model shape alias prediction: production tracing found 17 repeated
static-model shape-source reads in Edge of the World (146,596 decoded bytes),
17 in Dust (85,188 bytes), and none in Dust return. Repeated path/byte CRCs
matched within each level. The per-level model cache stores root shapes but
the recursive alias loader bypasses it. `140808ea0 -> 14008c840 ->
1400607f0` requests shape identities from the shared resource registry.
Routing alias targets through one level-owned shape cache should eliminate
those repeated reads and parses, while retaining independent scaled
triangle results and the existing maximum alias depth. Mutable overlays
must preserve their current read behavior. Measure source identities,
transformed collision output fingerprints, peak cache capacities, and the
affected preparation CPU before retaining the change.

Model alias development comparison: EotW / Dust / Dust return / EotW
read 370 / 309 / 49 / 370 sources before sharing and 353 / 292 / 49 / 353
afterward, matching the predicted 17 / 17 / 0 / 17 reduction. Source identity
and CRC sets, transformed collision geometry CRCs and body/triangle counts
matched; the other recorded physics, material, animation, image and probe
fingerprints matched as well. Extra cached triangle capacity was 8,208 /
31,896 / 25,056 / 8,208 bytes respectively, plus keys and hash buckets,
and is temporary. Even a level with no avoided source reads can require
extra alias entries. An installed-index inventory identified 1,138 alias
headers, all one link to indexed targets with no observed cycles or missing
targets; this is not evidence about modded resources. Release measurements
of the affected loading path have since been taken. The measured Dust return
span rose from 6,367,863 to 8,216,457 thread cycles while it saved no reads;
the other three spans fell. These are single-run loading measurements and do
not establish a gameplay-frame change. The speculative alias-target cache
and its extra temporary triangle storage were removed; the existing root cache
and the central physics-shape ownership remain. No area/model source overlap
was observed, so that speculative sharing was also removed.
Local evidence: `artifacts/model-alias-*.err` and
`artifacts/model-alias-comparison.json`.

Archive lookup follow-up: with every affected lookup sampled during the same
75-second player walk, 111 canonical calls used 959,525 -> 782,565 thread
cycles. No noncanonical calls occurred during the walk. A separate loading
comparison of 61 noncanonical calls fluctuated between a small gain and a
small loss across runs, so it does not establish a fallback speedup. This is
the changed lookup's thread time with diagnostics, not whole-frame CPU.
Local evidence: `artifacts/archive-entry-walk-*.err`.

Machinery cache development result: EotW / Dust / Dust return / EotW
requested 87 / 93 / 20 / 87 mass-property resources. The control performed
287 reads (163,016 decoded bytes); the shared preparation owner performed 53
(30,104 bytes), avoiding 234 reads and 132,912 cumulative decoded bytes.
This is much more reuse than the initial lower bound of eight: the trace
shows that many additional bodies share the same mass-property paths, not
just the ten wind bodies. Dust's wind shape requests fell from ten reads
(21,320 bytes) to two (4,264 bytes), as predicted. Per-body mass, position,
orientation, wind-face/hull and speed fingerprints matched in each level:
c90d7b68 / e3773255 / 198e2cb7 / c90d7b68. Recorded physics, contact,
material, animation, bitmap and probe signatures also matched. These are
loading input bytes, not resident-memory or gameplay-frame savings; the
temporary cache and affected loading CPU are being measured in release.
Local evidence: `artifacts/machinery-cache-*.err`.

Release measurements of the same affected preparation spans totaled
14,579,244 -> 3,367,609 thread cycles for mass acquisition over four loads;
the Dust wind acquisition span was 853,020 -> 236,983 cycles. The Dust
temporary caches had 18 mass entries and two wind entries; key capacities
were 3,852 and 430 bytes, plus 1,008 bytes of wind-vector payload. These
exclude hash-table and allocator overhead. Neither result measures gameplay
frame time or process RSS. Local evidence: `artifacts/machinery-perf-*.err`.

Machinery resource ownership prediction: moving the existing preparation-only
mass cache to the physics mass owner and acquiring wind HKX through the shared
shape owner should preserve the measured 53 mass reads and two Dust wind reads
on the four-map route. A wind shape already held by an area owner can avoid one
additional read; no such overlap was observed on the sampled route. Cached mass
values remain copied before body-specific overrides, and all preparation caches
retire after their consumers. This changes no per-frame code, draw or GPU work.
Compare body fingerprints and the affected loading spans; do not infer a frame
time improvement or a physical-memory saving from avoided decoded bytes.

Physics-system acquisition investigation: the MD6 parser in the executable
(`1401c9630`) requests its ragdoll system via the `physSystem` registry and
`14076abc0` builds independent runtime bodies from it. Machinery currently
reads and parses one system for each eligible placement, then consumes those
recipes in preparation. Before adding a cache, count distinct paths and
matching source fingerprints in production levels. If requests are all
unique there is no demonstrated duplicate acquisition to remove; a cache
would add retained preparation memory. This is loading-only, not an assumed
per-frame improvement.
The saved original EotW allocation snapshot reports HAVOK 103,479,168 bytes
and PHYSICS 38,820,534 bytes; these tags include many physics structures and
do not isolate these systems or justify attributing their totals to a cache.
Moving the existing system and ragdoll reads plus parsing into their physics
resource owner is expected to keep the same read count, error behavior and
decoded data. It changes preparation only and should have no gameplay-frame
cost. The caller will still construct independent bodies; any actual sharing
must be justified by the per-level duplicate-source inventory first.
The production inventory has now found 4 / 3 / 1 / 4 system requests over
EotW / Dust / Dust return / EotW, but only 1 / 2 / 1 / 1 distinct paths per
level; ragdoll maps show the same counts. Repeated inputs match by size and
CRC. Prediction: a preparation-scoped owner sharing immutable decoded system
and ragdoll definitions reduces both classes from 12 to 5 reads, avoiding
147,840 and 4,256 cumulative decoded bytes respectively. Independent body,
constraint and animation state must remain per instance. The ragdoll mapping
can remain shared and immutable in runtime skinning; only setup clones its Arc,
and iteration must not acquire locks or refcounts per frame. Compare source,
body/constraint/map fingerprints, retained capacities and affected loading
CPU, including maps with no repeated inputs. Mutable overlays stay uncached.

Sound identity audit to perform: prepared media caches use `(sound ID, source
length)` across banks. The original sound registry owns a source by sound
identity, but the key alone does not prove that same-ID, same-length sources
from different installed banks have identical bytes. Inventory actual reused
keys and their encoded fingerprints before changing the key or its lifetime.
Prediction: if the installed bank registry guarantees one payload per sound
identity, there is no affected-content change to make; if it does not, a
collision needs an owner/source identity rather than a speculative cache flush.
Four-map acquisition tracing recorded 100,343 resident requests across 9,281
keys without differing same-size payload CRCs. Streamed requests used 2,798
keys; 401 keys pointed into more than one installed package location. Comparing
the complete contents at those locations read 197,348,728 bytes and found no
different payloads. This covers requested resources on the sampled route, not
every installed sound or mod. No cache-key change is justified by this result.
Local evidence: `artifacts/audio-package-identity-comparison.json`.

Image read-history investigation: before the fourth load on the sampled
route, the progress registry retained 6,185 image names with 567,748 bytes
of String capacity. This is bookkeeping, not image payload or RSS. Scene
images live in `SceneRenderQueue`; common images can move into `SharedImages`,
and named UI bindings can retain `ResidentImages` weak leases across a purge.
Do not clear the entire image kind or treat a path merely present in the common
manifest as a live image. Predict that retiring only identities whose last
reusable image owner has released them will remove stale precredits at the
next map, with no per-frame work. Measure removed/retained names and compare
actual scene/loaded UI identities and acquisition on repeated map transitions;
loading-only pruning work and temporary path storage must also be counted.


The four-map development machinery-owner comparison matched all 292 body
records and their mass/pose/wind fingerprints, plus the other recorded resource
signatures. Its Dust wind acquisition span is not a valid timing comparison:
the new owner logged and checksummed each source while the control did not.
Disable that source tracing in the release comparison before deciding its cost.

Shape read-history prediction: the rewrite retains no session physhape source
registry; its temporary preparation owner and the published world are the
current scopes, while scene geometry and mutable trigger sources are level
owned. Give preparation and its published level one shared scope lease and
forget physhape read identities only after the last such scope is gone. This
is a host bookkeeping correction; original 140060180 purges resource classes
according to scope and the original may retain common identities that this
rewrite does not currently cache. On the measured route, 685 shape names were
present before the second map and 1,152 before the fourth; predict those stale
names are removed at scope release, not an RSS or GPU-memory reduction. Measure
actual name/string/table counts, cleanup cycles, loading precredits and physics
geometry signatures across map transitions. The guard changes no gameplay
frame work. Massprops is not included in this change: its original conditional
promotion and owner lifetime must be handled separately.

Ragdoll mapping representation follow-up: the first sharing candidate uses
`Arc<Vec<RagdollEntry>>`, adding an extra pointer dereference in skinning. Use
`Arc<[RagdollEntry]>` instead so the per-instance view carries its data pointer
and length directly; this also avoids a separate Vec allocation per definition.
Constructing the shared slice copies once per distinct map during preparation.
Predict identical mapping entries and no additional per-frame reference-count
operations; compare the affected skinning function during a moving-player run
before claiming that gameplay CPU is unchanged.

Contact declaration history prediction: the session `COMMON_TEXTS` retains
common contact FX, physics-material and sound-event texts; `DeclarationTexts`
contains a separate level map (382 / 389 / 99 entries in the sampled levels).
When `audio::begin_level` resets ContactSounds after world FX publications are
removed, forget only the level map's indexed identities, leaving all common
entries and unrelated FX owners alone. Predict at most one removed history
name per released level entry, unchanged declaration contents and future
acquisition, no gameplay-frame work, and one short batch of indexed lookups
at transition. Count removals, String/table capacity and affected transition
cycles; do not infer that the entries are all distinct sound events or that
this measures payload RSS.

Image-history development comparison: the three transitions removed 4,603 /
4,157 / 2,324 stale image names and 424,658 / 380,021 / 213,370 bytes of
String capacity. The hash-set capacity changed 7,168 -> 448, 7,168 -> 448,
and 3,584 -> 448 slots. These are bookkeeping capacities, not image payload,
physical memory or GPU savings. Named resident-image load records and scene
registered-view reuse matched; all recorded physics, contact, material,
animation, UI bitmap and probe signatures matched. Precredits decreased as
expected. Transition CPU still needs release-profile measurement; the existing
UI and shared image leases remained in their owners. Local evidence:
`artifacts/image-history-*.err` and `artifacts/image-history-comparison.json`.

Machinery definition development comparison: the system and ragdoll source
reads both fell 12 -> 5 over four loads, with all twelve per-instance definition
fingerprints matching and independent runtime body creation unchanged. The
first version used Arc<Vec>; the follow-up uses Arc slices and its moving-player
skinning timing must be measured separately. Local evidence:
`artifacts/image-history-*.err`.

Mass-property history prediction: no rewrite session owner retains massprops
resources after machinery setup; body instances hold copied mass values. Keep a
separate mass-history lease in the mass source and published machinery owner,
then retire read identities after the last scope closes. The original can
conditionally promote massprops, so this is explicitly the host's current
ownership and does not infer that its native scope equals physhape. The route
has 13 / 18 / 9 / 13 unique machinery mass paths; predict those names can be
released after the corresponding map without changing body values or adding
per-frame work. Measure actual history removals, same-view output fingerprints
and transition-only cost; do not present discarded path strings as a reduction
of the native PHYSICS tag.

Installed common manifests list seven physSystem and twelve ragdoll names.
They cover characters, animals and the music box; the speaker cable sources
actually requested on the four-map route are not in those lists. The current
preparation-scoped sharing therefore does not demonstrate a missed reusable
common cable identity. A future session cache for those nineteen names should
be admitted lazily only after an active consumer and measured across maps;
preloading them or claiming a cross-map saving from this route would be
unsupported. Original per-resource registry behavior is still the baseline.

FX acquisition inventory prediction: contact declarations have a shared
common text table, while world and screen FX still resolve declarations through
`Catalog::read`. The original resource registry can return the same FX identity
for repeated requests. Count path, length and source CRC in the real four-map
client, grouped by load, before introducing another shared cache. Duplicate
input reads alone predict acquisition work; they do not prove equal parsed
semantics, current residency savings or a gameplay-frame CPU gain. Mutable
overlays must preserve their existing live read behavior.

Image history table-capacity correction: the measured candidate shrank the
hash table at every map change, but the next map immediately adds thousands of
image identities again. Retain the table's bounded peak capacity for reuse and
still free removed path strings. This deliberately forgoes the measured slot
reduction to avoid repeated table growth and rehashing; do not report those
slots as freed in the final implementation. The history now represents live
identities, and no per-frame work is added.
The same capacity-reuse rule applies to shape and mass-property history:
clear stale names under their own last-owner scopes but keep the hash-table
allocation for the next level. This retains bounded bookkeeping space rather
than forcing a fresh table allocation on every transition; scope cleanup is
still separate for the two original resource classes.
At normal transition `play_started` has already released the loading request
index. Skip recomputing request hashes while pruning when that index is empty;
this avoids one pointless hash per retired name. The fallback still updates
credits if cleanup occurs while an acquisition index exists. Predict fewer
transition-thread cycles, identical removed identities and no frame-path work.

Physics-system skinning scratch sweep: `SystemSkin::current` allocates a
joint-option vector, a copy of the rest-pose vector and a completion bitmap
on each invocation before it can decide that a pose is unchanged. At most
three vector allocations per active skin call are candidates for reuse; the
actual frame-time and allocation-size impact has not been measured. Preserve
joint order and full pose precision. This is separate from shared ragdoll
ownership, whose moving-player measurement is currently running; changing the
scratch in the same comparison would conceal its effect. Measure and address
it after the mapping comparison rather than claiming an FPS gain now.

Image-history normalization correction: `Catalog::read` records lowercase,
forward-slash identities, but a successful direct `image_load_resource`
request may retain the caller's case and slashes in a live image-owner key.
An exact-key-only pruning predicate could therefore discard a live image's
credit on another map or with an overlay. At level teardown, gather normalized
aliases only for noncanonical live owner keys; preserve the allocation-free
fast path when all keys are canonical. Predict identical behavior for the
sampled canonical route and correct retention for noncanonical aliases. Count
noncanonical owners and transition-only cost; this adds no per-frame work.
Direct indexed image names can also enter `ResidentImages` or scene slots in
noncanonical form, so equivalent spellings might miss shared-owner lookups.
Inventory such resolved names on the four-map route before changing acquisition.
If they occur, canonicalize at the common image resolver without introducing a
new per-frame operation; verify descriptors, GPU identities, overlays and the
affected loading cost. An alias used only by an untested overlay remains a
possible correctness case even when this installed-data sample contains none.

Release-profile results before the capacity-reuse follow-up: the scoped shape
owner released 685 / 553 / 82 names at the first three transitions, with
75,998 / 56,119 / 8,466 bytes of String capacity, while the matching collision
geometry signatures remained unchanged. The scoped system owner again reduced
both system and ragdoll reads 12 -> 5 with all twelve definition signatures
matching. In the 75-second moving-player comparison, the affected ragdoll
mapping loop recorded 40,010,561 cycles / 13,832 calls for the independent
vector and 37,908,848 / 13,796 for the shared slice. These are diagnostic
thread cycles for that loop, not total frame time; the sample found no CPU
regression there. Local evidence: `artifacts/image-history-perf-*.err` and
`artifacts/ragdoll-walk-*.err`.
The earlier release-profile image-history candidate used 4,469,850 /
3,988,075 / 2,492,350 thread cycles at the three transitions and removed
4,520 / 4,140 / 2,346 names. That candidate still shrank its table and hashed
every removed name against an already-empty request index. Those costs are not
claimed for the revised capacity-reusing implementation; measure it directly.

Machinery wind-source cost investigation: unlike the prior direct reader,
`ShapeSources::acquire` wraps every uncached HKX in an Arc even though the
machinery caller immediately derives faces/hulls and releases that source.
If the repeated release measurement confirms a regression, keep the single
physics-shape owner and its cached-hit behavior, but offer a scoped borrowed
consumer on cache misses so the temporary source needs no Arc allocation.
Predict identical source bytes and per-body wind geometry, lower affected
loading CPU, and no additional frame-time work. Compare the same-binary Dust
sequence before retaining the change; the original game shares shape resources
via 14008c840/1400607f0.

The repeated Dust comparison (four loads per mode, same release binary)
measured mass acquisition spans of 4,923,790 -> 5,385,335 thread cycles and
wind source/geometry spans of 872,375 -> 1,051,820 cycles; all body signatures
matched. The proposed owner thus added about 9% and 21% respectively on these
short loading spans, despite the earlier overall cache still avoiding repeated
reads. Keep the centralized owner, remove temporary Arc construction from
one-shot wind geometry, and remeasure the exact spans. Per-frame CPU is not
involved. Local evidence: `artifacts/machinery-owner-repeat-*.err`.
The mass owner call has also been marked for inlining because the earlier
caller performed the same lookup directly in its body-construction loop.
The hypothesis is that avoiding a call boundary recovers the small observed
loading overhead; the compiler may already inline it, so no gain is assumed.
Recompare the same affected Dust spans and remove the hint if it does not help.

Mass cache ownership correction to investigate next: the original direct
recipe cache moved its newly formatted path into the cache, whereas the
centralized owner accepts `&str` and allocates a second path on every miss.
The first diagnostic control also cloned the key, so it did not measure this
extra allocation against the true old implementation. Transfer the owned path
to the owner on a successful miss, preserving the complete path for missing
resource errors, and remeasure the exact loading span against a control that
also moves its key. Expected change: one fewer path allocation per unique mass
resource, with unchanged body data and no gameplay-frame work.
Because the inlining hint was not isolated from the key-allocation difference,
its effect is unknown; the final key-transfer candidate removes that hint and
compares the actual old and new ownership paths directly.

The one-shot wind change factors the common HKX read/parse into `read_source`,
which also affects area and physics preparation. Predict identical inputs and
outputs, no gameplay-frame work and no meaningful change to those existing
acquisition spans. The final same-binary Dust comparison will time those
specific source-owner calls as well as the mass and wind spans; it must use the
true old key-moving control, not the earlier cloning control.

FX acquisition inventory result: the four-map production route read
7,509 / 120 / 45 / 102 distinct FX source records, with zero repeated
path/length/CRC records within a map. The large first-map count is common
contact data; the later maps reuse it. No additional FX source cache is
justified by this route. The image resolver reported seven noncanonical names,
all the intrinsic `_defaultCube`; no noncanonical indexed image name was
observed, so the acquisition path remains unchanged. The owner-alias cleanup
still handles indexed names supplied with different case/slashes. Evidence:
`artifacts/remaining-history-shared.err`.

Declaration-history scope correction: the owner audit found, before the first
transition, 7,407 FX names and 1,296 sound-event names in the common cache,
382 map-listed sound events, and 102 FX plus 33 sound-event names outside
those tables; six physics-material names were likewise outside the common
cache. World FX, screen/pause FX, map physics and contact owners have stopped
before audio teardown, while COMMON_TEXTS is the reusable session source.
Therefore retain only actual common-cache names in these three classes at that
boundary, including unlisted map declarations, rather than clearing just the
listed contact table. Predict all common identities survive, map-only history
is retired, actual source/scene outputs are unchanged, and the cost is confined
to three bounded transition scans. Measure removals and transition cycles; do
not treat path-string capacity as native allocation or RSS.

The revised capacity-reusing release comparison removed 4,520 / 4,140 /
2,346 stale image names (416,800 / 378,152 / 215,524 String-capacity bytes)
at transitions; no live owner had a noncanonical key in that route. Cleanup
used 3,670,940 / 3,216,570 / 1,981,315 thread cycles, compared with the
previous shrinking candidate's 4,469,850 / 3,988,075 / 2,492,350 in separate
runs. These are indicative transition-only spans, not a controlled claim about
frame time or an exact allocator saving. Hash-table allocations now stay
available for later maps. The scope also preserved matching image loads and
shared-view records. Independent mass scopes retired 13 / 18 / 9 names and
the selective contact owner retired 382 / 389 / 99 names. The latter cleanup
is being extended to all three declaration classes after the audit found map
FX and other sound/material names outside the listed contact table. Evidence:
`artifacts/remaining-history-*.err`.

Read-history reinsertion prediction: after a map-owned identity is retired, a
later actual read inserts its name again instead of finding the old entry.
This is necessary for accurate progress but adds loading-only bookkeeping;
keep hash-table capacity to avoid repeated growth. Profile `loading::read`
separately by affected resource class in the paired real-level sequence,
including calls, new insertions and thread cycles. Do not use total CPU or a
stationary-frame benchmark to infer the cost, and do not claim the extra work
is free if the measurement detects it.

Image identity acquisition correction: `Catalog::contains` resolves case and
slash variants to the same normalized archive/overlay entry, while direct
`image_load_resource` returns the caller spelling. Two equivalent direct names
can therefore create two owner keys and duplicate image resources. Return the
catalog's canonical indexed/overlay key from the same lookup, preserving the
actual overlay file selection and intrinsic names. The sampled four-map route
had no noncanonical indexed image requests, so predict unchanged game-data
image identities and uploads there; equivalent case/slash aliases should now
share one identity. Reuse the existing lookup rather than adding another index
search, measure the affected resolver cost, and keep this as a resource identity
fix rather than claiming a sampled VRAM reduction.

### Particle declaration read-history scope: prediction before implementation

The installed resource manager's lookup/purge boundary is 1400607f0 /
140060180. The host already keeps decoded particledt declarations in Arc
objects shared by screen/world effects; CameraGpu particle simulations can hold
those declarations after the main-world scene begins teardown. The temporary
ParticleResources acquisition cache alone is therefore not the last owner.

Attach one shared host history lease to each successfully acquired declaration,
with the acquisition owner holding it while it works. Clear stale particledt
read names when the last such scope is dropped, including render-world users;
concurrent acquisitions keep independent scopes and cannot clear each other.
No common particle declaration is currently held by a session owner in the
rewrite, so this retires bookkeeping without introducing a resource reread.
The sampled map sequence left 89, then 166, then 169 names in history; the
prediction is that map-owned names cease accumulating after the last owner
releases. One Arc reference per acquired declaration adds setup/teardown work,
with no new per-particle or per-frame operations. Measure the affected loading
read/teardown spans and compare particle identity/output signatures; include the
extra small lease references when describing memory and do not claim RSS gains.

### Particle model read-history scope: prediction before implementation

The original's resource manager lookup/purge boundary is 1400607f0 /
140060180, and 232220 supplies PMODEL geometry. ParticleResources acquires
PMODEL sources only during level preparation, but declarations and queued
particle draws retain independent Arc<ParticleModel> references. Track the
host read-history scope through those model objects, not just their acquisition
cache or their parent particle declarations. As with declaration history,
overlapping scopes must keep the shared read identities until the last owner
releases. There is no reusable session PMODEL owner in the current rewrite.

Expected effect: transition-retired map names stop accumulating; sampled
production coverage lists 14, then 9, then 5 listed identities and additional
unlisted identities. One Arc reference per acquired model adds setup/teardown
work and a small resident pointer, with no per-frame operation. Measure the
model-class history release and affected loading::read work, and compare
particle fingerprints. Original bootstrap/EotW snapshots count 150/327
staticParticleModel identities, without naming scopes or measuring bytes; they
are not evidence that the original discards all of those models at transition.

### Static model read-history scope: prediction before implementation

Original model acquisition and purge use 14025aa00 / 140259960 and
1400607f0 / 140060180. In the rewrite, placed models and area-fog models are
acquired for a level; their CPU source caches end after preparation, while scene
meshes and fog geometry live until renderer teardown and main-world release.
There is no session owner from which the next level can reacquire those prepared
model meshes. A host level scope beginning before preparation and ending after
the render-world release acknowledgement should retire stale model read
identities without adding reads, per-frame work, or suppressing live objects.
Concurrent/prepared scopes must protect each other, including cancellation.

The sampled history grew from 417 to 535 to 539 model names during transitions,
with 37,586 to 48,198 to 48,532 bytes of String capacity. These totals include
active names and are not a prediction of exactly how many entries will drop.
Measure per-transition release and later model read insertion cost, comparing
model geometry/material/visibility fingerprints; do not claim process-RSS
savings. Original bootstrap/EotW registry counts 163/965 do not identify their
lifetimes or allocation bytes.

### Camera blur metadata reuse: prediction before implementation

The original resource lookup 1400607f0 returns an already acquired declaration
identity. CameraScene currently rebuilds BlurResources on every level even
though its six blur kernels and the 63 material variants depend only on the
installed catalog, not the map. Their runtime consumer already receives an
immutable Arc. Share one catalog-scoped Arc for the session; a different
catalog or any editable overlay takes a fresh acquisition. Per-view parameters
and GPU passes stay level-owned. This is host reuse, not a claim about the
original's exact parsed-object layout.

Prediction for four level loads: 4 -> 1 BlurResources constructions and
260 -> 65 catalog reads (63 materials and two render-program declarations),
with matching kernel/variant fingerprints. The retained metadata adds one small
session allocation between levels; measure its owned capacities and the changed
acquisition function in a same-executable comparison. No frame-time or RSS
saving is predicted, and no tests or visual inspection are needed.

Camera material history still rebuilds a temporary name set at level retirement. The 63 prepared variants each generate a path string even though the session table is immutable. Reuse exact packed Catalog path identities or another borrowed representation if it removes these allocations without a larger resident cache or extra lookups for every material. This affects only the retire span, with no frame-time prediction. Keep the existing path set until a measured replacement preserves all 63 credits.

### Declaration-history membership lookup: prediction before implementation

The first complete scope scan retired 536 map names / 55,498 String-capacity
bytes per Dust transition while preserving the common 9,009-text owner. Its
scan used 3,232,355 to 4,489,520 thread cycles; the older contact-only scan
was faster but left real FX and sound names stale. Most complete-scan lookups
probe the same common text map. The project already uses hashbrown's foldhash
for other immutable name maps. Using it for DeclarationTexts should reduce the
membership cost without an additional index or duplicated strings; map values,
common/level scope and paths stay unchanged.

Prediction: fewer CPU cycles in the three declaration release scans and no
regression in PhysicsSeed source lookup/acquisition; no per-frame work or
change in retained text bytes. Compare a standard-hasher control and foldhash
in the same executable, including the affected physics source lookups, and
compare contact, sound, FX and scene fingerprints. If the result does not
justify the change, retain the previous implementation and report its measured
transition cost rather than claiming a speedup.

Six-load declaration and machinery comparison: both clients completed, and
all six machinery-body, model-collision, probe, contact and material signatures
matched. The four Dust loads gave machinery mass medians 1,188,562 ->
1,337,522 cycles and wind medians 227,710 -> 217,490; one shared run rose to
2,352,385 mass and 515,865 wind cycles. The paired spike affects both measured
spans, so the source of that outlier is not established by these measurements;
a further same-binary repeat is in progress before accepting a performance
claim. Full declaration cleanup removed 536 names / 55,498 String-capacity
bytes at each repeated Dust transition, and the full scan took 3,232,355 to
4,489,520 cycles. The added reinsertions consumed cycles on the following load;
these are changed loading/bookkeeping spans, not gameplay frame timings or RSS.
Evidence: artifacts/final-mass-cost-{separate,shared}.err.

### Material read-history scope: prediction before implementation

Original material lookup/purge is 1400607f0 / 140060180. The host's scene,
world and particle material data are retired with the level after render-world
release. The prepared camera-blur metadata cache is a session owner of its
63 concrete material variants; compiled reusable pipelines alone do not
retain a material declaration identity. At the last level material scope,
retain names represented by the actual camera-blur session cache and retire
other material read identities. Editable-overlay mode has no blur session cache.
The retained names must be generated from the stored variants, not from common
manifest membership. Concurrent preparations keep independent scopes.

Prediction: the 1,507 -> 1,960 -> 1,964 accumulating names in the sampled
sequence stop accumulating, while the 63 cached camera names remain credited
if that cache is active. This is progress-history bookkeeping; it does not
change material loads, GPU resources or any frame work. The temporary name set
adds 63 short-lived paths at teardown. Measure the release and following-load
read cost and compare material-source and scene signatures. Original registry
counts 1,174 at bootstrap and 2,993 in EotW do not identify lifetimes or bytes.

### Common declaration history sharing: prediction before implementation

Original 1400607f0 precredits an acquired identity and 140060180 releases its
scope. The host already retains one common DeclarationTexts map containing
7,407 FX, 1,296 sound-event and 306 physics-material source texts, but loading
history separately owns the same 9,009 path strings. Every transition then
scans those names and hashes them back into the common table to find a few
hundred map-only entries. This duplicates live keys and caused the measured
3.23-4.49 million-cycle Dust transition scans above.

Expose the already-owned immutable common map to loading history by Arc; after
it is published, remove its duplicate history keys once. Check that shared map
when a resource is precredited, read or reported, while keeping map-only names
in the existing history sets. Dropping a level can then retire just those map
sets, and the common map remains owned for precisely the cache lifetime.
Handle the no-common/overlay path and catalog changes without keeping stale
credits; preserve required counts, late-read detection and coverage reports.

Prediction: the duplicate 9,009 common path strings and their excess history
hash-table capacity retire once per session; transition scans process only
map-owned entries rather than all common entries. Actual String capacity,
index capacity, scoped teardown cycles, per-kind read and manifest precredit
costs must be measured. Ordered progress/coverage and source/scene signatures
must match a same-executable control. A walking trace must check any affected
late-read path if it is exercised. No GPU work or player-visible difference is
predicted. If accounting or acquisition cost regresses, find and correct the
cause before retaining the change.

### Machinery mass cache miss: prediction before implementation

The centralized MassSources owner currently looks up a path and then hashes it
again when inserting a newly parsed value. The former local cache did the same,
but moving ownership measured a 12.5% higher median in the affected short Dust
loading span, with one much larger outlier; the repeat is still pending. Use a
single occupied/vacant entry lookup for the shared cache, moving the same owned
path into a miss and preserving missing/read/parse errors and the overlay path.

Prediction: each successful cache miss hashes its path once rather than twice;
hits, overlay reads, outputs, scope and gameplay updates stay unchanged. The
sampled four-map route had 53 reads and 234 repeated requests. Measure the mass
acquisition span against the real former key-moving control and compare body
fingerprints; reject or investigate if it does not improve the targeted span.

Six-load follow-up: the original key-moving machinery control and shared owner
matched all six body fingerprints. Dust medians in this run were 1,751,504 ->
1,061,929 mass cycles and 282,713 -> 207,007 wind cycles; pooled with the prior
four-load repeat, medians were 1,273,208 -> 1,087,973 and 255,378 -> 209,405.
The separate client was also slower on unrelated image and shape acquisition
spans in the follow-up, so these changes are not evidence of an equivalent
steady-state speedup. The earlier isolated shared-run spike likewise cannot be
attributed to a specific code path from these totals. No frame-time claim is
made; the repeated sources and body output remain identical.

Each repeated Dust transition retired 429 model names / 38,362 String-capacity
bytes, 103 particle names / 10,586 bytes, and 12 PMODEL names / 999 bytes. The
next Dust load then reinserted those names. For the second Dust load, the model
read-history span was 1,213,170 -> 2,180,814 cycles, including this expected
bookkeeping cost; scope releases cost 143,325 / 39,235 / 6,615 cycles in the
first transition. These are loading spans, not per-frame work. The following
common-history comparison isolates whether eliminating duplicate common names
and scans offsets that work, and includes the moving-player read path.

The session camera-blur owner constructed six -> one immutable metadata sets;
the six inputs had matching `f2bb4981` fingerprints. Its acquisition spans
totaled 21,300,056 -> 4,434,045 cycles; the retained counted lower bound was
6,536 bytes plus Arc/allocator overhead. Both modes rendered from the same
variant data; no visual inspection or test was performed. Source-path aliasing
was not observed in those six maps, so no saved texture allocations are claimed.

The later repeat did not establish a stable regression in the existing mass
owner: pooled medians were lower for the shared mode and several unrelated
acquisition spans moved in the same direction as the outlying run. The
single-entry cache proposal therefore remains unapplied; it is not claimed as
an improvement. The current owner keeps its already verified error behavior.

### Player declaration preparation: prediction before implementation

Original declaration identity lookup uses 1400607f0. During a normal rewrite
level setup, first-person arms, the player, and underwater screen effects each
call player_declarations for the same character and catalog. Each call rereads
and reparses the full inherited entity/component/mode/state tree even though
each consumer only borrows it. Reuse a single successful immutable preparation
within that setup, keyed by catalog and character; active overlays and failed
reads retain their current fresh-acquisition behavior. Once the player and arms
are prepared, keep only the FX and controller fields needed by the later screen-effect setup,
then drop that temporary data before gameplay. Other player runtime state stays
independent; no session-wide generic tree is retained.

Prediction for a normal successful setup: three full player declaration
resolutions -> one (two -> one when replay mode omits player setup), with the
same consumer values and no per-frame work. The shared tree lives longer than
one individual resolution but is compacted to those screen-effect inputs before later rendering
preparation; measure its temporary owned capacities and affected acquisition
cycles as well as actual archive reads. Compare all player/arm/screen-effect
input fingerprints in a same-executable production run. Character changes,
overlays, missing components and failed reads must keep their existing behavior;
no unsourced memory or frame-time saving is assumed.

Production comparison: for each of Corvo and Emily in Edge of the World and
Dust District, the three consumers' recorded inputs matched. Resolutions fell
from three to one per level, and reads from 357 to 119 for Corvo and 354 to 118
for Emily. The shared tree's counted capacity was 673,502 / 672,874 bytes and
fell to 42,947 / 42,491 after compaction; these are capacity counts, not process
RSS or a peak-memory comparison. Measured acquisition spans for the player and
screen consumers fell from roughly 18–22 million cycles each to 17–23 thousand
cycles each; compaction cost 1.26–1.49 million cycles. The first consumer still
performs the full acquisition. These are instrumented setup spans, not frame
timings. Editable overlays and failed acquisitions retain fresh reads.

The reordered common-history comparison recorded nine image reads during one
moving-camera interval and five in the other, so the intervals do not establish
a comparable per-read gameplay cost. The earlier moving-player interval had no
calls to that read path. The two modes recorded the same 3,717 image reads
before play in the Institute run, with 21.43 million versus 17.15 million
instrumented cycles; this single startup comparison does not establish a
steady-state speedup or regression.

### Editable render-parameter declarations: prediction before correction

The session shader metadata currently keys its shared declaration snapshot by
catalog identity. A loose render-parameter declaration can change while that
catalog remains open, so a later program library can receive stale parameter
types or option defaults. Limit reuse when an active overlay contains a
`generated/decls/renderparm/` declaration; unrelated overlays must retain the
existing shared path. Expect the normal no-overlay acquisition and gameplay
paths to be unchanged. A relevant overlay intentionally repeats declaration
acquisition when a program library opens; the cost is confined to that setup,
and errors must remain visible instead of returning a previous snapshot.

### Editable animation clips: prediction before correction

The animation registry currently also reuses a clip when its own loose overlay
can change during the catalog's lifetime. Bypass identity reuse for that exact
overlaid path, while retaining the existing shared registry for all other clips.
Expect an inexpensive empty-overlay check on clip acquisition, no per-frame
work, and a fresh read/decode only for the editable clip. Existing actors keep
their acquired data until released; a subsequent acquisition should see the
updated bytes or its read/decode error. Do not invalidate unrelated clips.
If either editable bootstrap manifest changes, the set of clips eligible for
session retention can change too; bypass the old classification in that case.

### Editable UI libraries: prediction before correction

The session Iggy file and library-bitmap registries currently key by catalog
and resource name. A loose `.iggy` file can change independently of the
catalog; its companion `.raw.iggytex` can change too. Bypass reuse only when
the relevant source or companion is editable, keeping already-open movies'
leases intact and allowing later openings to observe current data and errors.
The normal installed-archive path should retain its existing reads, sharing,
and GPU uploads; the extra checks occur on movie/library acquisition only.

The installed no-overlay production comparison loaded Edge of the World then
Dust District in both modes. All 430 recorded UI bitmap fingerprints and both
recorded collision-material fingerprints matched. The animation acquisition
span had 400 calls in each mode: medians were 33,232 versus 34,230 thread
cycles. Cached Iggy calls below 100,000 cycles had medians 10,045 versus 9,625
cycles (nine each). These spans include the temporary timing instrumentation.
The one cached shader-parameter call per run measured 16,555 versus 29,295
cycles, too few samples to establish its overhead. Cold acquisition times also
varied across owners, and bitmap signature logging occurs within bitmap spans;
no general loading or frame-time claim is made. The edited-file and concurrent
generation branches were source-reviewed; this comparison had no active
editable layers.

### Editable streamed images: investigation and prediction

Scene, fixed-view and UI image owners can currently retain a path across
levels even when an editable base image or one of its separate mip files can
change. Before changing that, trace all owners and GPU-view handoffs together.
The expected correction is to keep the existing upload-phase classification
and active view leases, while re-acquiring affected identities at the next
appropriate boundary. Unedited resources should keep their existing reuse,
uploaded bytes and frame-loop behavior. Any additional checks belong to
acquisition or level transitions, not every streaming frame. Measure actual
acquisition counts, uploads, input fingerprints and only the affected CPU
spans before keeping a change.

The no-overlay EotW / Dust / EotW production comparison matched 11,849
image-packing descriptors and payload checksums, 430 UI bitmap fingerprints,
and three collision-material fingerprints. The affected resident-image
acquisition had 1,065 calls in each mode and a 4,200-cycle median in both.
Image preparation included checksum work in the measured span, so its totals
cannot establish an uninstrumented speed difference. No editable layer was
active; the editable branches and overlapping-handle behavior were reviewed
from the ownership code rather than observed in that run. Asset-ID checks at
level cleanup also account for independently reconstructed Bevy handles; they
do not keep an asset alive.

### Combined level manifests: investigation and prediction

`acquire_level_list` currently combines init, common and map manifests by
cloning every resource descriptor, including its two owned strings. The init
and common lists remain cached independently while the combined copy is live.
The measured Edge of the World combined list contains 46,546 descriptors and
counts 6,878,036 bytes of vector and String capacity; that is not all waste,
because map-only descriptors are still needed and the count is not RSS.

Investigate keeping three borrowed/shared manifest segments in load order,
with map data released when its final consumer finishes. The predicted saving
is the duplicate init/common descriptor and string storage plus the temporary
clone work; one copy of every active map descriptor remains necessary. Before
implementing, account for indexed request matching, report traversal, overlap
between preparations and editable-manifest invalidation. Compare exact request
order and progress, retained capacities, and only the affected assembly,
precredit and read-history CPU spans. Per-entry lookup must not turn into an
unmeasured gameplay-frame regression.

The same manifest reader currently lowercases each path into a new String and
then calls `replace` even when it contains no backslashes. Copy the path once,
lowercase it in place and allocate a replacement only when a backslash exists.
Predict one fewer temporary path allocation for each forward-slash-only entry,
with unchanged ASCII normalization, error handling and request order. Measure
the actual separator mix and the affected manifest-assembly span independently
of segmented-list reuse before keeping this change.

Three production modes compared the old flat list, the flat list with the
normalization change, and the segmented list. Edge of the World / Dust / Edge
of the World had matching ordered-list fingerprints, coverage totals, contact
signatures and collision-material fingerprints. Each combined list included
26,193 init/common entries whose duplicate descriptor and String capacities
totaled 3,492,748 bytes in the old flat list. The segmented lists instead
borrow those entries from the cached source sections. The sections' vectors
have more spare capacity than the flat vector; using the recorded capacities,
the derived difference for the Edge of the World live lists is approximately
3,177,148 bytes, excluding Arc headers and allocator overhead. This describes
loading-time capacities, not process RSS or gameplay residency.

Across the three loads, the recorded manifest-assembly spans totaled
480,339,335 cycles with the normalized flat list and 412,565,405 with the
segmented list. The affected read-history instrumentation counted 62,972
reads in both modes, totaling 200,394,648 versus 200,477,467 cycles. Those
are instrumented startup spans from one run, not a frame-time result. The
diagnostic uses a Flat/Segmented variant to compare both paths in one binary;
the retained implementation has only the segmented layout.

The five source-manifest reads prepared 87,529 entries and recorded no
backslashes. The new normalization therefore avoids one temporary path
allocation per entry in this sample. Preparation spans varied between runs,
including a slower Dust sample, so no general CPU speedup is assigned to
normalization. Loose manifests still use fresh reads; overlap and nonstandard
paths retain the same handling.

### Physics-system skin sources: prediction before implementation

`physics_skinning::load_skins` currently reads and parses a skeleton and an
MD6 mesh for every simulated system, then keeps a separate copy of immutable
rest data and decoded model geometry in each `SystemSkin`. The original MD6
loader (`14025aa00`) and resource registry (`1400607f0`) acquire shared
resource identities; `14076abc0` constructs each system's own runtime bodies.
Reuse successful immutable rig and model preparations by their resource paths
within the level, with separate per-instance transforms, palettes and physics
state. Editable overlays retain fresh acquisitions and errors stay visible.

Predict one source read/decode per distinct repeated skeleton or model path,
lower retained immutable data where systems share a source, and no added
per-frame reference-count operations. Measure repeated paths, retained data
capacities, skin inputs and the affected skinning loop; no map-specific names,
RSS savings or frame-time improvement are assumed. If a source has only one
consumer, the shared representation's overhead must also be accounted for.

Scene setup independently resolves and decodes the same MD6 sources after
physics-system preparation, despite the physics owners already retaining them.
Predict that borrowing those successful model identities for scene setup will
avoid one resolve/read/decode for each distinct shared placement path and
avoid the transient second decoded model. Non-physics models and editable
overlays keep their existing acquisition path. No change to frame work is
expected; count actual reused paths and compare prepared mesh inputs.
For scene models without a physics owner, keep the decoded value directly in
the temporary cache: allocating an `Arc` for every unrelated model would add
one allocation per resource without sharing or improving runtime ownership.

The history scopes for `skeleton`, `baseModel`, and `md6Def` are predicted to
release the corresponding level-only path strings after the last overlapping
level retires. The existing EotW/Dust/EotW trace retained 79 names for each
class (7,644, 7,880, and 7,988 bytes of string capacity respectively), but that
is not a prediction of process RSS. Acquisition and release happen at level
transitions, not in the walking loop.

The existing `SystemSkin::current` also allocates pose and bookkeeping vectors
on every update, including when its resulting palette is unchanged. Its cost
and the potential savings from reusable per-instance scratch space are not yet
measured; that independent hot-loop change must be predicted and measured
before altering the pose path. Moving animated physics meshes to GPU skinning
is already tracked in the table above.

The generic animated-object path and physics skinning need the same mesh,
palette and shadow publication. Extract the existing publication without
changing its allocations, lookup order or unchanged-palette early return;
predict no change to physics per-frame work, and compare the affected pose
and publication spans rather than whole-frame CPU.

In a same-build EotW moving-player comparison, four physics instances shared
one rig and one model; all four input fingerprints matched the separate-source
mode. Rig payload fell from 6,272 to 1,568 bytes and model payload from 52,032
to 13,008 bytes, excluding allocation headers and hash-table overhead. One
scene source reused the physics model; its measured acquisition was 218,820
versus 2,905 thread cycles in this single pair. Physics acquisition totals
were 2,061,185 versus 1,174,810 cycles across four calls. Per-call pose costs
were 6,326 versus 6,028 cycles and palette costs 1,898 versus 1,568 cycles;
the diagnostic retained both input representations, and these are not
whole-frame timings. At exit each run released 58 entries in each history
class. A separate same-build EotW -> Dust -> Dust Return -> EotW comparison
matched every skin input fingerprint. Its unique rig payloads were
6,272 -> 1,568, 4,704 -> 3,136, 1,568 -> 1,568, and 6,272 -> 1,568 bytes;
model payloads were 52,032 -> 13,008, 33,744 -> 20,736, 13,008 -> 13,008,
and 52,032 -> 13,008 bytes. Scene setup reused 1, 2, 1 and 1 model paths.
The singleton case still has shared-allocation overhead; the scene source
also avoids a second decode. Each transition released its level history.
These payload counts exclude allocator overhead and are not process RSS;
editable overlays were source-reviewed but not exercised.
The publication helper itself was moved without changing its operations or
lookup order, but its targeted CPU cost has not yet been measured; the two
walking spans above cover pose and palette calculation only. Measure the
publication path alongside the next already-required animated-object build.

### Particle parameter blocks: prediction before implementation

FX particle descriptors can reference an `arkDeclParmBlock`; the existing
world FX admission rejects those effects because the original per-instance
parameter and masking path is absent. The original deserializer `14098cdd0`
uses each registered renderParm's declared value type; `140227cd0` and
`140228110` apply static and changing blocks to the individual particle model.

Acquire and share a block only when an active owner needs it, keep existing
image and shader owners for its dependencies, and release the decoded block
and GPU bindings with their last users. Predict no new resource acquisition or
frame work for FX without a block; when a block is used, repeated live
references should share one read and decode. The original masking/color-grade
path requires its own conditional GPU work; it must not add a pass when that
path is inactive. Compare only the affected acquisition, publication and pass
costs, and verify values and bindings against installed data/original code.

### Dynamic particle retirement: prediction before integration

The acquisition and render caches can both retain the same material, so each
sees another strong reference after the last effect has released it. The same
issue affects image acquisitions and GPU residency. Change acquisition entries
to weak references, and retire render bindings only when a dynamic effect's
last instance releases them. A live definition, draw, image lease or in-flight
publication must keep the corresponding resource resident; after the final
image owner retires, a later request must reread its upload payload.

Predict lower idle CPU/GPU residency after dynamic effects stop, with no
additional per-frame scan. Weak upgrades and later reacquisition can add work
to effect start and stop, so measure those affected paths and resource counts
alongside the completed interactions feature. No saving or performance result
is claimed before that comparison.

### Compact loading-history paths: prediction before implementation

The successful-read history owns each path as a `String` inside a hash table.
Those paths never mutate after insertion. Store their immutable text as
`Box<str>` instead: the UTF-8 allocation and hash/equality semantics stay the
same, while each table value has a two-word header rather than a three-word
header. Prediction on 64-bit builds: table storage falls by eight bytes per
allocated bucket; path payload stays the same size because it is inserted
from a borrowed string at exact length. Hash-table control bytes, allocator
rounding and process RSS are excluded. This does not remove paths or change
owner-driven history retirement and progress accounting.

Predict similar affected read/lookup time, with less table data touched; the
boxing conversion must not introduce a second allocation. Compare the existing
opt-in read-history thread-cycle totals, path/entry counts, per-kind table
capacity and acquisition/progress results on the same moving route and level
transitions before attributing any speed or physical-memory result.

### Scrolling-water particle program: prediction before verification

The installed `particle/scrolling_water` shader always samples two scrolling
distortion maps, opacity, normals and diffuse, then uses its authored lighting,
soft-contact, alpha-mask and fog options. Prepare those maps through the existing
particle image owner and select the program as a pipeline specialization. Predict
no extra texture reads or per-pixel branch for other particle programs once the
specialization is compiled; scrolling-water draws incur the five original samples.
Dynamic-effect lifetimes and shader inputs must be checked together when the
complete interaction path is built. These predictions are not measured results.

### Runtime world-material reuse: prediction before implementation

The worker and startup surface preparer now report image-acquisition failures
as errors before reserving mesh/material assets. Expected effect: unchanged
successful-path GPU work; failed runtime requests terminate with their source
error rather than panicking and leaving readiness pending. This is a failure
handling correction, with no CPU or memory improvement claim. Runtime proxy
publication uses the same bundle as startup and returns its actual entity ID
for the existing render-pipeline readiness owner. These changes remain unbuilt
until the complete dynamic material coordinator is connected.

Startup currently drops its material-name cache after publishing scene assets.
Runtime world-mesh and decal effects need the same material/program and image
owners. Transfer the existing cache to a level-scoped runtime owner, rather than
creating duplicate GPU materials or eagerly decoding additional declarations.
The scene already retains its published material handles; the transferred map
will additionally retain path keys, lookup-table capacity and cached metadata
until level teardown. Predict no extra GPU assets or per-frame lookup work when
no runtime effect requests one, but a measurable increase in retained CPU cache
metadata compared with dropping this map. Record its entry count, capacities and
path bytes, and measure first-use/reuse and retirement paths; do not call it a
memory saving. If the cost is material, replace the map with a compact shared
identity index before completing the lifecycle audit.

### Masking surface state: implementation prediction

The original distortion task also draws masking surfaces (`14034fe00`
registers `1403222f0` at task offset `0x540`). The masking loop preserves the
selected material's nine-word state and clears only word 5 bit `0x10`, which
is depth-write enable. The shared state helper ports this operation with no
runtime cost until the mask renderer is connected. Expected active cost is
one bit clear per prepared state; it introduces no allocations or GPU work.
The task clears its mask output even for an empty surface list, so the earlier
assumption that original execution itself must be absent when grading is
inactive was unsupported. A host omission may still be equivalent when no
consumer needs the mask, but requires establishing every consumer first.

Mask admission follow-up: `14033b350` instructions `14033ba23..14033bab8`
require masking-program availability, an ordered positive per-object bend-time
factor (140342640 with zero fallback), and stageSort+stageSortAdjust unequal
to runtime threshold 0 (boat volume). `model_masking_admitted` ports these
comparisons for the pending renderer; no per-frame work is introduced before
integration. Expected integration cost is these scalar comparisons per
already-admitted model surface, with no declaration reads or allocations.

### Particle automatic parameter updates: prediction

`render_model::update_particle_parameters` ports 140228110 using the existing
paired-slot owner and removal helper. 140226930 proves that its protected
bend-time bit means the authored pblock contains that registered parameter;
140236990 proves scalar writes splat four lanes. It removes/replaces at most
two keys, retains Vec capacity, and never grows from repeated updates after
space for those keys exists. The helper remains unconnected and unbuilt;
expected integration cost is two bounded key scans and at most two appends,
with no resource reads or extra GPU work. Do not apply it before merging the
incoming instance block or replace omitted keys with per-frame defaults.

### Mask grayscale consumer implementation

The pending mask consumer now has a complete host pass and installed-program
WGSL port in `bevy_backend::mask_grading`. It consumes caller-owned HDR/mask
views and the existing adaptation buffer, reuses unchanged bind groups and
uniforms, and owns no target textures. The prediction remains zero runtime
work until the actual effect owner activates it; an active invocation issues
one fullscreen draw. Pipeline construction must stay lazy at the effect/view
owner. No runtime owner or producer calls the pass yet, so this is unbuilt
integration work and has no verified output or timing claim. The formula uses
max(R,G,B), unsaturated mask*greyAmount, original invert semantics, and the
existing HDR range conversion functions; it preserves source alpha.

### Per-instance particle masking transport: prediction before implementation

Carry the authored bend-time scalar in the existing instance clip_fade.z
padding and extend the existing flat fade/radius varying within its location.
This adds no instance buffer bytes, allocation or texture acquisition. The
normal shader specialization keeps masking disabled, allowing its unused
factor/branch to be eliminated. The mask specialization must return after
original opacity/ClipAlpha and before lighting. Expected additional CPU work
is one declaration lookup at system construction and one scalar copy into
existing padding per published particle. This is incomplete integration;
shader output and affected upload/vertex costs require later production GPU
capture, and world FX rejection must remain until target/pass/consumer and
dynamic per-instance overrides are all connected.

Particle mask submission prediction: add an explicit record_mask mode to the
existing ParticlePass rather than a second buffer/image owner. Pipeline and
material cache keys distinguish masking from colour. Active mask work uses
the original material state with depth writes disabled, stencil reference0,
R8_UNORM output and the opacity-only shader specialization. Ordinary record
uses colour mode. No additional pass, target allocation or upload occurs until
record_mask is invoked; the caller must gate it on actual mask demand. Shader
and affected record/upload costs remain to be measured after integration.

Mask target ownership implementation: predicted active logical payload is one
R8 texel per full-resolution pixel (minimum8x8), with no mip chain or duplicate
CPU image. Allocation occurs only on first prepare/extent change, clear occurs
once per requested mask frame, and release_view drops both target and cached
input references. The pipeline and uniform buffer can remain reusable without
retaining scene textures. This is still inactive integration work; no memory
or pass timing is claimed until its actual consuming view is connected.
# Shared skeleton acquisition and runtime ownership — prediction

Before integrating the shared owner: player body/arms, arm rendering, rest-skin
preparation and physics should use one immutable Edge skeleton identity per
catalog/path, coalescing overlapping reads and parses. A repeated acquisition
while that identity is live should perform no skeleton read/parse. Mutable
poses and derived physics matrices remain independent. The body-camera pose
should stop copying its parent array each frame, saving one allocation and
`parent_count * size_of::<Option<usize>>()` copied bytes per body pose; compare
only that block over a moving route with the existing diagnostic switch.
The cost is retaining names and inverse-bind data with the skeleton until its
last consumer releases it. Acquisition/release identity timestamps and separate
core/name/inverse-bind logical-byte counts must demonstrate the actual peak
and retained-byte tradeoff. Do not infer an RSS or total CPU improvement from
the removed copy or from debug load duration. This is a host weak/coalesced
registry for the original `1400607f0` identity and `14024f2a0` skeleton loader;
GPU output and pose behavior must remain unchanged.

The same owner sweep found first-person arm/body render models still reading
and decoding BMD6 directly. Route them through the existing `ModelSources`
owner and retain its Arc instead of a separate `ModelInfo`. Prediction: source
and decoded-content signatures stay identical; repeated aliases inside the arm preparation scope avoid another read/decode,
while a unique arm still has one read/decode and no claimed payload saving. The normal arm mesh upload and
per-frame skinning do not change. Include this acquisition in the next
production identity/retirement comparison before claiming a measured gain.


The four-map BMD6 comparison invalidated the added global cache prediction:
separate/shared both performed 203 reads/decodes for 210 requests. Existing
setup-to-physics sharing already covered the exercised overlap. Remove that
additional registry rather than pinning extra resources to create cache hits.
Any future cross-owner cache requires an actual concurrent installed use case
and an affected-function/residency measurement; it is not a current gain.

The aggregate Rig global cache has also been removed after reviewing every
integrated caller: body/arms use distinct model paths and usable instances
already share the containing BasicRig asset. It had no established additional
overlap to optimize. The common typed loader remains; skeleton resource
sharing is measured separately because those consumers do overlap.

Initial runtime image failure prediction: preserve successful-path IO,
uploads and output, with no failure-map allocation for successful resident
images. A failed base read/upload should stop the currently published effect
generation once, drop its waiting batch and release only that generation's
source leases through existing retirement. Failure storage is sparse and
bounded by actual scene slots, clearing on dynamic slot retirement/reuse.
Finer-mip failures keep the existing resident texture. This fixes unbounded
waiting/retention on the demonstrated source error path; it is not a claimed
steady-state CPU improvement. Measure the affected coordinator/image-owner
paths and exercise the actual failure route after compilation.

Shared-skeleton release result (`a8fc323`): 17 live reuse hits remove 17 of
225 decodes across four loads; all 79 skeleton signatures and model content
signatures match. Full-representation peak logical payload falls from 60,006
to 34,265 bytes and final live identities are zero. This is not a claim about
the old subset-only representation or total RAM. Walking confirms the exact
predicted one-allocation/320-byte parent-copy removal per pose; median isolated
block cycles fall 2,905 -> 1,540 over 3,529/3,357 samples. The allocation-count
prediction matches. Aggregate read/parse timing drift is not attributed to
sharing; it contains cache/path effects. No further optimization is justified
by those aggregate cycles alone. Full source/measurement scope is recorded in
the parity ledger.


Archive-session retirement prediction: normal map changes retain the same
catalog and therefore should have unchanged reads, decodes, uploads and hot
paths. When the desktop session ends, release its static root catalog lease;
after the last real consumer/worker releases it, remove that identity's
shared declaration texts, contact database, camera-blur metadata, animation
pins, render-parameter metadata, CPU movie bitmaps and manifest cache entries.
Active payload Arcs may outlive the removed cache entry. The expected result
is zero cache entries for that retired identity, not a claimed RSS reduction
or CPU speedup. The diagnostic records removed owner entries on actual
catalog destruction. Immutable installation-keyed shader indices and live
weak skeleton identities retain their separate existing owners.

The first catalog-shutdown run invalidated the assumed final-owner model:
the pause movie thread also kept a strong catalog lease. Release that lease
at session teardown without changing its per-call fast path, and include
map-info metadata in the namespace retirement. Predict no change to menu CPU
or map acquisition and a final catalog-destruction record after the last
consumer releases; do not infer retirement from an exit-code-zero client.

The second shutdown run still reported one consumer. The concrete owner is
an unjoined movie worker, not the main thread's TLS. Join that owned worker
and wake any pending image reply before main image resources are destroyed.
Predict actual worker/TLS/stack retirement before the catalog root ends;
normal movie frames add no work. Named-image acquisition requires two short
mutex operations and one cancellation-sender clone. This correctness cost
belongs to that callback, not whole-frame CPU, and carries no performance
improvement claim. Remove the ineffective main-thread TLS cleanup.

The joined-worker production run (ce831ef) matches the corrected ownership
prediction: zero remaining catalog users at root release, followed by cache
and read-history destruction with zero remaining catalog histories. It does
not establish an RSS saving or faster menu acquisition; the extra named-image
cancellation bookkeeping is not presented as a CPU optimization.


D3D12 mixed-lifetime heap fragmentation (2026-11-09): the completed seven-
quality route has no empty heaps, but reservation grows while live bytes
remain bounded. Sampler-index sharing removes103.94MiB of live allocation
payload and cuts acquisition-only mean cost45.3x, but does not compact the
remaining heaps. Main artifacts/resource-quality-blocks-20261109/blocks.json
attributes the free space to heaps pinned by live textures, material uniforms
and other input buffers. A relocation/segregation design needs its own
allocation-domain and GPU-fence evidence before implementation: releasing
these live owners to force an empty heap would invalidate rendering. Potential
recoverable capacity is bounded by the roughly1GiB reservation growth on this
route, not a predicted guaranteed saving; no compaction change was made.


Autonomous motion event dispatch (2026-11-10): RunningGraph::execute cloned the selected Node (parameters, ports and links) before dispatch. Borrow the node from the immutable graph field while updating the instance's separate runtime fields. Expect one fewer node-tree clone per dispatched event and one fewer temporary name allocation per named-variable write. SceneMotion::step did not perform these copies. Compare actual motion definitions, initial poses and event output before claiming any runtime gain. The original keyframe action 140533460 reads its declaration identity, with mutable playback stored separately.


Shader admission metadata (2026-11-09): ProgramLibrary caches admitted/unsupported shadow sources by program+variant signature. Different signatures can still reference the same UCD stage, and water/boat checksum admission can request stages repeatedly. Full stage bytes currently retire immediately, so this is repeated preparation work rather than a resident-byte leak. A future measured metadata cache could keep validated extent/checksum facts per stage ID without pinning unpacked DXBC. Estimated removable work is (stage requests minus unique requested IDs) source reads/decompressions in the admission functions; no steady per-frame gain is predicted for already prepared materials. Wait for actual material-admission request/ID and affected-function cost measurements before adding storage; the windowless CPU preparation route does not exercise the complete renderer admission path. Keep bytecode identity checks and explicit export intact, and remove any cache that supplies no measured reuse. Native stage loading1402ca440; source/include checking and native GPU bank publication are separate unsupported owner roles.


Mixed-lifetime mesh slabs (2026-11-09): actual windowless EotW/Dust upload/removal leaves the same four host meshes (4/24/4/4 vertices) that existed before map preparation. One four-vertex host mesh shares a slab that grows from1048608 to40312752 buffer bytes during map upload. Its remaining lease prevents that live buffer from retiring after map meshes disappear; device-reported live allocation increases by39256064 bytes for that slab. This is different from the already-recorded D3D12 reserved-heap fragmentation. Separating long-lived bootstrap geometry or carefully compacting at a quiescent boundary could recover most of that capacity. Wait for a complete allocation-domain and fence design plus affected upload/allocation measurements; globally disabling resident-slab growth can increase active-level fragmentation and new buffer allocations. Current maps otherwise release their actual GPU asset identities. Evidence: artifacts/render-asset-lifetimes-v5-20261109-observation/stderr.log. The measured bootstrap-only separation is now implemented. The same-build EotW/Dust observation reclaimed 39,256,064 bytes of live allocations after teardown in both maps. Dust active allocations were 8,978,432 bytes higher in that sample. This leaves the separate driver-heap fragmentation question open.

Shader stage admission follow-up: the implemented level-local checksum cache avoided 992 of 1,070 actual cached-stage reads/inflations over EotW and Dust preparation. The two dev samples recorded 130.8M -> 13.8M thread cycles in the affected calls. Ordered stage identities and resolved material fingerprints match. See the resource parity ledger for scope and retained metadata cost.

World particle surface submission (`bevy_backend/particle_meshes`): active frames still group borrowed draws by model/material in a temporary map with one vector per active key. Removing that grouping could save one map allocation and at least one vector allocation per active key, with unchanged proxy ordering and lighting-record indices. Measure the active-key count and the grouping span on real particle frames before changing the grouping. Empty publications now bypass this work.

Iggy section residency (2026-11-10). The installed Iggy reader 141093380 executes relocation programs for the section mask 0x102 supplied by 141028ea0. The host retains the serialized member and resolves section-relative pointers in place. An index census of all 55 selected installed .iggy paths found 90,786,940 member bytes, of which 90,457,592 are the loaded sections. The 15 sampled paths from the loading/pause trace and the named HUD/Journal entries account for 7,332,452 source bytes and at most 74,040 removable bytes, including 46,160 relocation bytes. This is a maximum for that sampled set, not an estimate of a session's resident heap. Compaction would copy the data sections or require an additional selective archive reader and a change to the complete-file byte interface. Keep the source-backed format on this evidence. The existing owner already reuses Iggy/ABC identities and reads the selected language on demand. Relocation lookup metadata is a separate cost. Evidence: DH2-collision-staging/artifacts/iggy-payload-census-20261110.json.

The Edge channel indices (+0x60, accessed by 1412e6a70 and its channel
functions) are currently decoded once into u16 arrays as well as
retained in the clip. A source-backed view could eliminate up to two
bytes per channel plus the eight Vec headers per clip. Unlike the
joint-weight slice this view would replace a hot per-channel iterator.
Keep the arrays until same-build installed pose sampling shows that
checked little-endian source iteration does not cost more in playback.


The retained host table is 524 typed bytes, plus its Arc allocation header.
Its Catalog adds one mutex-protected optional Arc. In the ordinary level
both world libraries share that table. Between levels the Catalog keeps
the small table rather than the executable bytes. A failed source read
leaves the owner empty so the next request can retry. The adjacent component
metadata work is also implemented: ComponentTypes::acquire shares the immutable
class hierarchy, factory descriptors and dependency plan through Catalog.
The installed EotW/Dust/EotW comparison reduced three executable reads to one;
all named class relations, factory/definition descriptors and 645 selected
preparation records matched, and final owner destruction was observed.
See component-metadata-relations-20261111-comparison.json and its acceptance
entry in the resource parity ledger. No walking CPU timing is inferred.

Wind update source scratch (2026-11-11; allocation model corrected).
update_vegetation_wind allocates ONE Vec for the whole update, with capacity
28 * max(source_count,1) words, then appends stack-returned [u32;28] records.
It does not allocate one Vec per source. A retained scratch could remove one
allocation per active update, at112 * max(source_count,1) resident bytes.
Alternatively, writing those already-encoded words directly into the existing
ShaderBuffer byte backing could remove both the temporary allocation and its
second copy without retaining a separate scratch, but needs an explicit
runtime-array ABI/write contract and affected-function evidence. The current
serializer backing already reuses exact-sized storage. Do not claim a saving
for this unimplemented opportunity or multiply allocation counts by source
count. Playback values, upload scheduling and GPU work must stay unchanged.


- World FX timer iteration (`world_particle_state::advance`) still moves out its timer Vec and pushes surviving callbacks into a new Vec. Reusing two callback buffers should remove allocation proportional to active timer frames while preserving native callback insertion order. This predates the graph-owner recovery; no gain is claimed without an isolated active-timer observation. It is left separate from the required subscription/startup/retirement contract.


Host benchmark camera replay (2026-11-15): controls::camera_controls currently
rebuilds its segment-length Vec each replay frame. A prepared segment table
would avoid one allocation and the repeated distance calculations for an
unchanged path (storage proportional to path segments). This exists only in
the explicit benchmark driver, not ordinary player movement. It is outside
the current correctness repairs and must be measured in that function before
claiming or implementing an improvement; no FPS/CPU gain is claimed here.


Stock GPU clustering buffer reuse (2026-11-15; host backend opportunity).
`vendor/bevy_pbr-0.19.1/src/cluster/gpu.rs::prepare_clusters_for_gpu_clustering`
constructs a new `ViewClusterBindings` and `ViewGpuClusteringBuffers` for each
view on every preparation, then replaces the view components. The completed
seven-state EotW quality observation recorded these five allocation labels:

| Buffer label/type | Creations | Cumulative allocation extents (bytes) | Maximum live extents (bytes) |
|---|---:|---:|---:|
| `StorageBuffer<GpuClusterableObjectIndexListsStorage>` | 2,409 | 631,504,896 | 1,048,576 |
| `StorageBuffer<GpuClusterOffsetsAndCountsStorage>` | 2,409 | 223,674,368 | 524,288 |
| `UninitBufferVec<ClusterableObjectZSlice>` | 2,409 | 157,876,224 | 262,144 |
| `clustering Z slicing metadata buffer` | 2,409 | 157,876,224 | 262,144 |
| `UninitBufferVec<[UVec4; 2]>` (scratch offsets/counts) | 2,409 | 223,674,368 | 524,288 |

Total: 12,045 creations and 1,394,606,080 cumulative allocation bytes. These
are DX12 allocation extents (including allocation granularity), not uploaded
payload bytes, bus traffic, or concurrent residency. Individual label peaks
are not necessarily simultaneous. Every recorded creation was freed; this is
balanced per-frame streaming, not missing ownership or a demonstrated leak.
Evidence: `artifacts/quality-dx12-label-churn-20261115.json`, derived from the
completed `active-resource-runtime-20261115T000412Z-dfa8d355/10-quality-eotw_p_lowchaos/runtime.log`.

Proposal: preserve buffers in their existing per-view components and update
contents/reserve capacity rather than replace all five owners each frame.
Prediction, conditional on stable capacities: avoid four or five fixed GPU
allocations per view preparation; growth and actual view replacement still
allocate, and view retirement must still release the same owners. No CPU,
GPU-time, FPS, or steady-state memory improvement has been measured. This is
a host backend optimization, not a claim that the original uses Bevy's cluster
algorithm or buffers.

Why it waits: reuse requires explicit initialization/reset of scratch counts,
metadata and indirect arguments, capacity/growth and binding replacement,
plus proof that pending GPU metadata readbacks remain associated with the
correct view generation and submitted contents. Current ownership is balanced.
An isolated affected-function/allocation observation must preserve clustering
output, resizing, asynchronous readback ordering and final retirement before
this separate optimization is accepted. Do not duplicate the cluster pipeline
or introduce another resource cache to reduce this count.

## Music output batching (2026-11-15)

Host: the canonical output engine currently pulls one frame at a time;
Wwise walks music contexts and automation once per 1024-frame quantum.
The new scheduler uses that existing engine rather than allocating another
mixer/output device. Context-fade targets are constant within each quantum,
but their inexpensive evaluation and segment/clip admission checks currently
run through the frame pull. At most eight overlapping ordinary music clips
would produce 384,000 such checks per second at 48 kHz. Expected benefit of
batching: reduce scheduler-only checks by up to 1024 times; no prediction is
made for total audio CPU, which includes decoding, filtering and bus effects.
This waits for a separate scoped output-render observation and a shared
block-pull API preserving sample-offset actions, starvation, pause, ramps,
bus activity and stream retirement. It is not a reason to add another player.

The unchanged shared spatial adapter also returns a small parameter Vec per
Playing::update. The music cache avoids hundreds of route/product rebuilds
but still uses that one small canonical input list. A borrowed/small-buffer
API would affect ordinary sounds too; its remaining allocation benefit must
be measured across those callers before changing their common interface.

Audiograph/objective integration sweep (2026-11-15):

- Bound objective targets that lack a final published pose still borrow
  WorldEffectFrames::frame, whose general bind traversal allocates a visited
  set and chain. Ordinary unbound/published targets use the nonallocating
  published_frame path. Expected remaining opportunity: eliminate up to two
  transient allocations per bound target update by extending the existing
  final-pose publication owner. This waits for actual bound-target demand and
  a per-function trace; do not introduce a second binding/pose cache alongside
  the particle/render agent's owner.
- Objectives::update currently clones the mailbox Arc once per update to
  publish marker overrides. Expected opportunity is one Arc increment/decrement
  pair per update, with no resident-memory saving. This is intentionally left
  as an interface cleanup until it can be measured in that function; no CPU
  performance claim is attached to this feature batch.

## Particle surface shadows (2026-11-15)

- The original draws each admitted FX renderer surface into a shadow view
  with one direct-instanced draw of its model shadow program. The rewrite
  issues one ShadowInstance per particle instance (after skipping instances
  outside the view, which does not change depth). The shadow pass's only
  instanced family (World) is the world shader class, not the model rigid
  program FX surfaces use, so it cannot stand in. Expected gain of a rigid
  direct-instanced shadow variant: draw count per renderer surface drops
  from its visible instance count to one, in the parallel collector and in
  local static-cache builds; CPU time in prepare_particle_shadow_instances
  and shadow encoding falls proportionally. Measured today at the eotw fly
  cluster: 4.0/2.7/0.4 particle shadow draws per frame
  (DH2_DEBUG_PARTICLE_SHADOWS), so the gain there is a few draws.
  Measured 2026-11-16 with eotw's Havok leaf system casting through the
  vegetation program: at most about 25 particle shadow draws per frame on
  the benchmark walk, of which about 15 would merge, against about 2,900
  shadow draws per frame (under 1%). Decision: not implemented; the gain is
  below the run-to-run noise of the shadow pass and does not pay for a
  second instanced rigid and vegetation shadow pipeline. Revisit only if a
  level measures particle shadow draws above about 5% of its shadow draws.

- Projectile629590 collector sorting currently uses stable Rust slice sorting to retain collector-order ties after initial-point/ray merge. The hit vectors and query scratch are retained, but stable sort may use temporary storage for larger hit sets. Port the source collector sorting implementation or supply a retained sorting workspace after source tie behavior is resolved; expected effect is only per-projectile collision collector scratch allocation, not a measured frame-time or memory saving. No performance test was run at user instruction.


- Rigid wind807680 host integration currently takes one canonical read guard
  per registered body before18d020 publication. It allocates no frame buffers
  and borrows cached aero faces. A single world-guard batch would remove these
  locks, but needs the canonical velocity publication adapter to accept a
  borrowed world without nesting its guard; expected gain is only lock-call
  overhead per wind-registered dynamic body. Deferred until parent completes
  shared frame publication integration; no measured timing claim.

- Implemented (2026-11-16): Breakable per-actor retirement now checks only its canonical target component list before admitting the existing global pending-effect dispatcher. Prediction: eliminate idle Nactors x Nscene-components shutdown scans. Evidence: Dust loaded, then exceeded the120-second runtime-retirement diagnostic deadline; sampled main stack was in pending_breakable_effect from begin_entity_retirement. Actual command ordering and effect acknowledgement remain unchanged. No post-change CPU number yet: the running diagnostic used the old binary and this worker did not build/test; parent owns combined verification.

- Historical prediction and final measurement (2026-11-16/17, Breakable retirement borrowing): the initial 261 memcpy samples (~32.625 CPU ms/s over eight seconds) were incorrectly attributed to this callsite and steady walking. That capture included retirement, and the shared Scene scope helpers have other callers. The unchanged raw evidence is retained with this classification correction. Valid steady-walking A/B windows contain zero samples in either affected arm; no steady-play CPU or FPS gain is claimed. Full-process traces of the same release then exercised 6,255 actual retirement calls per variant, with successful normal exits. Exact callsite regions show 9 inclusive sampled CPU ms in the legacy Scene arm versus 0 samples in the borrowed Scene arm: about 1.44 observed CPU microseconds per legacy call, with the new arm below the sampling evidence, not literally zero CPU. Nine samples imply sparse, roughly 33% or greater counting uncertainty, before run variability; no precise speedup percentage is justified. The broad caller measured 103 versus 92 sample-ms; removing the arm samples leaves common work at 94 versus 92 ms. Both arms call the same retirement kernel and preserve its acknowledgements. Keep this only as a small host teardown-copy optimization. Whole-run logical transfers fall from 165,632,400 to 17,013,600 bytes (89.728%); this is data movement, not resident RAM/VRAM saved. Evidence: main analysis/gameplay-repair-20261116/retirement-borrowing-comparison.json and the hash-matched raw ETW stores.

- Verified steady-walking opportunity (2026-11-17): PhysicsScene::pending_breakable_effect scans every scene entity/component although only Breakable journals can yield work. The valid8-second release trace contains47 exclusive samples in its exact function range (5.875CPUms/s), separate from teardown. A canonical pending-journal admission index could remove the idle scene scan, but it must preserve existing entity/component command ordering, generation reuse and every enqueue/acknowledgement path. Estimated upper bound at this view is that measured function cost; actual savings require a controlled affected-function A/B. Deferred while the larger gameplay batch receives compiler/runtime acceptance; this finding does not explain half the frame rate.


- The earlier walking-only borrowing report remains historical evidence at analysis/gameplay-repair-20261116/borrowing-ab-analysis.json. The final retirement result and corrected attribution are recorded above; neither supports a resident-memory, steady-play CPU or FPS claim.

- Valid walking profile (2026-11-17): main thread105.25CPUms/s and audio-output callback197.125CPUms/s, recorded separately over8seconds. The source-global pending_breakable_effect scan costs5.875exclusiveCPUms/s; world_models::update5.125; wgpu Queue::submit6.625. The unnamed string-keyed lookup atRVA3e8c5d0 costs8.25exclusiveCPUms/s but has no proved source name. These are targeted CPU measurements, not whole-frame/FPS or GPU bottleneck claims. No new optimization was implemented from them. Evidence: analysis/gameplay-repair-20261116/walking-live-valid-hotspots.json.

### Attached FX snapshot extraction (2026-11-17)

`WorldEffectFrames::clone` already clones its mutable pose maps during render
extraction. Publishing demanded managed equipment/projectile references adds
entries and, for actual tagged attachments, small per-target tag maps. The
main-world snapshot reuses stable name/tag allocations across frames and
prunes withdrawn demands, but extraction still clones those maps/strings
each frame. The incremental allocation/copy work is proportional to current
named targets and demanded tags; it is not zero, and no timing, memory-saving
or FPS improvement is claimed. No whole-level scan or second rig/palette cache
was introduced. Measure this existing clone boundary after the functional FX
validation; possible `clone_from` reuse must preserve snapshot separation and
generation withdrawal. Do not replace it with a new Arc/cache owner without
evidence of meaningful cost and a verified extraction/lifetime design.


### Voronoi CPU query: spatial index and immutable tetra planes (2026-11-17)

Before implementation, the immutable main db5bf17b release (SHA256 11BEFC94E3809D5A770F8E75DDABD773EEF64F5DEDD891F117F364BE3ACA65A9) was sampled for eight seconds on the saved EotW waterfront walking route at 1920x1080. All 21,553 actual Profile events were recovered, with no lost ETW events; 51 absent stacks and 12 first-IP mismatches retain the authoritative sampled leaf only. Exact unwind/PDB ownership gives `ProbeLightingSet::interpolate_query_sh` 189.875 aggregate CPU ms/s inclusive, nested `ProbeQuery::select` 175.750. The private `select_cell` body at RVA456e830..456eee1 costs125.250 exclusive:742 samples (92.750 CPU ms/s) lie in the all-centers scan/prologue before456ea00,260 (32.500) in four-candidate classification. These overlapping worker CPU costs do not establish a serial frame bottleneck or explain the user's entire FPS loss.

Prediction recorded before the change: replacing the all-centers scan with the actual original packed tree should lower select_cell to45–60 aggregate CPU ms/s at comparable query count/input distribution, preserving the approximately32.5 classification cost. Verify actual candidate visits and matching output, and investigate a result outside30% of this model before accepting. `DH2_DEBUG_PROBE_QUERY=linear|spatial` selects both sides in one build; `verify` performs both selections from identical retained query state and compares every output shader-record word, with position-keyed signatures and mismatch counts. `ProbeLightingSet::write_query_diagnostics(phase)` allows phase deltas; final-drop totals include loading and cannot be described as walking-only timing. ETW should scope the affected query functions, not whole-frame time.

Original381cd0 builds three temporary sorted coordinate arrays,385a10 sorts with tie-sensitive swaps,381730 builds eight-byte preorder nodes with cyclic axes and equal-coordinate median adjustment,3856c0 performs near-first four-nearest traversal and split-distance pruning.382d90 classifies those four candidates;385da0 retains cell/tetrahedron state.382130 prepares four unit face normals once;3836c0/382bb0 consume those planes. The rewrite had scanned all cell centers and regenerated tetra normals during every query. The canonical map ProbeLightingSet now owns the tree and PNW runtime tetra records own their48-byte plane backing. Construction sort/partition scratch drops at load completion; final map leases release all backing. No global query cache or per-query allocation is introduced.

Mapped-original oracle `DH2/analysis/performance-20261117/oracle-probe-tree.py` reuses the installed PE with only the already declared RenderDoc patch normalization. The original machine code passed156 tie-sensitive sorting cases,52 exact packed-node comparisons and932 nearest-result cases, including identical centers. This validates the algorithm transcription, not uncompiled Rust or full rendered frames. With `DH2_DEBUG_PROBE_QUERY_FIXTURE=<local binary path>`, actual compiled map loading emits tree/centers/runtime tetra normals for the same oracle's `--fixture` mode, which checks actual Rust tree bytes and every tetra normal against original machine code. Raw installed data remains local and must not be committed. Compilation, actual map fixture/SH verification and same-build scoped timing remain the acceptance gates; no measured improvement is claimed yet.

Scope limits: windowless production diagnostics disable PipelinedRenderingPlugin, so their frame rate is not a visible-session FPS measurement. GPU timeline markers add timestamp command encoders and can perturb work. Current broad atmosphere4.485ms includes more than fog; no per-effect GPU regression or original matched-walk parity is established. Static source sweep: model_motion already memoizes unchanged position/query state and projected_decals already keys lighting by bank generation/position. Particle publication and rigid/arm lighting still repeat queries for unchanged inputs; any additional memoization needs actual caller attribution and its own scoped A/B rather than being bundled into this algorithm change. Parent-object initial-cell borrowing in385da0 is omitted until an actual canonical parent query is supplied; no invented parent cache was added.
## Ocean query readback wait scope

`bevy_backend/ocean_height_queries/readback.rs::read_current_mapped` currently
uses `PollType::Wait { submission_index: None }` for a pending selected slot.
The direct-submission path already retains an actual submission index, but the
ordinary Bevy graph's map handoff does not expose one to this owner. This can
wait for later unrelated GPU work in addition to the selected ocean copy;
304c40's dependency is the selected staging result. Potential removable wait
is that unrelated tail, currently unmeasured, and may be zero when the slot is
already ready. Do not claim this explains the first-shot stall. A correction
requires the real graph submission receipt, matching output and scoped wait
measurements; neither an earlier frame number nor a guessed timeout can replace
that receipt. Deferred while the exact-generation correctness repair is checked.

The same handoff also clones all four completed float4 slices into the shared
query manager on each recorded frame, although only the selected slot changes.
This retains a second CPU result set and performs four Vec allocations/copies;
volume is16*sum(completed_ring_lengths) bytes per recorded frame (up to64KiB
at the actual1,024-point limit), not a measured resident-RAM saving. The source
304c40 map/copy has one CPU result destination. A future correction can make
that existing shared destination authoritative, but must preserve direct
readback diagnostics, head/particle/water clients, exact submission generations,
borrowing and shutdown. No CPU-time gain is assigned without scoped measurement.
It is deferred from the current readiness repair to avoid changing both its
storage lifetime and completion semantics before actual water behavior passes.


## Existing environment consumer scratch (2026-11-18)

DisplayScene, CameraScene and LensScene still collect their active ordinary
area references into a new Vec on each publication, then reuse it across their
parameter loops. The new FX override Frame does not add another such collection:
it reuses64 activation-order entries and16 rows, resolves numeric/image values
on the stack, and clones a row Arc only on identity change. The preparation and
legacy-pool binding systems have readonly run conditions so unchanged frames
avoid exclusive/mutable owner scheduling. Existing area scratch elimination is
not bundled into the new family: it needs scoped allocator/caller measurements
and a same-build comparison against the existing area traversal. The exact
removable allocation count is up to three per published view; no CPU time or
byte-saving claim is made without actual active-area capacities/call counts.


### Already-admitted placed surfaces: first-use program preparation (2026-11-18)

Prediction before implementation: for enrolled, already-created source surfaces,
matching MAIN/prepass/Alpha program creation moves into existing resource
preparation, leaving zero uncovered matching first-use keys. This is a startup
scheduling change, not a claimed steady CPU/FPS improvement. The same-run 58f
capture proves visible prepass231 and MAIN235 share actual Bmd6 mesh9643 /
Probe material1279, layout dbb22b87a008de00; prepass231 cost318.092ms. Alpha
pipeline251's357.517ms is proven to belong to the placed AlphaGpu owner, but its
exact source tuple is not captured and must not be inferred from nearby lines.

The staged change walks the already-created level roster once, deduplicates
actual mesh/material/source-route identities, and requests only those current
canonical keys. It loads no additional world assets or textures. Existing
PipelineCache and AlphaGpu caches share IDs with visible work; no new cache,
visible entity, shader permutation enumeration or normal-frame surface scan is
introduced. Completed roster/view settings bypass the exclusive preparer. Real
pending assets remain pending; the schedule uses actual current depth targets.
Surface records add one optional Arc field. A transient roster-build lookup
interns one Alpha descriptor per admitted material/source-bank, shared by all
its mesh/material pairs, then is dropped immediately. Existing FX trace reports
source-instance, unique-pair, Alpha-surface and Alpha-descriptor counts once at
enrollment. Work adds a MAIN-count scalar and one pending boolean;
transient vectors disappear on acknowledgement and shutdown drops the roster.

Acceptance still required: matched same-run preload/visible IDs and first-use
creation timestamps, unchanged draw/pass/barrier/output receipts, startup CPU,
memory and preparation duration. No measurement or appearance acceptance is
claimed from source review, parsing or patch checks. The raw count of visible
specialization receipts does not establish settled churn: it can include real
pending-key retries. Eliminating those retries needs separate measured evidence
and is not bundled here. Genuine unresolved skinned-model Alpha bank selectors
remain explicitly unadmitted; resource/data ownership must be proven before
their coverage can be extended. No speculative bank/permutation warmup is used.


### Missed CPU-skin lifecycle interface in placed program preparation

The540 same-run receipts resolve the previous prediction miss:27 late programs
became1, not zero. Alpha104 preparation IDs had zero new Alpha requests after
gameplay. The remaining MAIN438 cost5.183ms because the already-enrolled actual
mesh9643/Probe1279 changed vertex layout from5f762f1c3396db3a tobb2df3e837ba7ab6;
its material and view/mesh keys did not change. The source CPU publisher replaces
packed directions with Float32 normal/tangent streams and adds its actual float
bitangent. Setup's initial skin gate instead comes from optional rigid shadow
program metadata; forcing an initial pose/format would change geometry/output
and is deliberately not the repair.

Prediction before the correction: source-owner preparation requests the exact
current and forthcoming CPU-skin interfaces before entry; the formerly late
matching MAIN key should reuse an already-prepared ID (zero uncovered matching
late keys), without additional models, images, textures or visible proxies.
Only already-admitted scene/physics/Usable CPU publishers get this interface;
other surfaces request their actual current layout only. The shared writer
descriptor list plus Bevy's canonical packing/interner prevents independent
layout-format policy copies. MAIN/prepass/Alpha policy and caches remain shared.

Costs are bounded to setup/enrollment and actual pipeline preparation: one
CPU-owner boolean per existing Surface record; one temporary deformation set
at each of the two existing lifecycle phases; a temporary sorted attribute map
for an actual CPU-skin output layout and normal pipeline-ID vectors. The set/map
is immediately dropped, equal current/future layouts request no extra key, and
settled frames add no scan, allocation or format conversion. Existing pending
GPU work remains pending. No second persistent cache or extra draw/pass exists.
Root validation must match the same-run future-layout preload receipt against
actual visible source/key/layout, compare first-use creation times, startup
duration/memory and unchanged output/retirement. No FPS improvement is inferred.

### Local shadow source certificates — 2026-11-19

Prediction before validation: changed or withdrawn static model sources will
stop reusing stale local atlas pixels; unchanged sources keep their allocation.
The check borrows the already-collected per-light side roster, uses palette
weak identity, compares the exact published rigid affine matrix and existing
runtime surface inputs. It allocates no per-frame comparison vector and copies
no skeleton pose. Each retained cache input owns one optional Weak pointer and
64 bytes of rigid matrix per existing model record; replacement releases those
certificates with the same cache entry. No startup, frame-time or FPS benefit
is claimed; actual root validation must cover pose changes, Hide/removal,
unchanged allocation reuse, GPU completion and shutdown.

Opened-owner opportunity retained: publish_local_shadow_draws constructs an
uncached LocalStaticInputs (including runtime surface clones) before selecting
an existing cached entry. That existing settled-frame construction could be
deferred to the uncached branch after measuring it; this repair does not claim
or introduce a resource/performance improvement there.

### Canonical passive constraint admission — 2026-11-19

Prediction before validation: previously unowned supported passive declarations
add joint rows to existing bodies; controlled assembly admission and all body,
shape, model and texture counts stay unchanged. No CPU/FPS improvement is
claimed for adding missing physics behavior. Immutable per-declaration Arcs
are shared during setup, while generic fields, endpoint-name sets and actual
legacy-owner names are released after preparation. The settled admission path
checks one pending flag; only unfinished real Start work scans the typed pool.
Solver rows/history and partial callback cursors belong to the shared world
until genuine removal acknowledgements complete. The observer borrows state
only under the explicit action selector and retains no normal-frame history.

Opened-owner opportunity: the legacy machinery recipe planner still initially
projects all constraints before choosing its controlled graph, and typed
passive acquisition must project the remaining actual declarations. Excluding
confirmed legacy owners before typed resolution avoids decoding those twice,
but the old temporary numeric projection of unowned entries could eventually
be shared through the canonical declaration owner. This remains setup-only
work and requires a measured source-parity refactor; no new permanent cache or
performance claim is introduced to avoid it.

WhaleOilTank admission prediction (2026-11-19). Newly admitted tank components
retain one compact runtime plus shared typed declarations and canonical pusher
prototype leases; they add the authored pusher draws. Expect startup/model
residency cost for those genuinely required resources and bounded work while a
real damage timer or ejection callback is pending. The normal update checks one
scene dirty flag and performs no tank roster walk once settled. The pending
walk is restricted to this component pool, never the level's entity list; it
does not decode resources, sample RNG, or allocate a frame history. Shared
window-tag metadata is resolved with the same Observable declaration owner.
No CPU/RAM/FPS improvement is claimed or measured. Future named material
parameter publication must reuse the canonical renderer override owner; do
not introduce a per-tank material cache to hide that documented gap.

Crash repair prediction (2026-11-19): rotation-limit measurement adds the
source's one face scan when a polytope attaches to a motion; box/sphere angles
are constants and compound flag4 skips the operation. It borrows already
resident face metadata, allocates nothing and adds no per-frame scan/cache.
Released placed chunks register one canonical clock record on actual demand,
preserving the existing record when present and retiring it with the actor.
Expect the two former abort paths to complete; no frame-time improvement or
RAM reduction is claimed. Verification should exercise real bolt pickup,
nest-fragment activation and speaker-support release, followed by normal exit,
without unrelated whole-CPU benchmarks.


Managed shader-clock name lookup (2026-11-19): prediction before editing was to remove N case-insensitive placement comparisons for each changed runtime/arm model selector, using its existing render owner first. Unchanged clock publications were already skipped. An optimized standalone CPU measurement over 8,419 installed EotW entity names (not expanded runtime placements), 10,000 calls per round/five rounds, measured median name-selection cost 5.232 us before and 0.0375 us after; duplicated lists of 16,838/33,676 entries measured 10.692/22.225 us before and 0.0379/0.0378 us after. ECS/resource lookups are excluded. Runtime actor output matched and the unchanged placed path matched for every input name. Source/measurement: ignored analysis/gameplay-repair-20261116/model-key-lookup-cost-20261119.{rs,txt}; audit: blink-endpoint-timespace-audit-20261119.md. This small lookup reduction does not explain or establish an endpoint-stall fix. Saved cast samples were predominantly waits, with unresolved/inlined IP limitations and no original Blink timing baseline. Preserve native unchanged-selector subtree traversal. Further profile-driven work should measure the real transition stage and worker dependency, rather than remove source-required traversal or invent a freeze bypass.
# Heart owner scope churn — 2026-11-21

Rejected experiment. Replacing the explicit `Hearts` remove/reinsert with `World::resource_scope` preserved behavior but still uses Bevy's resource removal internally. The follow-up release trace retained substantial `World::remove_resource_by_id` cost, so the change was reverted. A future fix needs a staged world-action queue or an interior owner without ECS resource moves.

# Idle equipment admission handoff — 2026-11-21

# World-FX sound owner reuse — 2026-11-29

Prediction before implementation. `WorldParticleState::advance` clones the
shared `WorldSounds` owner every advancing frame even when the owner still
points at the same `Arc<Mutex<SoundState>>`. Pointer equality can preserve the
existing owner and avoid the repeated reference-count traffic. The affected
cost should appear in `world_particle_state::advance` and
`particle_view::advance_view_effects`, with identical sound notifications,
owner lifetimes, active-effect counts, and retirement ordering. Expected gain
is 0.01–0.08 ms per frame. The candidate remains opt-in until a same-binary
control/candidate replay measures the exact scope and full-frame tails.

Prediction before implementation. `app::equipment_admission::advance` removed `PlayerActions`, `PlayerState`, and `DiscoveredDocuments` on every frame, including steady state with no queued admission, selection, potion, or retirement work. The new predicate returns before that handoff when both owners are idle. The affected cost should appear in Bevy resource removal and insertion, with no change to accepted equipment work or rendering. The current trace shows 882.50 ms/s in `World::remove_resource_by_id`, so idle frames should lose that repeated cost.

# Idle equipment callback publication — 2026-11-22

Prediction before implementation. `app::equipment_admission::publish_callbacks` removed `PlayerActions`, `PlayerState`, `DiscoveredDocuments`, and `Powers` on every frame to drain an equipment callback queue that is empty during ordinary walking. Exposing a read-only pending bit on the player should avoid all four resource moves on idle frames. The affected cost should be visible as fewer `World::remove_resource_by_id` samples, with no change to callback ordering or accepted equipment state.

# Runtime prototype retirement sweep — 2026-11-22

Prediction before implementation. `runtime_entities::advance` checked each prototype against the complete actor table, producing a prototype-count by actor-count scan every frame. A retained set of prototype keys referenced by actors changes this to one actor pass plus one prototype pass. Retirement eligibility and resource release stay identical. The affected CPU cost should appear inside the physics/runtime-entity update, with no extra per-frame allocation after the set reaches its level capacity.

# Idle runtime-entity handoff — 2026-11-22

Prediction before implementation. The runtime-entity system removed and reinserted its owner every frame even when no dependency task, prototype queue, placed startup plan, or rollback was pending. A read-only pending-work predicate should skip that handoff and the no-op placed startup calls during steady walking. Dynamic construction, placed admission, and rollback still enter the existing path whenever their queues or retirement conditions are present.

# Idle AI-world creation handoff — 2026-11-22

Prediction before implementation. `ai_world::creation::update` removed and reinserted its owner after the authored AI world had reached `ready`, even though its `advance` function immediately returned. Reusing the existing `startup_pending` condition should remove that steady-state resource move without changing creation, closure, or retry behavior.

# Idle entity-message pump — 2026-11-22

Prediction before implementation. `entity_messages::finish_accepted` removed the event registry and three receiver owners on every scheduled call, including the second call after the first pump had drained the queue. A read-only check of the existing event and inventory notification queues should skip both handoffs when no message can be delivered. Queued component, damage, power, and inventory messages still enter the existing pump unchanged.

# Idle animation-effect handoff — 2026-11-22

Prediction before implementation. The animation-effect capture and preparation chain removed its owner multiple times per frame after the authored revision was ready and the player had no animation-effect receipts. Reusing the existing readiness predicate plus a read-only receipt check should skip those resource moves in steady walking while preserving revision changes and accepted effect delivery.

# Idle world-model admission — 2026-11-22

Prediction before implementation. `world_models::advance_after_materials` removed its owner and ran the prototype cleanup sweep every frame, although the level’s entries were already published and no upload or retirement was pending. A read-only admission predicate should skip that handoff and prune call in steady state while retaining unpublished entries, upload completion, and prototype retirement work.

# Idle Dark Vision update — 2026-11-22

Prediction before implementation. `dark_vision::update` removed and reinserted the Dark Vision owner every frame while its authored state was `Stopped`, with no pending sound or diagnostic start. A stopped-state guard should remove that resource handoff while preserving pending start/stop transitions and the running effect update.

# Idle script-spawner handoff — 2026-11-22

Prediction before implementation. `script_spawner::update` removed and reinserted its owner every frame after the mailbox was idle and no accepted spawn remained. Reusing the existing pending-work predicate should skip that handoff while preserving mailbox completion and asynchronous definition admission.

# Idle melee contact handoff — 2026-11-22

Prediction before implementation. `melee::update` and its accepted-delivery drain removed the melee owner every frame after all queries, deliveries, FX tails, and entry admissions were settled. A read-only pending-work predicate should skip both handoffs in ordinary walking while preserving query resolution, contact FX, and retirement tails.

# Idle gameplay-FX preparation — 2026-11-22

Prediction before implementation. `fx_gameplay::prepare` removed its owner and walked every source entry each frame even when the immutable world-effect snapshot was unchanged and all entries were ready. A snapshot/readiness predicate should skip that work in steady state while retaining source changes, expired leases, and unfinished admissions.

# Idle throwable publication — 2026-11-22

Prediction before implementation. `weapon_throwing::publish` removed its owner every frame even when the player had no throwable effect receipts and no queued delivery or retirement. A read-only receipt/retirement check should skip that handoff while leaving the per-frame authored throw-source preparation unchanged.

# Idle grenade-cooking HUD — 2026-11-22

Prediction before implementation. The grenade-cooking HUD owner removed and reinserted itself every frame after its definition was initialized, no resource admission was requested, and no grenade was cooking. A read-only HUD/player-state check should skip that handoff while retaining first admission and active cooking updates.

# Flash UI timing flag lookup — 2026-11-22

Prediction before implementation. The Flash UI scope queried `DH2_DEBUG_PAUSE_TIMING` through the process environment for every rendered UI pass. A `OnceLock` preserves the same opt-in diagnostic behavior while removing repeated environment parsing and temporary option construction from the UI hot path. The affected cost should appear in `flash_ui::debug_timing::Scope` CPU samples.

# Wind trigger hull reuse — 2026-11-22

Prediction before implementation. `MachineryBody::update_wind_triggers` rebuilt nested transformed hull vectors for every wind body on every physics frame. Reusing a per-body buffer with the authored hull topology should remove those allocations and copies while leaving the trigger-touch geometry and enter/exit ordering unchanged. The affected cost should appear in `machinery_world::update_wind_triggers` samples and heap allocation samples.

# Wind trigger overlap cache — 2026-11-22

Prediction before implementation. Wind-trigger overlap recomputed convex distances for sleeping bodies whose pose and trigger activation state had not changed. Retaining the last body pose and a signature of the manager’s started/priority flags should skip unchanged overlap tests while invalidating on movement or trigger-state changes. The affected cost should appear in `trigger_volume::convex_distance` samples.

# Idle machinery solver — 2026-11-22

Prediction before implementation. `MachineryWorld::step` built solver velocities and constraint rows every physics frame even when no dynamic body was active. Returning before solver setup in that state should preserve motor/activation behavior because those callbacks run immediately before the step and active bodies still use the existing solver.

Validation. The matched release replay `collision-1792344424409.txt` improved
from 45.6 FPS with 22.055 ms p50 to 55.8 FPS with 17.912 ms p50. That earlier
comparison is superseded by the paired clean rebaseline below.

# Idle animation callback handoff — 2026-11-22

Prediction before implementation. `player_animation_events::update` removed and
reinserted its callback owner every frame after the player event queue and the
owner's staging and delivery queues were empty. A read-only pending check should
avoid that ECS resource handoff in steady walking while preserving callback
capture and delivery whenever a new animation event or retained delivery exists.
The affected CPU time should appear in `World::remove_resource_by_id` and the
animation callback update path, with no change to event ordering or retirement.

# Idle Flash movie poll handoff — 2026-11-22

Prediction before implementation. The world Flash-surface poll removed and
reinserted its movie owner on every frame even when the level had admitted no
movie generation. The existing entry count now gates that borrow. A worker
event can only be valid for an admitted entry, so the active-generation poll
and unload ordering are unchanged. The affected cost should appear in the
Flash movie poll and ECS resource removal samples on levels without movies,
with no change to active movie output.

# Idle player audio and FX admission checks — 2026-11-22

Prediction before implementation. The gameplay batch called player animation
audio, breath audio, and persistent player-FX admission through nested resource
scopes every frame after their revisions and reservations were ready. Existing
revision, readiness, and closed flags now bypass those scopes in the settled
state. New revisions, unfinished reservations, and retirement handoffs still
enter the original preparation path. The affected CPU time should appear in
the player action preparation and audio admission functions, with no change to
sound ownership or effect activation.

# Idle traversal-power service handoff — 2026-11-22

Prediction before implementation. `power_execution::before_frame` removed and
reinserted `ClockRuntime`, `EntityEvents`, and `PlayerActions` on every frame
even when Blink and Far Reach had no motion, release tail, or retirement work.
The new predicate distinguishes an admitted family from an active family. The
power-time and admission update still runs every frame, while traversal service
continues for active, released, or retiring owners. The affected CPU time should
appear in the power execution and ECS resource-removal samples without changing
aiming or traversal callbacks.

# Idle power post-frame handoff — 2026-11-22

Prediction before implementation. `power_execution::after_frame` removed and
reinserted `PlayerState`, `ClockRuntime`, and `EntityEvents` every frame even
when no power cast, traversal motion, windblast instance, Bend Time state,
potion result, or player damage event was pending. Existing runtime queues and
activity flags now gate that handoff. The normal power admission update and
damage queue remain active through their own paths, while every accepted cast,
tail, and callback still enters the original post-frame sequence. The affected
CPU time should appear in power execution and ECS resource-removal samples.

Validation. In the matched hidden debug replay, Update fell from 2.929 ms to
2.888 ms and PostUpdate from 20.528 ms to 20.355 ms. The measured FPS changed
from 40.6 to 40.9 with the same 20-second warmup and 25-second capture. The
change is retained as a scoped idle-handoff reduction, not as the explanation
for the remaining frame-time gap.

# Settled runtime animation scan — 2026-11-22

Prediction before implementation. The runtime animation update scanned every
running AnimBase and entered `sample()` even when its node was settled, clean,
and had no pending command. The update now skips exactly that no-op state,
matching `sample()`'s existing early return while retaining dirty poses,
pending commands, active clips, and sound-crossing delivery. The affected CPU
time should appear in `physics_scene::runtime_animation::update` and the
PostUpdate schedule, with unchanged animation output.

Validation. In the matched hidden debug replay, Physics fell from 1.331 ms to
0.774 ms and PostUpdate from 20.355 ms to 19.396 ms. FPS rose from 40.9 to
42.8 with the same 20-second warmup and 25-second capture. The reduction is in
the expected runtime-animation and PostUpdate paths.

# Idle delayed-entity function pump — 2026-11-22

Prediction before implementation. The delayed entity-function system entered a
clock lookup and mutable resource scope every PostUpdate frame even when its
FIFO was empty. The existing pending queue now gates that work, while every
scheduled activation, removal, retry, and damage callback still follows the
same clock and ordering path. The affected CPU time should appear in
`entity_functions::update` and PostUpdate, with no change to queued callbacks.

# Idle explosion resource pump — 2026-11-22

Prediction before implementation. The PreUpdate explosion pump entered its
mutable owner scope every frame even when no material task, retiring task, or
active effect ticket existed. The existing owner queues now gate that scope,
while every pending preparation and retirement still uses the same pump. The
affected CPU time should appear in `explosions::pump_effects` and the PreUpdate
schedule, with no change to contact or explosion effects.

# Idle contact-sound handoff — 2026-11-22

Prediction before implementation. The contact-sound owner entered a mutable
resource scope every frame to drain an empty message channel and recheck an
unchanged ground demand. The existing message, pending, dirty, and scope-count
state now gates that work. New contact messages and ground-source changes still
enter the same preparation and playback path. The affected CPU time should
appear in `audio::contacts::update` and the PostUpdate schedule, with no change
to contact sound ordering.

Validation. The combined delayed-entity, explosion-pump, and contact-sound
gates reduced the matched hidden debug replay from 19.396 ms to 19.167 ms in
PostUpdate and from 0.774 ms to 0.717 ms in the physics phase. FPS rose from
42.8 to 43.3 with the same warmup and measured interval. The small gain is
retained because each gate removes an idle owner handoff without changing a
queued callback path.

# Paired clean release rebaseline — 2026-11-22

The old 94.7 FPS artifact is invalid for comparison. It reported only
196/3901 diffuse images resident and 42/148782 visible objects, while the
matching clean runs resident 4113/4113 images and 44/148806 visible objects.
That run measured a lighter workload and has been removed.

The clean paired sequence used the same replay, 1920×1080 viewport, 40-second
warmup, and 25-second measurement. The `db5bf17b` control measured 45.8, 46.7,
and 47.3 FPS, with a 46.7 FPS median. The current candidate measured 61.1 and
62.4 FPS, with a 61.75 FPS median. Both candidates and controls reported the
same visible count and camera. The current candidate therefore outperforms the
clean control by about 32%, but the 94.7 FPS claim is discarded as an invalid
baseline. Future optimization decisions use paired clean runs.

# Rejected idle-handoff experiments — 2026-11-22

The entity-removal queue gate was reverted after the matched debug replay held
PostUpdate at 19.167→19.155 ms and fell from 43.3 to 43.2 FPS. The equipment
selection gate was reverted after Update stayed at 2.787→2.780 ms with no FPS
change. The ranged-preparation resource-scope refactor was reverted after
Update fell to 2.755 ms but PostUpdate rose to 19.376 ms and FPS fell from
43.3 to 42.9. None of these changes remains in the rewrite.

# Reuse FX-event start scratch — 2026-11-22

The preceding Havok body-index scratch variant was rejected. In the matched
hidden debug replay it produced 42.9 FPS versus 43.3 FPS for the retained
idle-pump build, with physics at 0.718 versus 0.717 ms and PostUpdate at
19.314 versus 19.167 ms. The body list was restored to its original lifetime.

The FX-event scratch variant was also rejected. The matched debug replay fell
to 42.7 FPS, with physics at 0.726 ms and PostUpdate at 19.454 ms versus the
retained 43.3 FPS, 0.717 ms, and 19.167 ms. The per-event temporary vector is
restored because the shared scratch changed the measured update path without a
scoped gain.

# Idle projectile update gate — rejected 2026-11-22

The producer-owned active flag variant was reverted after the matched hidden
debug replay fell to 38.8 FPS from the retained 43.3 FPS. Physics rose from
0.717 to 0.806 ms and PostUpdate from 19.167 to 21.185 ms. The original
per-frame projectile scan remains because this gate did not produce a reliable
scoped gain in the fixed view.

The hidden world-model visibility gate was also reverted after release
validation. The exact fixed-6 release replay measured 58.6 FPS, p50 16.988 ms,
and PostUpdate 13.885 ms versus 59.1 FPS, p50 16.987 ms, and PostUpdate
13.939 ms for the retained release. Both runs reported 44/148806 visible
objects. Its large debug-only scope reduction therefore does not justify a
release change.

# Texture request-order cache — rejected 2026-11-22

The proposed cache was rejected after the matched hidden debug replay. It
measured 42.3 FPS versus 43.3 FPS for the retained idle-pump build, with main
at 22.981 ms and PostUpdate at 19.488 ms. The request-order cache added no
reliable scoped gain, so the original per-frame sort remains.

# Texture request-order cache paired remeasurement — 2026-11-22

The earlier single-run rejection is being rechecked against fresh controls.
The paired controls measured 45.85 FPS median, `model_collect` 0.826 ms, and
PostUpdate 18.16 ms. This candidate reuses an eligible order only when its
current adjacent key ordering remains sorted, preserving exact slot order.

Paired validation rejected the cache. Controls measured 45.85 FPS median, with
PostUpdate at 18.16 ms. The two candidate runs measured 45.8 FPS median and
18.17 ms PostUpdate, with no affected-path improvement. The original sort is
restored.

# Reuse local-shadow caster scratch — 2026-11-22

Prediction before implementation. Local-light preparation allocated temporary
selection and sort-key vectors independently for the static and dynamic caster
buckets of every light. Reusing those two vectors within one light should lower
the sampled `collect_local_model_casters` allocation cost while preserving the
same culling and native tie-order sort. The returned per-bucket caster lists
remain independently owned.

Validation. The matched hidden debug replay rose from 43.3 to 44.2 FPS, with
PostUpdate falling from 19.167 to 18.731 ms and `model_collect` from 0.923 to
0.896 ms. `local_cpu` stayed within run noise at 0.230 versus 0.232 ms. The
change is retained because the affected collector and the enclosing schedule
both improved without changing the visible count or caster totals.

# Gate idle animation-effect ownership — 2026-11-22

Prediction before implementation. The animation-effect preparation and update
systems are exclusive World callbacks, but their own work predicate is false
after the player revision is admitted and the delivery queue is empty. Register
that predicate as the schedule condition so idle frames avoid the exclusive
handoff while revisions, worker completions, and accepted deliveries still run.

Validation. The matched hidden debug replay improved from 44.2 to 45.5 FPS.
Update fell from 2.732 to 2.549 ms and PostUpdate from 18.731 to 18.278 ms,
with the same 44/148806 visible count and camera. The gate is retained because
both affected schedules improved while pending animation-effect work remains
eligible to run.

# Gate idle FlashSurface callbacks — 2026-11-22

Prediction before implementation. FlashSurface update and finish are exclusive
World callbacks that return after polling an empty movie owner and an empty
scene surface set. A condition that admits either active scene surfaces or
pending movie entries should remove that idle handoff while preserving worker
completion polling and every active surface transition.

Validation. The matched hidden debug replay fell from 45.5 to 43.5 FPS, with
PostUpdate rising from 18.278 to 19.072 ms. The condition was reverted because
its world-level predicate cost and frame variance outweighed the idle callback
work it removed.

# Gate unchanged controller-feedback policy — 2026-11-22

Prediction before implementation. Controller-feedback preparation re-entered
an exclusive World scope every Update frame to recompute a policy that only
changes with controller selection, loading/pause state, or the rumble cvar.
Using that same state comparison as its run condition should remove the idle
scope while still registering a new scene listener and applying every policy
transition.

Validation. The matched hidden debug replay fell from 45.5 to 43.9 FPS, with
Update rising from 2.549 to 2.696 ms and PostUpdate from 18.278 to 18.884 ms.
The condition was reverted because its predicate did not offset the policy
owner's normal frame cost.

# Gate idle grenade-cooking updates — 2026-11-22

Prediction before implementation. Grenade-cooking update already computes a
safe work predicate for closed owners, active HUD playback, and an active fuse,
but the exclusive callback still entered the Update chain every frame. Using
that predicate as its schedule condition should remove the idle handoff while
preserving active fuse updates. Preparation remains unconditional because it
must notice weapon and scene changes while the HUD is resident.

Validation. The matched hidden debug replay regressed to 23.4 FPS, with Update
at 5.449 ms and PostUpdate at 31.932 ms versus 45.5 FPS, 2.549 ms, and 18.278
ms for the retained build. The schedule condition was reverted because it
introduced a severe runtime regression despite the internal predicate being
idle in the fixed view.

Paired remeasurement is being performed against the fresh current-source
control because the earlier run was collected under an uncontrolled host load.

Paired validation rejected the schedule condition. The fresh controls measured
45.85 FPS median, Update 2.531 ms, and PostUpdate 18.16 ms. Candidate runs
measured 45.75 FPS median, Update 2.534 ms, and PostUpdate 18.21 ms. The
single-run 23.4 FPS result was host variance, while the condition itself has no
measurable gain and is reverted.

# Hold loading until first-view textures are resident — 2026-11-22

Prediction before implementation. The existing initial-texture barrier only
waited for an empty worker queue. It could complete before the first visible
instance demand had been admitted, releasing gameplay while hundreds of
requested slots were still absent. Requiring a nonempty first-view demand and
resident state for every requested slot should move that work behind the
loading screen and remove the opening pier hitch without changing steady-state
streaming or texture formats.

The debug pier replay reached 4295/4295 resident textures and preserved the
same visible count. Its benchmark began after the longer admission phase, so
the release build must verify the user-visible loading boundary and steady
frame time separately.

# Gate settled player callback owners — 2026-11-22

Prediction before implementation. The player animation-event, gameplay-FX,
throwable-publication, and melee owners already return immediately when their
queues, revisions, tails, and dependency work are settled, but their exclusive
callbacks still enter the schedules every frame. Registering those existing
predicates should reduce the player-active Update/PostUpdate cost while keeping
all active callback and retirement paths eligible.

Validation. The paired player-active debug replay regressed from 50.1 to 37.5
FPS, with Update rising from 2.929 to 4.036 ms and PostUpdate from 16.002 to
21.456 ms. The four schedule conditions were reverted. Their predicates are
retained internally, but adding them at these chained boundaries changes the
measured schedule behavior and does not produce a safe optimization.

Release validation passed. The barrier held the loading screen until initial
view texture residency at 15.449 s and level resources at 24.254 s, with
4295/4295 diffuse textures resident when gameplay began. Steady pier replay
performance remained 47.5 FPS versus 47.6 FPS before the barrier. The opening
streaming hitch is now part of loading instead of gameplay.

# Runtime actor shadow admission precheck — 2026-11-22

Prediction before implementation. `world_models::collect_shadow_casters` was
resolving every admitted actor's materials and skin palette before applying
the same model-range gate used by the directional shadow collector. The live
model already owns its current bounds, so a source-correct caster precheck can
reject out-of-range actors before that per-surface work. The expected gain is
in `world_models::collect_shadow_casters` and directional shadow preparation,
with identical accepted caster records and draw counts.

Validation. Rejected. The candidate reduced directional draws from 1,445.6 to
1,429.1 per submission and fell from 33.9 to 33.0 FPS, so the bounds-only
precheck did not preserve the original actor admission path.

# World FX active-slot traversal — 2026-11-22

Prediction before implementation. The world FX owner reserved a fixed 1,024
instance slots and scanned the entire vector every frame, while `handles` was
already the authoritative set of allocated instances. Rebuilding a retained
sorted index list from those handles removes empty-slot visits without changing
the existing ascending slot order, start/retire callbacks, or pool ownership.
The expected gain is in `world_particle_state::advance` and the enclosing
PostUpdate schedule.

Validation. In the same debug executable, the legacy scan visited all 1,024
slots with 379--383 live handles, while the retained active-slot list visited
only those handles in the same ascending order. The direct scope fell from
1.2773 ms to 1.2551 ms, p50 frame time fell from 27.735 ms to 27.213 ms, and
the replay rose from 34.2 to 34.8 FPS. The active-slot change is retained.

# Texture-demand scratch reuse — 2026-11-23

Prediction before implementation. Static Tome visibility submitted texture
areas through a fresh maximum-area vector and flushed every diffuse-image slot
on each query. A level-scoped touched-slot scratch buffer with generation
stamps should remove that allocation, full-array flush, and touched-slot reset
while preserving maximum-area semantics, partial-prefix errors, visibility
ordering, and image residency counts.

Validation. The same diagnostics-on debug executable was replayed twice with
the same hidden EotW moving path. The legacy allocation control measured 18.2
FPS, p50 54.636 ms, visibility texture demands 0.616 ms, visible 6374/100172,
and diffuse residency 4295/4295. The generation-stamped candidate measured
18.5 FPS, p50 52.809 ms, visibility texture demands 0.612 ms, visible
6374/100172, and diffuse residency 4295/4295. The candidate is retained as a
small positive result. The debug target remains below 60 FPS, so no release
build or diagnostics-off acceptance run is authorized.

# Particle surface grouping scratch — rejected 2026-11-23

Prediction before implementation. Particle surface publication rebuilt a
borrowed-key hash map and per-key vectors every render preparation. Retained
interned source/material IDs and reusable index buckets were expected to
remove that allocation churn while preserving proxy order, duplicate-key
consumption, missing-proxy diagnostics, lighting indices, and draw counts.

Validation. The corrected candidate completed without the initial missing-bucket
panic, but the matched diagnostics-on replay regressed from 19.2 to 19.1 FPS.
P50 frame time rose from 51.521 ms to 51.923 ms and PostUpdate rose from
22.484 ms to 22.981 ms, with identical visibility and diffuse residency. The
candidate was reverted.

# Physics derived-motion lookup cache — rejected 2026-11-23

Prediction before implementation. The Scale phase repeatedly searched the two
motion timespaces for the same derived motion-property IDs. A per-physics-frame
property-to-timespace cache was expected to remove those repeated mapping
scans without cross-frame invalidation.

Validation. The same diagnostics-on debug executable measured 19.4 FPS with
the original lookup and 18.6 FPS with the cache. Physics-frame time rose from
4.165 ms to 4.893 ms and p50 frame time rose from 50.665 ms to 52.955 ms. The
hash-map lookup cost outweighed the saved scan, so the candidate was reverted.

# Precomputed placed-model viewport pixels — rejected 2026-11-23

Prediction before implementation. `query_placed_models` called the model-area
wrapper for every placed group, repeating the viewport product and wrapper
checks. Reusing the checked pixel count and calling the existing pixel-based
routine was expected to reduce the `visibility_placed_models` phase while
preserving eligibility, error ordering, accepted groups, and texture demands.

Validation. The same diagnostics-on debug executable measured 19.6 FPS with
the legacy path and 19.1 FPS with the precomputed path. The scoped phase fell
from 0.457 ms to 0.439 ms, but p50 frame time rose from 50.591 ms to 51.083 ms,
and directional shadow draw counts varied. The candidate was reverted because
the end-to-end replay regressed.

# Parallel model-draw scratch reuse — rejected 2026-11-22

The thread-local record/sort-key scratch candidate was reverted after its
moving replay failed before a benchmark result and emitted un-applied command
queue warnings. The original per-preparation vectors remain in use.

# Animated model rows and projectile delivery membership — retained 2026-11-23

Prediction before implementation. Reusing each model's transformed-row
buffer was expected to remove per-frame animated-model vector allocation, and a
per-frame projectile ID set was expected to replace repeated delivery-batch
membership scans. The changes were expected to preserve row contents, delivery
order, duplicate suppression, visibility, and resource counts.

Validation. Fresh diagnostics-on debug replays on the same EotW moving path
measured 48.2 FPS for the candidate and 46.1 FPS for the control. Candidate
main time was 19.059 ms versus 19.926 ms, PostUpdate was 17.109 ms versus
17.815 ms, model collection was 0.947 ms versus 1.018 ms, and physics was
1.789 ms versus 2.287 ms. Both runs reported 6374/100172 visible instances and
4295/4295 diffuse textures resident. The pair is retained, with the target
still below 60 FPS.

# Parallel decal receiver extraction — retained 2026-11-24

Prediction before implementation. `extract_receivers` built one receiver per
visible instance serially on the main thread inside ExtractSchedule (1.19 ms of
a 1.42 ms extract phase). Each receiver depends only on its own instance, so
building ordered chunks on the compute pool (non-ticking scope, parts sorted
by chunk index so receiver order is unchanged) was expected to cut the extract
phase toward 0.4 ms.

Validation. Three interleaved pairs on the EotW moving walk: extract fell from
1.429/1.449/1.450 ms to 0.880/0.965/0.976 ms, FPS from 57.3/54.3/53.8 to
59.1/57.4/57.7; visible counts 6374/100172 in every arm. The gain was half the
prediction: the ExtractSchedule timeline (now covered by
`DH2_DEBUG_SYSTEM_TIMELINE`) shows other extract systems running beside it
form the new long pole — `extract_resource<FlashWorldFrames>`,
`alpha_depth_pass::extract`, `extract_resource<ShadowSceneFrame>` and
`extract_render_asset<RenderMesh>`. Running the first chunk on the waiting
caller (`spawn_on_scope`) measured no further change (0.879/0.948/0.903 ms vs
0.923/0.870/0.871 ms) and was not kept.

# Render-thread drop of replaced extracted resources — rejected 2026-11-24

Prediction before implementation. A walk stack sample attributed about 1.4% of
main-thread samples to `extract_resource<FlashWorldFrames>` freeing the
previous movie draw list (Arc drop -> RtlFreeHeap -> ZwFreeVirtualMemory) and
0.4% to `ShadowSceneFrame` freeing its old layer list, both inside extraction.
Retiring the replaced value in the vendored `extract_resource` and dropping it
in `RenderSystems::Cleanup` was expected to cut the extract phase by
0.2-0.3 ms.

Validation. Three interleaved pairs: extract 0.841/0.974/0.955 ms vs control
0.893/0.927/0.910 ms; render_total rose 13.54-13.87 vs 12.68-13.72 ms. No gain,
so the patch was reverted. The sampled frees are rare long syscalls, not a
steady per-frame cost. The trace timeline's `extract_render_asset<RenderMesh>`
and `alpha_depth_pass::extract` durations had no samples in the non-trace
build and are trace overhead, not targets.

# Sparse world-shadow gather for local light sides — retained 2026-11-24

Prediction before implementation. Every uncached local light side rebuilt its
WORLD shadow plan each frame from a dense mask: a zeroed byte per visibility
record (100,172), then `gather_shadow_packets` walked every flagged object's
whole record range. The side's casters are already a short ID list. A walk
stack sample put 17 of 26 `publish_local_shadow_draws` samples in that
gather, so gathering from the IDs (owner object per record, built once; sort
by object then record; same packets, auxiliary values and errors; dense
fallback if object ranges overlap) was expected to save about 0.4 ms on the
PostUpdate tail.

Validation. A verification run compared sparse and dense gathers for every
side (about 6,000 gathers, 13 logged checks, 0 mismatches). Three interleaved
pairs: main 15.902/16.192/16.104 -> 14.589/14.951/14.981 ms, PostUpdate
14.012/14.264/14.196 -> 12.745/13.093/13.114 ms, FPS 58.8/57.7/58.0 ->
64.0/62.4/62.5; visible counts 6374/100172 in every arm. The gain is about
1.15 ms, roughly three times the prediction: about three uncached sides per
frame each allocated, zeroed, scanned and freed the 100 KB mask, and the
20 ms stack sampler undercounted those short calls. Cascade layers keep the
dense mask path, since their masks come dense from the Tome gather.

# Static local-light caster precomputation — retained 2026-11-24 (load time)

Prediction before implementation. `StaticLightCasterQueries::query_light`
(232e50) allocated a byte per WORLD record (100,172) per light and scanned it
once per face. A selected set with the same membership rule (ordinary
instances accumulate across faces, spatial-query instances take each face's
AABB result, record order by sorting) was expected to save 0.5-1 ms per light.

Validation. Against the dense copy on all 404 precomputed lights: 0 mismatches;
sparse 531.0 ms vs dense 558.9 ms in total. Only 28 ms (0.07 ms per light):
the mask was cheap, the Tome queries dominate. The lights were then queried
in parallel ordered chunks on the compute pool (applied in light order, so the
first reported error is unchanged); the load log now prints the total. Three
loads: 83.9/79.5/78.5 ms for 404 lights and 73,592 caster IDs, the same total
as the verified serial run (prediction 90-120 ms). Walk FPS unchanged.

# Zero-word skip in the dense cascade gather — rejected 2026-11-24

Skipping eight zero mask bytes per word test in
`gather_shadow_packets_with_auxiliary` was expected to shorten cascade layer 3's
preparation job (0.746 ms) by 0.1-0.2 ms. Job times were 0.325/0.170/0.323/0.745
ms against 0.348/0.184/0.343/0.746 ms: no change in the targeted layer, so it
was reverted.

# Per-cascade parallel shadow-mask publish — rejected 2026-11-24

Prediction before implementation. `prepare_parallel_shadow_cpu` publishes every
gather job's hits into the cascade masks and then applies parent suppression
serially (`gather_merge` 0.317 ms plus suppression). Each cascade mask gets an
independent sequence of writes, so one compute-pool task per cascade was
expected to save 0.25-0.35 ms of `parallel_cpu`.

Validation. Serial-versus-parallel comparison over about 1,200 frames: 0 mask
mismatches (4 cascades, 13,095 selected records). Three interleaved pairs:
parallel_cpu 2.027/1.977/1.918 -> 2.018/1.916/1.832 ms, main
14.521/14.779/14.743 -> 14.861/14.552/14.871 ms; merge plus suppression
0.269 ms. About 0.05 ms, a fifth of the prediction: every task still walks all
hits and their instance lists, and only the byte writes divide across
cascades. Reverted. (Implementation note: a scope task whose output type held
`&'static str` forced every captured borrow to `'static`; a reference-free
error enum compiled.)

# Parallel uncached local-side preparation — retained 2026-11-24

Prediction before implementation. `publish_local_shadow_draws` prepared each
unprepared side (about three per frame; WORLD plans, model and runtime-surface
casters) serially, and cloned every fresh side's instance list before dropping
it. Preparing the sides on the compute pool (texture-request slots, errors and
buffer staging applied in side order, as the serial walk interleaved them) and
moving the fresh lists was expected to cut `local_draws` by about 0.27 ms.

Validation. Serial recomputation of every parallel side for about 6,400 sides:
0 mismatches. Three interleaved pairs: local_draws 1.104/1.455/1.196 ->
0.857/1.022/0.817 ms (about 0.35 ms). Main was unchanged
(14.563/14.883/14.771 -> 14.348/14.974/15.057 ms): the cascade world draws
(`prepare_parallel_world_draws`) now end at about the same time, and
`publish_parallel_shadow_frame` waits for both. That path is the next target.

# Batch b33 — 2026-11-24

Built as one batch, each change judged by its own span over three interleaved
pairs (control b32 = 4c21dacb).

Cascade world builds inside the layer jobs — retained. Predicted 0.35 ms off
`world_draws`: the four layers were prepared in parallel and then built
serially (world_build 0.019/0.038/0.180/0.626 ms). Each job now builds its own
layer with privately staged buffer writes and a copy of its upload cache;
slots and errors are committed in layer order and every build is discarded if
a layer fails, so failed preparation still owns no transient buffers.
world_draws 2.089/2.121/2.060 -> 1.843/1.987/1.795 ms (about 0.22 ms, a third
short of the prediction; the serial remainder of the system is not yet
accounted for). Main unchanged (about 14.7 ms): the shadow publication is no
longer the main thread's binding path. Matched-view screenshots: 0 pixels
above 8 levels between control and candidate, as between two controls.

Debug-only `#[inline(always)]` on eight Tome helpers (e049ffb3, 03256323) —
reverted. They only made debug inline what release already inlines, so they
were not optimizations of the game. sphere_query_ms
0.795/0.653/0.771 -> 0.785/0.894/0.864. Build time unchanged (276 s, as the
4.5-4.8 min builds before), so they were not a compile-time cost either.

Local side layer/region lists are allocated at their final length (no
measurable change; removes per-frame regrowth).

# Barrier removal around the shadow chain (b35) — rejected 2026-11-24

Prediction before implementation. Light culling and the cascade world draws
started about 0.3 ms after `prepare_parallel_shadow_cpu` although neither
depends on it. Three changes were expected to let culling start right after
streaming (about 6.2 ms instead of 9.5 ms) and save 0.5-0.9 ms of main:
`sync_model_projections` as an ordinary system instead of an exclusive one,
`publish_shader_clocks` writing `AppExit` through a `MessageWriter` instead of
`Commands` and ignoring `publish_render_poses`' deferred commands, and
`cull_small_local_lights` ignoring streaming's deferred commands (it reads
light entities and SceneRenderQueue only).

Validation. Three interleaved pairs: main 14.745/14.431/15.136 ->
16.544/16.074/16.082 ms, FPS 63.2/64.6/61.7 -> 56.7/58.2/58.1. The timeline
shows culling and world draws starting even later (10.42 ms) after vegetation
wind and model draws: removing these sync points changed where Bevy's shared
automatic sync point sits, and a ready exclusive node still holds back every
later-registered ready system. Reverted. Future barrier work needs the
ApplyDeferred nodes in the timeline (they are not named there) and must test
each edge separately.

# Batch b36 — 2026-11-24

Two changes in one build, each judged by its own span over three interleaved
pairs (control b33 = 66d2e639).

Parallel texture-demand fold — retained. The fold keeps each image slot's
maximum projected area, which does not depend on visit order, so large valid
folds (all indices in range) run as four compute-pool chunks merged by the
same maximum rule; flush order stays sorted by slot, and an out-of-range index
keeps the serial fold and its partial-contribution error. Predicted
0.59 -> about 0.25 ms. Serial replay of about 3,600 folds: 0 mismatches.
visibility_texture_demands 0.597/0.583/0.582 -> 0.508/0.506/0.502 ms, main
14.833/14.350/14.760 -> 14.515/14.564/14.495 ms. A quarter of the prediction: a
frame folds only about 5,000 indices into about 1,300 slots, so chunk dispatch
and the merge cost most of what the split saves.

Interleaved cascade caster gather jobs — rejected. Giving each of the 8 jobs
every 8th aligned object pair instead of one contiguous range balanced the jobs
exactly, but each now took about 1.06 ms (contiguous: 0.31-0.90 ms) and
shadow_tome_gather rose 1.42/1.34/1.47 -> 1.79/1.81/1.86 ms: contiguous Tome
object ranges keep the traversal's memory locality. Reverted.

Matched-view screenshots: 0 pixels above 8 levels between control and
candidate, as between two controls.

# Batch b37 — 2026-11-24

Two-chunk texture-demand fold — retained. With four chunks the fold measured
0.502-0.508 ms; two chunks measured 0.471/0.478/0.489 ms against a control of
0.583/0.591/0.598 ms (no parallel fold), with main 14.578/14.992/14.871 ->
14.220/14.681/14.408 ms. At about 5,000 indices per frame, chunk dispatch and
the merge cost more than the third and fourth chunks save.

Repeated compound walks in contact manifolds — measured, not worth changing.
`TriggerAssets::contact_manifolds` walks shape B's compound tree once per leaf
of shape A. Counters over 695,000 walk pairs: 1.73 A leaves and 1.39 visited B
leaves per pair (190,092 pairs with more than one A leaf). Caching B's walk per
pair would remove very little; the physics frame's cost is the per-pair
narrow-phase work, not traversal repetition.

# Batch b38 — 2026-11-24

Physics entity owner check cached — retained. `PhysicsScene::entity_frame`
compared the physics entity's name (exact, then case-insensitive) and class
with its live identity on every call. Live names and classes are fixed for an
identity's generation, physics names are only cleared at retirement (which
resets the cache) and reused slots get a fresh entity, so each entity now
records the identity it verified (`verified`, an atomic so the shared scene
stays `Sync`) and compares only once. Predicted 0.1-0.3 ms off main through
`publish_poses`.

Presized decal receiver chunks — retained. Each `extract_receivers` chunk
collected its large `Receiver` values without capacity (22 sampled regrowth
hits). Predicted a few hundredths of a millisecond.

Validation, three interleaved pairs (control b37 = ec0282d0): extract
0.985/0.998/1.008 -> 0.804/0.840/0.827 ms (about 0.17 ms, well above the
prediction: every doubling copied the large receivers), main
15.456/15.225/15.734 -> 14.956/15.304/15.075 ms, PostUpdate
13.518/13.348/13.747 -> 13.074/13.382/13.165 ms; visible counts unchanged.

# Batch b39 — 2026-11-24

Balanced cascade caster gather — retained. 330c10's eight gatherCaster jobs
each take one contiguous aligned range; spatially clustered casters left them
at 0.31-0.90 ms. Eight workers (the waiting caller first) now pull 32 smaller
contiguous aligned ranges from a shared counter: each range keeps its memory
locality (interleaving pairs lost it, see b36) and the work balances. Hits
merge in range order and only set mask bytes. Predicted gather scope
0.94 -> about 0.7 ms. Measured workers 0.59-0.69 ms, gather scope 0.80 ms,
shadow_tome_gather 1.325/1.318/1.385 -> 1.174/1.156/1.184 ms: about 60% of the
predicted scope gain, since dispatch and the 0.31 ms serial merge remain.

Recycled published cascade masks — retained. Each frame copied every cascade
mask (about 4 x 100 KB) into the published frame and freed the previous
frame's copies. The previous frame's buffers are now swapped back into the
owner, which clears them before use. parallel_cpu 1.983/1.969/2.094 ->
1.738/1.730/1.766 ms in total for both changes (about 0.1 ms beyond the
gather's own gain, more than the few hundredths predicted).

Main 15.009/14.650/15.515 -> 14.362/14.555/14.787 ms, PostUpdate
13.133/12.788/13.593 -> 12.491/12.693/12.915 ms, visible counts unchanged.
Matched-view screenshots: 0 pixels above 8 levels between control and
candidate, as between two controls.

# Batch b40 — rejected 2026-11-24

Parallel dense world gather. Cascade layer plans scan every flagged object's
record range against the layer mask (about half of layer 3's 0.75 ms plan).
Splitting the object loop into four compute-pool ranges, concatenated in object
order with the same packed-count checks, was expected to cut layer 3 to about
0.5 ms and world_draws by about 0.2 ms. The split matched the single walk
(0 mismatches over about 2,500 gathers), but world_draws measured
2.089/2.087/1.926 -> 2.190/1.950/2.016 ms and layer 3's job rose to 1.016 ms:
each layer job already runs beside the other three, so the nested split only
added dispatch and contention (the sampled masks also selected few records).

One-time BWM matrix finiteness instead of the per-ID check in the layer plans:
real but proportional to the gathered IDs (78 in the sampled frame), with no
measurable effect in the same pairs. Both reverted.

Device removal. A 10 s screenshot run of the candidate lost the D3D12 device
(0x887A0005 during command signature creation, then a get_mapped_range
validation panic) while pipelines were still being prepared. The candidate's
changes were CPU-only and verified identical; an earlier unrelated candidate
(deferred shadow buffers) hit the same removal once and a validation run showed
no cause there. Recorded as an intermittent startup device loss to investigate
separately (GetDeviceRemovedReason / DRED capture during pipeline preparation).

# Batch b41 — 2026-11-24 (measured on a loaded machine)

Both pair sets for this batch ran while other work loaded the machine (control
arms at 12-17 FPS and 47-54 FPS instead of the usual 61-65), so main-thread and
frame numbers are not usable; only the spans of the changed code are compared.

Caster gather merge overlapped with the workers — retained. Each worker remaps
its own ranges' hits to physical cascade bits and sends them to the waiting
caller, which publishes them into the masks while the other workers still
gather (publication only sets mask bytes, so arrival order does not change the
masks); gather and publication results are then taken in range order for the
cache and for the first error. The serial merge after the scope fell from
0.305 ms to 0.001 ms; shadow_tome_gather 1.450/1.205/1.479 and
2.063/1.303/1.509 ms (controls) vs 1.088/1.099/1.130 and 1.148/1.305/1.271 ms,
lower in five of six pairs. Matched-view screenshots: 0 pixels above 8 levels
(13 pixels differing at all between control and candidate in one pair).

Per-job scratch for local light model collection — reverted: local_cpu was
higher in four of six pairs (0.606/0.629/0.635 and 0.629/0.549/0.708 ms vs
0.554/0.510/0.581 and 0.810/0.506/0.539 ms) with no evidence of a gain.

# The benchmark walk now walks, and uses every owned weapon and power — 2026-11-24

Finding. `analysis/optimization_run_dust.ps1` set `DH2_REPLAY_F8` (the captured
original F8 camera) for every run, and setup creates no player under that
replay, so `debug_free_fly` stayed set and `update_player` returned before the
benchmark walk. With `-BenchmarkWalk` the camera path is also disabled, so
every "EotW walk" measurement recorded above was a fixed view at the captured
original camera (hence the constant visible=6374/100172). Those pairs remain
valid comparisons of that view; they did not measure player movement or
gameplay.

Change. The (local) wrapper now sets the F8 replay only for runs without
`-BenchmarkWalk`. `DebugBenchmarkWalk` gained `DebugEquipmentCycle`: while
walking, the player selects each owned inventory-wheel shortcut through its
shortcut action (25-34, 37-40), uses it (action 20, held 0.4 s), strikes once
(action 19) and moves to the next owned shortcut every few seconds, through the
same input queue as bound keys. On eotw_p_lowchaos this cycles the crossbow
(four bolt types), the pistol (two ammunition types), the grenade until spent,
the heart and blink.

First walk with equipment (40 s run, machine possibly shared with another
session's runs): 24.9 FPS, visible 4326/100172 and changing with the view,
main 37.444 ms, PostUpdate 33.809 ms, physics_frame 8.570 ms, render_total
10.962 ms, extract 0.668 ms. A clean baseline replaces this before further
comparisons; physics is now the largest single phase.

# Batch b43 — first real-walk batch, retained 2026-11-24

Profile of the real walk (player walking, every owned weapon and power in use):
`usable_effects::publish` 139 sampled hits, 75 in its own loop and 45 in
`memchr`. Its active-entry filter formatted every wanted owner's key
(`format!`) once per (active entry, wanted owner) pair and reran whenever the
transform revision changed, which is every frame while attached effects move.
Keys are now formatted once per frame and matched by (key, revision) in a set;
the per-owner presence check uses a set of the filtered entries (distinct owners
have distinct keys, so entries added in the loop cannot match another owner).
The audio mix's `bus_chain`, walked several times per playing voice per frame,
allocated and filled a visited set only to detect cycles; a chain longer than
the bus table detects the same cycle with the same error.

Validation, three interleaved 40 s real-walk pairs on a quiet machine (control
b42 = b0e234ee): FPS 40.0/36.8/38.1 -> 39.7/43.2/43.4, main
23.003/25.056/23.986 -> 23.363/21.316/21.074 ms, PostUpdate
20.006/21.887/20.926 -> 20.194/18.238/18.093 ms. Pairs 2 and 3 ended on matching
views (visible 358/360 and 354/360) and gained 2.9-3.7 ms; pair 1's candidate
ended on another view (visible 4849 vs 357): weapon and power use makes the
walk's end state diverge between runs, so real-walk pairs must report the
visible count and be read per matching pair.

# Batch b44 — rejected 2026-11-24

`usable_effects::publish` still matched each entry's placement by formatting
every entity placement's key per entry (`entity_placements.iter().find`); a
key map built once per frame gives the same single match. `bus_chain` started
its vector empty; capacity 8 avoids regrowth. Three real-walk pairs (control
b43 = a9fc4de4), pairs 1 and 3 on matching views (visible 4792/4746 and
4907/4895): main 21.818 -> 20.691 and 21.439 -> 20.378 ms, but physics_frame
fell by the same amount (4.262 -> 3.077, 4.076 -> 3.058 ms) although neither
change touches physics. Main minus physics: 17.556 -> 17.614 and
17.363 -> 17.320 ms, i.e. no measurable gain. Reverted.

Measurement note: on the real walk, physics varies by about 1 ms between runs
with the same view (weapon and power outcomes differ), so comparisons of
non-physics changes use main minus physics_frame on matching-view pairs.

# Deterministic benchmark walk — 2026-11-24

Why runs diverged. The game clock steps by real elapsed frame time (the
original's default variable step), and physics, projectiles, the walk and the
equipment cycle all advance by it, so each run integrated a different step
sequence and weapon/power outcomes diverged (18-30 equipment uses, different
final views). Walk runs now use the original's fixed step: `g_gameFixedDt "1"`
(ClockControls::force_fixed_step, every frame advances DEFAULT_STEP = 1/30 s).
It is not a retail cvar (flags 0x9), so like the original only a developer
build accepts it: the (local) benchmark wrapper writes a copy of the host config
with it and sets `DH2_DEBUG_DEVELOPER=1` (no other non-retail cvar is set by the
default or host configs). `DH2_BENCHMARK_FRAMES=<warmup>,<measured>` (wrapper
default 240,900 for walks) counts the windows in frames, so every run simulates
the same gameplay, and the walk and equipment cycle start when rendering is
complete (`BenchmarkRunning`), not after a load of varying length.

Check: two runs of one build traced the player's step, game time and feet for
the first 400 walk frames with no difference; both made 23 equipment uses and
ended 0.36 m apart (visible 4084 vs 4166, physics 3.990 vs 3.867 ms). A smaller
divergence later in the run remains (projectile/physics order is the next
suspect).

# Reservation dependencies bucketed once per frame — retained 2026-11-24

`usable_effects::publish` reruns its reservation readiness every frame (the
transform revision changes while attached effects move). For each reservation
group it rescanned every ready source twice (`dependencies().count()` and
`.all(...)`), so the loop was groups x ready sources per frame. One pass now
buckets the ready sources by reservation group; each group checks the same
dependencies (count and readiness; `source_prepared` only reads, so order is
irrelevant). First measurement on the deterministic walk (fixed step, 240+900
frames), three interleaved pairs, control b46c = 9f980123: main
23.472/23.719/23.630 -> 20.488/20.948/20.925 ms, PostUpdate
20.346/20.566/20.508 -> 17.375/17.842/17.765 ms, FPS 39.1/38.7/39.0 ->
44.2/43.6/43.6, physics_frame unchanged (3.757/3.749/3.765 vs
3.690/3.771/3.726), 23 equipment uses in every run; pair 2 ended on the same
view (visible 4166 both).

# Entity bounds name index — retained 2026-11-24 (span gain, frame bound elsewhere)

The Heart's per-frame update asks `world_models::entity_bounds` for many
entities; each call scanned every render placement and every model source with
case-insensitive name compares (15 self samples in the walk profile). A
lower-case name index of placements -> model source indices, rebuilt only when
either table's storage or length changes, finds the same sources (results are
min/max merges, order independent; a name with placements but no source still
yields None; the no-sources error path is unchanged). Deterministic walk, three
pairs (control b46 = 1c28ae84): update_schedule 2.636/2.571/2.571 ->
2.123/2.123/2.153 ms in every pair, but main 20.948/20.585/20.736 ->
20.853/20.527/20.970 ms because post_update_schedule rose by the same amount
(17.754/17.471/17.609 -> 18.166/17.840/18.251 ms): PostUpdate's critical path
waits on something Update does not gate. Kept as a measured CPU reduction;
finding that wait is the next step.

# Lease mesh-ownership set in runtime material coordination — rejected 2026-11-24

On the real walk `runtime_materials::coordinate` runs on 13-57% of frames at up
to 2.6 ms (timeline), rebuilding lease ownership when the effect roster
changes. Checking each consumer against a per-lease (source, path) set instead
of scanning the lease's mesh list measured no change in three deterministic-walk
pairs (control b47 = 67a2433d): main 20.849/20.574/20.542 ->
20.931/20.748/20.401 ms, p95 35.2/35.5/36.3 -> 35.9/35.8/35.4 ms, p99
61.5/62.7/60.0 -> 61.2/60.0/59.7 ms. Reverted; the scan is not the cost of the
active frames. The walk's frame-time tail (p99 about 60 ms, max 73-89 ms against
a 21 ms median) is the larger open target.

# Slow-frame report and the Blink spike — 2026-11-24

The benchmark now keeps every measured frame over 40 ms with its six largest
CPU phases in memory and prints them after the window
(`BENCHMARK_SLOW_FRAME`). On the deterministic walk (b49) the 39 slow frames
fall in two bursts of about 16 frames (measured frames 235-250 and 575-590)
plus a few isolated render-bound frames. Both bursts land on the equipment
cycle's Blink shortcuts (slots 5 and 13): physics_frame rises from about 3.7 ms
to 22-27 ms for the whole burst and main_tome_jobs reaches 16-20 ms on its first
frames. In the walk profile, physics time is contact generation:
pre_collide -> contact_manifolds -> contact_geometry::visit/generate and the
pair-distance solver. Next: count broadphase pairs and manifolds per frame
through a Blink burst to find which bodies the travel adds.

Blink spike, continued. A per-frame census showed each Blink raising active
bodies from about 190 to about 660 and broadphase pairs from about 400 to
4,000-6,800 for about 16 frames. Probes ruled out `wake_overlaps` (no call woke
more than 50 bodies), `BodyActivationController::set` (one activation in the
whole run) and bulk body additions after loading (none). Post-load activations
come from the physics step itself and from `PickableComponent`'s
`PhysicsScene::motor_lod` (constraint.rs), which switches joint-motor driven
bodies between near and far modes. Blink's travel sweeps the player across the
level, so many pickables cross the LOD threshold at once. Next: check the
original's pickable motor LOD rule (distance, player vs camera, hysteresis or
per-frame budget) in the decompilation before changing anything.

Blink spike, conclusion. The motor near/far switch (`machinery/rigid_motors.rs`)
is far only when both endpoints' entity LOD level exceeds 5, from
`gameplay::entity_lod`, the port of the original arkEntityLodManager
(14064cd50 tick, 14064c1a0 render-entity level from view distance and the main
view pass's visibility bits, 14064c820/14064cd70 warm-up queue; level 6+ is "not
simulated nearby"). Blink's camera jump therefore makes many motor endpoints
near at once in the original too; the burst is real game work, not an
activation defect. The remaining lever is the cost of that simulation: contact
generation (pre_collide -> contact_manifolds -> contact_geometry visit/generate
and the pair-distance solver), which also dominates steady-frame physics.

# Material-source memo in contact generation — rejected 2026-11-24

Every compound child of a contact pair resolved its shape tag through a
per-body `HashMap` lookup in `MaterialSources::mapped`; a one-entry
(body, source) memo in `MaterialSourceView` gave the same results. Three
deterministic-walk pairs (control b49 = 9bbf58ba): physics_frame
3.791/3.794/3.757 -> 3.743/3.758/3.742 ms, main 20.660/20.627/20.446 ->
20.486/20.640/20.568 ms, p99 62.2/61.2/58.6 -> 61.7/60.8/61.7 ms: within noise.
Reverted; the contact cost is the geometry work, not the material lookup.

# Audio reap off the chain flush — rejected 2026-11-24

`reap_retiring_objects` reads only resources and `play_events` queues only
voice spawns and the exit message, so the chain's command flush between them
is not needed for correctness. Running the reap with
`after_ignore_deferred(play_events)` removes that flush. Three
deterministic-walk pairs (control b49): main 20.463/20.726/20.254 ->
20.577/20.813/20.818 ms, post_update_schedule 17.797/18.092/17.612 ->
17.881/18.113/18.103 ms, p99 58.6/63.2/59.9 -> 61.1/62.7/59.6 ms: no gain.
Reverted. Vegetation wind's late start (about 14.9 ms against its last
dependency `publish_shader_clocks` near 10.7 ms) is not caused by this flush.

# Shader-clock edges without command flushes — rejected 2026-11-24

In the trace timeline `publish_shader_clocks` becomes ready near 10.7 ms but
starts at 14.35 ms, right after `play_events`: Bevy shares auto sync points by
graph depth, so its predecessor flush is the audio chain's flush after
`play_events`. Its own and its predecessors' commands only write the error
`AppExit`, so the edges were switched to `after/before_ignore_deferred`. Three
deterministic-walk pairs (control b49): main 20.704/20.526/20.380 ->
20.706/20.493/20.298 ms, post_update_schedule 18.032/17.881/17.726 ->
18.025/17.823/17.670 ms: no gain. Reverted. PostUpdate ends with the audio
chain (`update_playing_volume` 0.8-3.9 ms, `play_events`, reap), which is the
critical path; the wind and shadow tail finish in its shadow.

# Audio output lock off the per-frame main path — retained 2026-11-24

New CPU phases `audio_volume_update` and `audio_mix_update` showed
`update_playing_volume` at 4.0 ms per walk frame (max 16-19 ms, 8-12 ms in most
slow frames), 1.7 ms of it in `Engine::update` waiting for the shared output
mutex, which the output callback holds while it mixes a 1024-frame block.
`Engine` now evaluates the bus settings (output base dB, effect bypass) without
the lock and locks only to publish a change, and `update_action_pause` skips
the lock while no delayed action is pending (an atomic upper bound of
`pending_actions.len()`, exact after every push). Writes of identical values
are the only work skipped, so the output is unchanged.
Expected: about 1.6 ms off `audio_volume_update` on the main thread. With only
the bus half (b54) the wait moved to `update_action_pause` (3.99/3.83/4.20 ms).
Both halves, three deterministic-walk pairs (control b53, same phases):
audio_volume_update 3.900/3.998/3.998 -> 2.509/2.478/2.432 ms (max 16.3/15.8/17.6
-> 9.0/8.6/9.2), audio_mix_update 1.62 -> 0.02 ms, main 20.708/21.093/21.057 ->
20.505/20.023/19.903 ms, fps 43.6/43.1/43.0 -> 43.3/44.3/44.3. The remaining
2.5 ms is the per-voice `Playing::update` pass.

# Open: per-voice `Playing::update` (2.5 ms main-thread phase) — 2026-11-24

After the output-lock fix `audio_volume_update` is 2.5 ms per walk frame.
A 15 s stack sample of the measured walk (10 ms interval) puts only about 65
samples inside `Playing::update` across all workers, mostly RTPC evaluation
(`Mixer::rtpc_contribution` under `voice_routing_inner`,
`volume_db_with_parameters` and `source_property_with_parameters`), plus a
per-frame `Scene::parameters` Vec and route `Arc<Vec>` allocation; the main
thread spends about a third of its samples there waiting on the condvar for
the per-voice tasks. Candidates, not yet measured: evaluate volume, filters and
pitch (including the full authored pitch-range validation) only when the
voice's global and object RTPC inputs changed, as the static-music cache
already does; reuse the routes vector. Expected gain at most about 1 ms of the
phase, since the wall time is set by task scheduling as much as by the work.

# Parameter-only voice properties evaluated on change — retained 2026-11-24

Container transition times, source LPF/HPF and pitch (with the full authored
pitch-range validation) depend only on the mixer's global game parameters and
the voice's object parameters. Global parameters change only when console
settings are applied, so `Mixer::parameter_generation` (fresh per mixer and per
settings application) plus the object parameter bits key a per-voice cache, and
`Playing::update` skips those evaluations while the key is unchanged. Volume
and routing still run every frame: they read the live ducking state, and
folding the ducked routing into the base one would reorder float sums.
Expected: up to about 1.2 ms of the 2.5 ms phase (upper bound; volume and
routing were the larger share of the sampled RTPC work). Three
deterministic-walk pairs (control b55): audio_volume_update 2.480/2.494/2.466 ->
2.011/1.933/2.016 ms; main 20.307/19.575/20.181 -> 20.251/19.781/19.963 ms
(within noise; control pair 2 ran at 41.9 fps).

# Shader-clock edges without command flushes — retained on retest 2026-11-25

Retested after the two audio fixes shortened `update_playing_volume` from
4.0 to 2.0 ms (the earlier rejection above was measured while the audio chain
alone set the end of PostUpdate). Same change: `publish_shader_clocks` edges use
`after/before_ignore_deferred`, so the clocks no longer wait for the shared sync
point after `play_events`. Expected: up to about 1 ms of main (clocks ready near
12 ms instead of 14 ms; the shadow draws still also wait for
`prepare_parallel_shadow_cpu`). Three deterministic-walk pairs (control b56 =
7a0dafb8): main 20.152/20.131/20.018 -> 19.883/19.857/19.696 ms,
post_update_schedule 17.388/17.383/17.283 -> 17.169/17.092/16.973 ms, p50
20.82/20.66/20.70 -> 20.60/20.54/20.18 ms, fps 43.8/43.8/44.1 ->
44.1/44.3/44.8. Kept.

# Batched audio retirement check in the reap — rejected 2026-11-25

The trace (w3t, head 880ed375) shows `cull_small_local_lights` and
`prepare_parallel_world_draws` starting about 2 ms after their last listed
dependency: both follow the explicit `ApplyDeferred` after
`fx_lights::publish`, an exclusive node that waits until no system runs, and
`reap_retiring_objects` (0.4-0.7 ms, locking the output mutex once per
submitted retirement) is what runs then. Running the non-audio checks first
and answering the remaining candidates under one output lock per frame
measured within noise in three deterministic-walk pairs (control b57):
main 19.298/18.977/19.057 -> 18.993/18.859/19.062 ms, post_update_schedule
16.646/16.409/16.485 -> 16.400/16.266/16.462 ms. Reverted. Both arms ran about
0.7 ms faster than the b57 round: compare only within a round. The fx-lights
sync position is the remaining lead: it needs either fewer long systems
overlapping it or the cull and world draws not waiting for it.

# Reap off the audio chain flush plus batched retirement check — rejected 2026-11-25

Both reap changes together (reap `after_ignore_deferred(play_events)` and one
output lock per frame for the retirement check), now that the shader clocks no
longer share the post-`play_events` sync point. Three deterministic-walk pairs
(control b57): main 19.075/19.027/18.868 -> 18.771/18.933/18.977 ms,
post_update_schedule 16.481/16.441/16.291 -> 16.133/16.273/16.370 ms: within
noise. Reverted. The reap is not what holds the fx-lights `ApplyDeferred`;
other systems overlap it as well.

# Walk CPU profile after the audio and clock fixes — 2026-11-25

15 s stack sample of the measured walk (head fc63f0ac, 5 ms interval, 541
rounds). Busy samples by owner: the audio output thread (`Decoder::next` ->
`Playback::frame`/`Runtime::frame`, resampler per sample) about 250, Tome render
jobs about 155 (worker threads, partly stolen inside the physics wait), physics
`advance_physics_frame` about 105 of which `pre_collide` -> `contact_manifolds`
about 80 (spread over pair distance, compressed-mesh swept visits and
penetration solving; most frames are inlined and unsymbolized), wgpu command
encoding about 95 (render thread). Leads: (1) the output thread mixes its whole
1024-frame block under the shared mutex that the main thread's `play_events`
and pause pass also need; mixing outside the lock, or a cheaper per-sample
path, would cut both its core time and the remaining lock waits; (2) contact
generation needs per-pair counts before any change, since the work is spread
thinly across a faithful geometry port.

# Physics capture read-lock batching — rejected 2026-11-25

Prediction before implementation. Capturing all body velocities under one
retained physics-world read lock was expected to reduce repeated lock and
storage lookups during the real all-owned-equipment walking workload while
preserving body order, factors, callbacks, and retry behavior.

Validation. Fresh diagnostics-on 1920x1080 moving-player replays measured
50.9 FPS for both candidate and control. Candidate physics time was 3.183 ms
versus 2.807 ms, and PostUpdate was 14.752 ms versus 14.588 ms. Visibility and
diffuse residency remained equal. The candidate was reverted.

# Audio mixer generation gate — rejected 2026-11-25

Prediction before implementation. Skipping the shared engine mixer submission
when the existing settings generation was unchanged was expected to reduce the
1.937 ms audio-volume phase while preserving per-voice spatial updates.

Validation. The all-owned diagnostics-on walking candidate measured 46.7 FPS
and 2.039 ms audio-volume time, compared with the prior 50.7 FPS baseline and
1.942 ms audio-volume time. The candidate was reverted.
## Vegetation wind word-buffer retention (candidate, 2026-11-26)

`update_vegetation_wind` rebuilt and freed a roughly 189k-instance word vector every advancing frame before upload. The candidate retains the vector and passes a borrowed slice to the existing `ShaderBuffer` serializer, preserving exact bytes and buffer size. Prediction: vegetation wind CPU allocation cost -20% to -50%, PostUpdate -0.2 to -0.5 ms, full moving FPS +1 to +4%. Verify with the all-ammo diagnostics-on moving benchmark and identical shader-buffer, visibility, diffuse-residency and shadow counts.
## 2026-11-26 all-ammo moving benchmark candidate batch

The diagnostics-on moving workload now cycles the complete authored loadout, including regular, tranquilizer, flashbang, incendiary, and burning-venom bolts plus regular and explosive bullets. The batched audio parameter storage, audio voice update batching, vegetation-word reuse, and shadow-query key reuse were measured together against the fresh all-ammo control. The candidate reached 57.8 FPS versus 52.6 FPS, with the same 12 equipment markers and stable 100172 visibility capacity and 4417 diffuse-resource capacity. The candidate's measured CPU rows were lower for `post_update_schedule` (13.555 ms versus 15.209 ms), `physics_frame` (2.854 ms versus 4.463 ms), `backend` (9.294 ms versus 9.546 ms), and `audio_volume_update` (2.106 ms versus 2.128 ms). The shadow gather row remained effectively unchanged at 0.587 ms versus 0.588 ms, so the shadow-key change is retained for allocation reduction but is not credited with a timing gain.

A paired debug run of the timer and collision-reference batch kept the prior changes and all-ammo loadout in both arms. The control reached 55.3 FPS and the candidate reached 58.1 FPS. The candidate reduced `physics_frame` from 3.771 ms to 2.742 ms and `post_update_schedule` from 14.510 ms to 13.388 ms, with all 12 equipment markers present. The control and candidate were separate runs on the same route, so the FPS result is accepted as a positive paired signal while the next batch will use the same protocol.

An audio frozen-state generation cache was tested after that batch and reverted. Its `audio_volume_update` row was 2.128 ms, above the retained candidate's 2.092 ms, so the extra generation bookkeeping did not pay for itself.

## Blink aim query batch — prediction before implementation 2026-11-26

The moving benchmark does exercise Blink. Its authored loadout cycle reaches
`models/powers/blink/blink.inventoryitem`, and the `USE` hold keeps the normal
aiming path active before the strike event. The current Blink path rebuilds the
20 posture `ShapeInfo` values for every aim, and `blink_breakable` linearly
rescans the retained native hit buffer to recover the same hit metadata that was
already available at conversion time.

Prediction. Reusing the immutable posture projection should remove the per-aim
settings walk and allocation-free array construction. Carrying the hit's
material and user-data fields through the typed Blink hit should remove the
linear hit-buffer search while preserving the original body/key/material
resolution. The affected `Runtime::aim` and `Blink::aim` code should show a
small but repeatable reduction in the exact Blink aim interval and in
`physics_frame` during the all-owned moving workload. No target, breakable
admission, collision result, or FX publication may change. The batch is tested
with independent runtime switches so control and candidate share one build.

## Complete-loadout admission correction — prediction before implementation 2026-11-27

The current benchmark admitted only the ten non-zero entries in the initial
session inventory, while the validated all-ammo workload also admitted the
authored spyglass and Blink records. Prediction: acquiring those two existing
declarations through the normal inventory source owner only in benchmark mode
will produce twelve markers and exercise Blink during the moving run without
changing ordinary gameplay, resource ownership, or per-frame cost outside
`DH2_BENCHMARK_WALK`. The longer
45-second pair is expected to reach a stable measured interval after equipment
shader/readiness settling; no FPS or subsystem result before that interval is
valid. Each switch is now measured in its own arm against the all-off control,
never combined with another candidate. `BENCHMARK_SLOW_FRAME` remains the
primary target, while the per-call Blink rows are only attribution for frames
that reach the Blink entry.

## Inventory admission boundary probe — prediction before implementation 2026-11-27

Prediction: logging `prepare_level` entry and its inventory decision will show
whether the worker receives the same `needs_initial_inventory` request that
the loading-screen owner reports. The one-time diagnostic should not affect
frame timing. If the worker receives the request, its output must identify why
the authored spyglass and Blink declarations are absent. If it does not, the
repair belongs at the loading-to-worker handoff rather than in the benchmark's
per-frame equipment cycle.
## Debug-only one-switch optimization sweep — predictions before implementation 2026-11-27

This batch is prepared for the corrected diagnostics-on moving workload. Every
candidate keeps its existing output-preserving fallback and is tested alone
against one all-off control from the same debug executable.

1. `DH2_OPT_VISIBILITY_TEXTURE_FAST_PATH` should reduce
   `PreparedTextureDemands::submit_with_scratch` CPU time by removing repeated
   bounds and error checks on clean tables. Disabling it must preserve demand
   counts and diffuse residency.
2. `DH2_OPT_VISIBILITY_BOOL_WORDS` should reduce the two visible-model boolean
   reductions in `stream_visible_models`. The affected count rows should fall
   without changing visible-model totals.
3. `DH2_OPT_WORLD_MODEL_BOUNDS_INDEX` should reduce
   `world_models::entity_bounds_from_parts` by replacing repeated name scans
   with the prepared index. Bounds and Heart interaction output must match.
4. `DH2_OPT_FX_RESERVATION_BUCKETS` should reduce
   `usable_effects::publish` reservation readiness work when no source changes.
   Reservation admission and effect ordering must remain identical.
5. `DH2_OPT_FX_ACTIVE_SLOT_CACHE` should reduce
   `world_particle_state::advance` sorting when FX handles are unchanged. FX
   update order and active-instance counts must remain identical.
6. `DH2_OPT_ANIMATED_RENDER_ROWS` should reduce
   `equipment_attachment::Models::update` allocations by reusing transformed
   joint rows. Published joint count and skin output must match.
7. `DH2_OPT_PROJECTILE_MEMBERSHIP` should reduce projectile delivery scans by
   using the per-frame membership set. Projectile order, retirement, and hit
   results must remain identical.
8. `DH2_OPT_SHADOW_GATHER_CACHE` should reduce repeated caster gather setup
   when camera and source revisions are unchanged. Shadow caster and mask
   counts must remain identical.
9. `DH2_OPT_AUDIO_PARAMETER_CACHE` should reduce parameter-only voice work in
   `Playing::update` when mixer and object inputs are unchanged. Volume,
   routing, pitch, and voice lifetime output must remain identical.
10. `DH2_OPT_WORLD_TRANSFORM_SKIP` should reduce rigid transform writes when an
    authored frame is unchanged. The transform and visibility output must remain
    identical.
11. `DH2_OPT_FX_TIMER_SCRATCH` should reduce recurring allocation churn in
    `WorldParticleState::advance` when action timers are present. Timer order,
    graph admission, and retirement output must remain identical.

The previous moving-run artifacts are not accepted for this sweep. They had
only ten equipment markers and no validated complete-loadout summary, while
the script also contained six dead switch labels. Those runs can describe
history, but they cannot decide a current optimization. The corrected run
requires at least the twelve entries present in the all-ammo evidence,
1920x1080 input, a frame summary, and no `BENCHMARK INVALID` marker.

Measurement prediction. Adding a maximum duration to each system and schedule
row should expose the same worst-frame spikes as `BENCHMARK_SLOW_FRAME`, while
the existing mean remains unchanged. It must add no gameplay work when the
system timeline is disabled.

## Static voice-route reuse — prediction before measurement 2026-11-27

`Playing::update` currently allocates a new `Arc<Vec<VoiceRoute>>` for every
voice on every frame, even when the voice has no propagated auxiliary sends and
its mixer/object parameters are unchanged. The route values then depend only
on the immutable sound properties and those parameter inputs. A dedicated
`DH2_OPT_AUDIO_ROUTE_REUSE` arm will retain the existing route owner and reuse
it only for that exact plain-send, unchanged-parameter case. Dynamic
propagated sends and changed parameters keep the existing rebuild path.

Prediction: the affected `audio_volume_update` and route-preparation portion
of `Playing::update` should lose its per-frame Arc/vector allocation and show a
small CPU reduction without changing voice routing, auxiliary output, or
retirement. The arm must be measured alone against the all-off control with
the complete 12-entry loadout and the exact route/output counters unchanged.

## Keep post-start readiness stalls in the measured workload — harness correction 2026-11-27

Prediction before implementation. `benchmark_frames` reset its elapsed time
whenever a later weapon/effect admission temporarily made a render owner
unready. The all-loadout walk therefore never reached its summary and could
stop after only part of the equipment cycle. The initial readiness gate should
remain strict, while readiness transitions after measurement begins must count
as real frame stalls. This changes benchmark validity only and should produce a
complete 12-marker summary without changing gameplay or renderer output.
## 2026-11-27 benchmark harness correction

Prediction before change: removing `DH2_DEBUG_RUNTIME_LIFECYCLE=music` from the
moving sweep will let the normal benchmark owner run through its configured
warmup and measurement windows. The affected path is benchmark session control,
not a renderer or gameplay system. The expected result is a valid `BENCHMARK
frames=` summary with all twelve admitted loadout entries, without changing
frame cost or rendered output.

The music lifecycle diagnostic is a separate executable mode. It requests its
own timed exit, so combining it with the moving benchmark invalidates the
workload before the frame summary. Audio stays enabled through the normal level
load and gameplay systems in the sweep.

Prediction before shortening the validated sweep. The complete twelve-entry
equipment cycle already appeared in the valid 142-second measured window.
Reducing the total wall-clock window to 45 seconds should still emit all twelve
equipment markers while removing idle repeat cycles from every one-switch arm.
The frame and subsystem statistics should remain valid because the existing
eight-second warmup and per-frame measurement logic are unchanged.

## 2026-11-27 one-switch debug sweep results

The corrected diagnostics-on moving workload used the same rebuilt debug
executable for every arm. Each arm enabled exactly one switch, admitted all
twelve equipment entries, walked the two saved waypoints, and emitted a valid
frame summary. The all-off control measured 41.7 FPS, 22.29 ms p50, and
18.776 ms `post_update_schedule`.

Accepted for the next production-default integration pass, pending the paired
control after integration:

- `DH2_OPT_AUDIO_PARAMETER_CACHE` reduced the exact
  `audio::update_playing_volume` system from 1.658 ms to 1.287 ms across the
  system-timeline receipts. The frame phase fell from 2.523 ms to 1.825 ms,
  FPS was 42.5, and visible/diffuse counts stayed within the control run.
- `DH2_OPT_AUDIO_ROUTE_REUSE` reduced the same exact audio system to 1.319 ms
  and the phase to 1.963 ms, with 42.2 FPS and unchanged residency counts.
- `DH2_OPT_PROJECTILE_MEMBERSHIP` reduced `physics_frame` from 3.464 ms to
  3.140 ms and reached 42.5 FPS. The camera, visible count, diffuse residency,
  and equipment markers remained valid.
- `DH2_OPT_BLINK_SHAPE_CACHE` reduced the measured Blink aim interval from
  0.129976 ms to 0.120246 ms, with identical call/sweep counts and 42.3 FPS.

Rejected or held for direct instrumentation:

- `DH2_OPT_FX_RESERVATION_BUCKETS` and `DH2_OPT_WORLD_TRANSFORM_SKIP` changed
  the published camera/residency state and collapsed visible models to 405 and
  354 respectively. Their higher FPS is invalid output and their worst frames
  reached 949.962 ms and 70.529 ms schedule maxima.
- Blink hit metadata and hit-buffer reservation arms changed the Blink camera
  path and call counts, so their lower timing cannot be called fidelity-safe
  without matching original hit results.
- World-model bounds, animated-row, visibility, shadow, FX-slot, timer,
  breakable-reservation, and query-output arms did not produce a measured
  affected-function gain large enough to justify retention. Their full-frame
  differences are within workload noise or their changed residency counters
  require a narrower fidelity check.

## 2026-11-27 next debug batch predictions

Each item below is a separate switch arm in the next debug build. The all-off
control remains the reference for every arm.

- `DH2_OPT_FX_PRESENT_BORROW` should remove owner-string clones while testing
  active FX membership. Prediction: lower `usable_effects::publish` CPU and
  identical active-owner output.
- `DH2_OPT_FX_PLACEMENT_INDEX` should replace the repeated entity-placement
  scan with one temporary key index. Prediction: lower `usable_effects::publish`
  when moving FX owners, with identical transforms and target identities.
- `DH2_OPT_FX_RESERVE_SCRATCH` should reserve wanted and active-entry vectors
  from known owner counts. Prediction: fewer allocator calls in
  `usable_effects::publish`, with no change to publication contents.
- `DH2_OPT_MODEL_BOUND_RESERVE` should reserve bound-propagation scratch from
  the authored binding count. Prediction: lower model-pose publication
  allocation time without changing propagated child deltas.
- `DH2_OPT_MODEL_SOURCE_INDEX` should cache placement-to-model-source lookup
  after the first pose. Prediction: lower first-bind lookup cost and identical
  source selection.
- `DH2_OPT_SHADOW_CASTER_RESERVE` should reserve the model caster roster from
  the source count. Prediction: lower shadow collection allocation cost with
  identical caster counts.
- `DH2_OPT_SHADOW_INSTANCE_RESERVE` should reserve per-caster surface-instance
  lists from authored surface counts. Prediction: lower shadow collection
  allocation cost with identical shadow draws.
- `DH2_OPT_SHADOW_SURFACE_RESERVE` should reserve the reusable surface scratch
  from the largest source. Prediction: lower shadow surface preparation cost
  with identical surface flags.
- `DH2_OPT_VISIBILITY_DIAGNOSTIC_RESERVE` should reserve query diagnostics,
  query errors, and the fixed accepted sample. Prediction: lower visibility
  mapping allocation cost without changing visible membership.
- `DH2_OPT_AUDIO_ROUTE_PARAMETER_KEY` should compare static route inputs against
  the existing parameter snapshot without allocating a temporary route key.
  Prediction: lower `audio::update_playing_volume` while preserving route
  output and propagated-send behavior.

## 2026-11-27 follow-up leads from the measured hot path

The next candidates are held until the ten-switch batch above has been
measured. The largest stable row remains `usable_effects::publish`, so its
immutable-entry cloning and repeated source-readiness inspection are the first
follow-up targets. The prediction is that retaining unchanged `DynamicEffect`
entries in place and memoizing readiness by immutable source lease will reduce
that row substantially while preserving the same owner/revision ordering and
resource leases. Physics `continue_physics_frame` and visibility mapping remain
the next worst-frame targets after that check.

The next source-readiness/key batch adds two separate switches. `DH2_OPT_FX_SOURCE_READY_MEMO`
memoizes the pure readiness result by immutable source lease for one publication,
which should reduce repeated audio/material/event walks without changing leases.
`DH2_OPT_FX_OWNER_KEY_CACHE` reuses formatted owner names within the same
publication, which should reduce formatting and temporary strings while keeping
the exact owner text and revision matching.

Physics follow-up predictions from the read-only audit are recorded for the
next batch. A per-frame cache for the four entity-clock deltas should reduce
`physics_frame` pre-phase lookup cost with unchanged instigator deltas. Carrying
the `step_body_policy` result from `Phase::Profiles` into `Phase::Scale` should
remove repeated world-lock and policy work per body without changing velocity
scaling or wake flags. Retaining the rigid motion-notification scratch vectors
should reduce allocator churn in pre, scheduled-post, and post-publication
paths while preserving notification generation order. Each will be a separate
switch arm with body, contact, pose, and worst-frame checks.

`DH2_OPT_PHYSICS_ENTITY_DELTAS` is the first implementation of that audit
batch. It resolves the authored four entity-clock groups once per accepted
physics frame and reuses those values for rigid and throwable instigator
deltas. Prediction: a small reduction in `physics_frame` pre-phase CPU with
identical timespace errors, instigator deltas, contacts, wind, and body counts.

`DH2_OPT_PHYSICS_STEP_POLICY_CACHE` carries the exact `step_body_policy` result
from the profile phase into scale processing. Prediction: fewer world-lock
lookups and lower physics worst-frame time when many bodies are active, with
unchanged selected space, velocity factors, wake flags, and active-body list.

`DH2_OPT_PHYSICS_PRE_NOTIFICATION_SCRATCH` retains the pre-physics motion
notification vector after it has been drained. Prediction: lower allocator
activity in the pre-physics portion of `physics_frame`, with identical
notification handles, generations, and clear-request order.

`DH2_OPT_PHYSICS_DERIVED_SPACE_CACHE` caches the selected original motion
space for each properties ID within the accepted frame. Prediction: lower
`physics_frame` scale work on repeated motion properties, with identical
selected spaces, factors, scaled velocities, and wake behavior.

`DH2_OPT_PHYSICS_SCALE_BATCH` prepares the selected motion space, velocity
factor, wake policy, and component handle for every active body under one
physics-world read lock before `Phase::Scale`. Prediction: lower the
`physics_scene::simulation::update` span and its worst frames by removing one
read-lock acquisition and repeated motion-space lookups per body, with
identical body order, scaled velocities, wake flags, and activation callbacks.

`DH2_OPT_PHYSICS_CAPTURE_FACTOR_CACHE` caches the selected timespace factor
while the accepted frame captures body velocities. Prediction: lower the
`Phase::Capture` portion of `physics_frame` when many bodies share motion
properties, with identical captured linear/angular velocities, inverse-factor
conversion, and body counts. The cache is discarded with the accepted frame,
so it cannot cross a timespace update or resource-lifetime boundary.

`DH2_OPT_PHYSICS_CAPTURE_BATCH` gathers the accepted bodies and their capture
values under one physics-world read lock, then publishes the same velocity
records in body order after releasing that lock. Prediction: lower the
`Phase::Capture` worst-frame cost by removing one lock acquisition per active
body, with identical body order, factors, linear/angular values, and capture
notifications. The existing per-body path remains the switch-off fallback.

`DH2_OPT_FX_ADDITIONS_RESERVE` reserves the missing-entry vector from the
current wanted/active counts. Prediction: lower allocator churn when a moving
owner first publishes, with identical owner ordering and lifetime leases.

`DH2_OPT_FX_IN_PLACE_REFRESH` refreshes a unique, unchanged DynamicEffects
snapshot in place when only transform data changed. Prediction: a large
reduction in `usable_effects::publish` CPU time and worst-frame allocation
spikes, with identical owner, revision, source, and retirement behavior. The
existing rebuild path remains the fallback whenever the snapshot is shared or
the admitted set changes.

`DH2_OPT_FX_ACTIVE_INDEX` builds one owner/revision index for the in-place
refresh guard instead of rescanning every active entry for every wanted owner
and then rescanning every wanted owner for every active entry. Prediction:
lower the unchanged-set validation portion of `usable_effects::publish`, with
identical owner order, revisions, source leases, and refreshed transforms.

`DH2_OPT_FX_PLACEMENT_INDEX_PERSISTENT` retains the entity-placement key index
on the level-scoped FX owner and rebuilds it only when the owner or transform
revision changes. Prediction: lower placement refresh allocation and formatting
cost across moving frames, with identical target frames, tags, and attachment
state. The index stores only owner identities, so it does not extend source or
render-resource lifetimes.

`DH2_OPT_FX_SNAPSHOT_REVISION` lets the world-effect consumer retain only the
publication token instead of keeping an Arc snapshot alive between frames.
Prediction: no output change and lower retained allocation pressure, while
also making the guarded in-place refresh path available when both switches
are enabled by the same candidate arm.

`DH2_OPT_FX_OWNER_KEY_PERSISTENT` retains the owner-to-string key cache on the
level-scoped owner and clears it only when the owner revision changes.
Prediction: fewer per-frame hash-map allocations and owner clones inside
`usable_effects::publish`, with byte-identical owner keys and matching
publication order.

`DH2_OPT_VISIBILITY_QUERY_SCRATCH` retains Tome diagnostics, job-error, and
accepted-sample vectors in the scene-owned visibility scratch. Prediction:
lower `visibility_queries::stream_visible_models` allocator time and worst
frame spikes, with identical query diagnostics, accepted samples, and visible
instance membership.

## 2026-11-27 one-switch debug sweep results

Control used the diagnostics-on moving EotW route with all 12 owned weapon and
power entries. It measured 41.4 FPS, p50 20.65 ms, p95 44.38 ms, p99 63.23
ms, max 99.71 ms, visible 4876, and equipment 12. Every arm below was run in
the same debug binary with only its named switch enabled. The report includes
the exact system timing as `per-frame/max/total` milliseconds.

Accepted for the next combined debug check:

- `DH2_OPT_WORLD_MODEL_BOUNDS_INDEX` predicted fewer case-insensitive model
  placement scans. It measured physics 2.743/6.517/3.047 ms versus
  8.408/24.070/8.408 ms control, 42.7 FPS, p50 21.10 ms, p95 41.91 ms,
  p99 63.76 ms, max 82.78 ms, visible 4904, and equipment 12.

`DH2_OPT_FX_RESERVATION_BUCKETS` is held despite its isolated 48.9 FPS row.
The paired repeat produced a valid 40.8 FPS control but a candidate route with
410 visible models and zero visible lights. Its moving-workload fidelity is
therefore unresolved and it remains opt-in.

The following arms were rejected or held because their affected timing did not
improve the control together with the full workload, or because their visible
roster fell below the control fidelity gate. This includes the new FX source
memo, snapshot-revision, in-place-refresh, visibility-scratch, and physics
cache candidates. The source remains switch-controlled for the next batch
rather than silently enabling an unproven result.

The accepted bounds path and the previously accepted audio and Blink shape
paths now default to enabled when their environment
switch is absent. The benchmark still sets every switch explicitly to `0` or
one selected `1`, preserving one-change-at-a-time control runs.

The held Blink hit-metadata and reserve candidates explicitly default to off.
Their combined implicit-default run changed the view to 359 visible models and
zero visible lights, so it is invalid regardless of its frame rate.

## 2026-11-28 instrumented one-switch follow-up

The previous ten-arm run was repeated with the `system_timeline` debug feature,
which is required for per-system timings. Each candidate had a fresh all-off
control and the full diagnostics-on moving EotW route with all 12 owned
equipment entries. The report aggregates every 300-frame timeline window over
the measured route and checks visible models, diffuse capacity/residency, lights,
and equipment before accepting a result.

`DH2_OPT_FX_OWNER_KEY_CACHE` remains an opt-in candidate. Its valid pair
was 41.9 to 42.4 FPS, p50 22.040 to 21.832 ms, p95 41.923 to 41.716 ms,
p99 61.556 to 58.839 ms, and max 92.163 to 88.306 ms. The aggregated
`usable_effects::publish` timing fell by 0.256 ms per frame. Visibility changed
from 4874 to 4856, diffuse residency stayed 4388/4415, lights stayed 610, and
all 12 equipment entries remained present. The explicit environment value `0`
still selects the original path for paired controls. The accepted-baseline
recheck did not preserve worst-frame time consistently, so it is not enabled
by default.

The physics scale batch, capture batch, capture-factor cache, visibility scratch,
audio route key, FX source memo, FX active index, persistent placement index,
in-place refresh, and reservation buckets were not retained. The measured
affected rows were noisy or regressed, and the reservation, source, active-index,
placement, and in-place arms also changed visible or diffuse fidelity in at
least one valid-looking run. Their switches remain available for later isolated
workloads rather than being enabled in normal execution.

The second instrumented ten-switch batch retained no additional default path.
`DH2_OPT_VISIBILITY_DIAGNOSTIC_RESERVE` had an initial valid pair at 41.8 to 42.7 FPS,
p50 22.109 to 21.671 ms, p95 43.024 to 41.299 ms, p99 59.778 to 58.572 ms,
and max 84.240 to 84.814 ms. The visibility roster stayed 4881, diffuse
residency stayed 4388/4415, lights stayed 610, and the aggregated
`visibility_queries::stream_visible_models` row fell by 0.014 ms per frame.
The follow-up with the accepted baseline held constant raised the affected
visibility row by 0.021 ms per frame and regressed the worst frame, so it
remains opt-in through its explicit environment switch.

`FX_RESERVE_SCRATCH` had no full-workload gain and a larger worst frame.
`FX_ADDITIONS_RESERVE` slightly regressed p50 and FPS. The snapshot, persistent
owner-key, model-bound, shadow-caster, shadow-instance, and model-source arms
changed diffuse capacity or visible membership. The shadow-surface arm had an
incomplete control roster. None of those switches is enabled by default.

The next ten-switch batch keeps the same one-switch protocol. The predictions
are lower allocation or lookup cost with unchanged publication, model, shadow,
and visibility output. `FX_RESERVE_SCRATCH` and `FX_ADDITIONS_RESERVE` target
publication vector growth. `FX_SNAPSHOT_REVISION` and
`FX_OWNER_KEY_PERSISTENT` target snapshot and level-scoped key retention.
`MODEL_BOUND_RESERVE` and `MODEL_SOURCE_INDEX` target model-pose scratch and
source lookup. `SHADOW_CASTER_RESERVE`, `SHADOW_INSTANCE_RESERVE`, and
`SHADOW_SURFACE_RESERVE` target shadow scratch growth. The final arm,
`VISIBILITY_DIAGNOSTIC_RESERVE`, targets query-diagnostic allocation. Each
candidate will be measured against a fresh all-off control with the same full
loadout and the aggregated system timeline.

The third batch adds `DH2_OPT_FRAME_LIMIT_CACHE`. It caches the frame-limiter
policy against the console generation, so cvar changes invalidate it while
steady walking avoids a console read lock and repeated cvar lookup. Prediction:
lower `display_settings::limit_frame_rate` directly, with identical spin policy,
time-scaler target, and frame pacing. It is measured with nine other candidates,
each against the accepted baseline and with one candidate switch enabled.

## 2026-11-28 batch-next6 predictions

This batch is debug-only and uses one executable with ten independent switches.
Every arm has a separate disabled control and enabled candidate replay. The
prediction for each individual change is recorded before validation.

1. `DH2_OPT_VISIBILITY_TEXTURE_FAST_PATH` should reduce the texture-demand
   fold's repeated image-slot checks. Prediction: lower
   `visibility_instances::texture_demands` by 0.05--0.30 ms per frame and
   reduce its worst sample, with identical demanded handles and residency.
2. `DH2_OPT_VISIBILITY_BOOL_WORDS` should replace per-instance boolean scans
   with the retained word representation. Prediction: lower
   `visibility_queries::stream_visible_models` by 0.05--0.40 ms per frame and
   lower worst-frame visibility work, with identical visible membership.
3. `DH2_OPT_ANIMATED_RENDER_ROWS` should reuse transformed animated rows during
   attachment publication. Prediction: lower `equipment_attachment::Models::update`
   by 0.10--0.60 ms per frame and preserve arm identity, joints, bounds, and
   shadow counts.
4. `DH2_OPT_PROJECTILE_MEMBERSHIP` should replace projectile delivery scans
   with the maintained membership set. Prediction: lower projectile work inside
   `physics_frame` by 0.05--0.40 ms per frame and preserve every projectile,
   hit, retirement, and resource count.
5. `DH2_OPT_WORLD_TRANSFORM_SKIP` should skip unchanged authored rigid-transform
   writes. Prediction: lower attachment/world-transform work by 0.05--0.30 ms
   per frame with identical published poses and collision state.
6. `DH2_OPT_FX_TIMER_SCRATCH` should retain the world-FX timer scratch vector.
   Prediction: lower `particle_view::advance_view_effects` allocation cost by
   0.05--0.25 ms per frame and preserve effect timing and retirement.
7. `DH2_OPT_PHYSICS_ENTITY_DELTAS` should reuse the existing entity-delta
   result instead of recomputing unchanged instigator deltas. Prediction:
   lower `physics_scene::simulation::update` by 0.05--0.35 ms per frame with
   identical notifications and body state.
8. `DH2_OPT_PHYSICS_STEP_POLICY_CACHE` should retain unchanged step-policy
   factors between physics frames. Prediction: lower the Scale phase by
   0.05--0.30 ms per frame while preserving exact activation and solver factors.
9. `DH2_OPT_PHYSICS_PRE_NOTIFICATION_SCRATCH` should reuse the pre-physics
   motion-notification vector. Prediction: lower physics allocation spikes by
   0.05--0.25 ms per frame and reduce worst physics frames without changing
   notification order.
10. `DH2_OPT_PHYSICS_DERIVED_SPACE_CACHE` should reuse the selected derived
    motion space while its source revision is unchanged. Prediction: lower
    physics capture/scale work by 0.05--0.35 ms per frame with identical body
    transforms and resource lifetime transitions.

The batch is invalid if equipment markers, visible capacity, diffuse capacity
or residency, light totals, shadow counts, projectile counts, or authored
resource retirement differ outside the workload gate. A candidate is retained
only when its exact affected system timing, p50/p95/p99/max frame timings, and
full workload all improve or remain equal. The active user task uses debug
builds only, so no release build belongs in this validation lane.

## 2026-11-28 physics hot-path audit follow-up

The next physics candidates are independent of the ten switches above and are
recorded before implementation. They remain opt-in until a diagnostics-on
moving replay measures the named rows and checks contact, wind, water, and
notification parity.

1. `DH2_OPT_PHYSICS_WIND_WORLD_BATCH` should resolve the selected wind payload
   for each registered body first, then borrow the physics world's bodies,
   motions, and shapes under one read lock for the whole wind phase. The
   current `physics_scene::wind_bodies::advance_rigid_wind` path acquires a
   world read lock once per active wind body before calling
   `aerodynamics::wind_velocity_change`. Prediction: reduce the wind portion
   of `physics_frame` by 0.10--0.60 ms per frame and reduce p95/p99 lock
   contention when multiple trigger-driven bodies are registered. The batch
   must preserve registration order, first-started trigger selection, static
   and keyframed exclusion, shape-property absence as a no-force result,
   exact `wind_velocity_change` inputs, and queued velocity order. No wind
   manager, trigger, shape, or body lease may outlive the accepted frame.

2. `DH2_OPT_PHYSICS_IMPACT_WORLD_BATCH` should snapshot both sides of each
   solved contact while one physics-world read lock is held, then run the
   existing damage/event publication against those immutable records. The
   current `physics_scene::simulation::Phase::ContactImpulses` calls
   `deliver_solved_rigid_impact` once per side, and each call reacquires the
   same world read lock and repeats body/user-data/motion lookup. Prediction:
   lower `physics_frame` contact-impulse cost by 0.15--0.80 ms per frame on
   contact-heavy worst frames, with the largest gain proportional to started
   manifold count. The candidate must preserve side order, stage resets,
   nearest-point averaging, damage target history, event ordering, generation
   validation, and early exits for non-rigid/non-damaging bodies. Snapshots
   are frame-local and must not retain world bodies, motions, materials, or
   collision resources after contact delivery.

3. `DH2_OPT_PHYSICS_POST_NOTIFICATION_SCRATCH` should transfer the existing
   motion-notification scratch capacity into the scheduled and ordinary post
   `RigidPostHost` paths instead of constructing fresh `Vec::new()` values at
   `publish_scheduled_rigid_frames` and `advance_rigid_actors`. Prediction:
   remove post-publication allocator spikes and lower
   `physics_scene::rigid_actor::advance_rigid_actors` by 0.03--0.20 ms per
   frame, with the larger effect when queued motion requests are active. The
   scratch must be drained before reuse, retain `(ComponentHandle,generation)`
   ordering, reject stale generations exactly as the pre path does, and clear
   requests only after notification dispatch. It must not pin any component or
   world resource between accepted frames.

## 2026-11-28 additional physics candidates

The following five candidates are independent of the wind, impact, and post
notification proposals above. Each requires its own switch and a disabled
control replay before it can be retained.

4. `DH2_OPT_PHYSICS_ACTIVATION_BATCH` should coalesce contiguous body
   activation commands with the same active flag before calling
   `PublicationEvents::activation_with_timespaces`. The target is
   `physics_scene::simulation::drain_activation_commands`, which currently
   invokes the publication path with a one-element slice for every command.
   Prediction: reduce the `physics_frame` Notifications phase by 0.05--0.35
   ms during activation bursts and reduce callback dispatch overhead. The
   candidate must preserve FIFO order, contiguous active/inactive boundaries,
   timespace references, failed-command cursor retention, and the final
   command-queue clear. The temporary ID slice is frame-local and cannot retain
   body or motion resources after dispatch.

This remains a pending prediction. It is not implemented because grouped
publication can partially mutate subscribers before returning an error, so a
single group cursor cannot preserve the existing per-command retry semantics.
The source and benchmark switch remain unchanged until a resumable grouped
event API can report the exact command offset safely.

5. `DH2_OPT_PHYSICS_CONTACT_CLASS_PREFILTER` should avoid entering
   `capture_throwable_contact` for contact sides whose body is known not to be
   a throwable, using a frame-local body-class membership snapshot. The target
   is `physics_scene::simulation::Phase::ContactCallbacks` together with
   `Contacts::dispatch_prepared`, where the callback currently decodes the
   body user data and checks the throwable class on every side. Prediction:
   reduce `physics_frame` contact-callback CPU by 0.05--0.30 ms on scenes with
   many ordinary rigid contacts. The snapshot must include active and retired
   callback bodies, invalidate on body retirement or generation change, and
   preserve callback side order, event-kind handling, stream flags, contact
   rows, and generation errors. It stores only numeric body/class membership
   for the accepted frame and cannot extend component or shape lifetimes.

6. `DH2_OPT_PHYSICS_TRIGGER_EVENT_BATCH` should resolve trigger subscribers
   once per accepted trigger event batch before dispatching transitions. The
   target is `physics_scene::simulation::drain_trigger_events` and
   `Contacts::dispatch_trigger_events`, whose subscriber closure repeatedly
   walks the trigger component and actor-body tables while the world is write
   locked. Prediction: reduce trigger-event handling by 0.05--0.40 ms on
   contact-heavy frames, especially when multiple transitions share a trigger
   owner. The batch must preserve trigger queue order, enter/exit transition
   order, owner generation checks, geometry updates, and event payloads. Any
   cached subscriber body IDs are accepted-frame values only and must be
   discarded before trigger/component retirement.

7. `DH2_OPT_PHYSICS_WATER_BODY_SNAPSHOT` should snapshot the eligible water
   simulation bodies, motions, shapes, and material IDs under one world read
   lock before evaluating water forces. The target is
   `physics_scene::water_simulation::advance_rigid_water`, which currently
   keeps the world lock while walking contacts and repeatedly resolves pool,
   shape-property, and mass data. Prediction: reduce the Water phase by
   0.10--0.70 ms on frames with several submerged bodies, while preserving
     query-ring indices, jitter seeds, force thresholds, splash ownership,
   water-impact material leases, and queued velocity order. Snapshots must be
   dropped after the accepted frame and cannot keep body, motion, shape, or
   material resources live.

8. `DH2_OPT_PHYSICS_CONTACT_IMPULSE_SCRATCH` targets the nearest-contact
   packet in `deliver_solved_rigid_impact`. Its enabled path reuses the fixed
   stack packet and performs the bounded four-point manifold walk without the
   iterator/filter closures used by the switch-off path. Prediction: reduce
   contact-impulse worst-frame CPU by 0.03--0.20 ms without changing the
   selected contact point, normal, damage amount, event order, or target
   history. Scratch is cleared after each manifold and cannot retain entity,
   material, or collision leases. It remains unvalidated until a paired debug
   replay measures the exact contact-impulse row and full workload.

## 2026-11-28 FX hot-path follow-up audit

These are source-grounded candidates beyond the current `FX_ACTIVE_INDEX`,
placement-index, source-readiness, and in-place-refresh switches. They are
predictions only and were not built or replayed in this audit.

1. `DH2_OPT_FX_RESERVATION_COUNTS` targets `usable_effects::publish` in the
   reservation branch around the `DH2_OPT_FX_RESERVATION_BUCKETS` path. The
   current bucket path allocates one `Vec<&Arc<Sources>>` per reservation group,
   then rescans those vectors to count and call `source_prepared`. A per-group
   `(count, all_ready)` accumulator can replace those vectors. To
   preserve the current short-circuit behavior, count the ready sources first and
   fold `source_prepared` only for groups whose count matches
   `reservations[group].len()`. The guard must mark overflow as not-ready and
   require exact count equality, preserving missing/extra dependency rejection.
   Prediction: 0.02--0.20 ms lower in `usable_effects::publish` on
   reservation-heavy frames and fewer short-lived vectors, with identical
   `reservations_ready`, source leases, and retirement behavior. The ordinary reservation path remains unchanged.

2. `DH2_OPT_FX_UNIQUE_REBUILD` targets the ordinary rebuild section of
   `usable_effects::publish` where `active.0.iter().filter(...).cloned()` builds
   a retained vector before additions. When `Arc::get_mut(&mut active.0)` is
   available, retain the same `(owner, revision)` entries in place and append
   only newly admitted entries. Keep the existing clone/rebuild fallback when
   the snapshot is shared or when an owner/revision/source set changes. The
   in-place path must preserve active order, source and retirement `Arc` leases,
   stopped-tail visibility, and the existing additions order. Prediction:
   0.20--1.20 ms lower on start/stop/readiness revision spikes, with little
   change to steady transform-only frames and no change to published effect
   membership or resource lifetimes.

3. `DH2_OPT_FX_PENDING_PATH_SET` targets
   `UsableEffects::cancel_unwanted_acquisitions`. The current
   `loading.extract_if` predicate calls `wanted.values().any(...)` once per
   loading path. A temporary `HashSet<&str>` of wanted paths changes this to
   one wanted-path pass plus O(1) membership checks. It must be built only when
   cancellation is requested and dropped before the next acquisition poll.
   Prediction: 0.05--0.50 ms lower during acquisition cancellation spikes when
   many actors share pending paths, no steady-frame cost, and identical
   cancellation, `retiring` ownership, and source-release timing.

4. `DH2_OPT_FX_FAILED_ACTIVE_INDEX` targets the prewarm-failure cleanup in
   `usable_effects::publish`, where each wanted owner scans `active.0` for its
   `(owner, revision)`. Build one temporary active-key set before filtering
   failed wanted entries. It is valid only for this failure branch and must
   retain the existing `resources.covers` and `bindings_match` checks before
   removing an owner. Prediction: 0.05--0.40 ms lower on material-prewarm
   failure frames with many wanted effects, identical failed-owner admission,
   cancellation, retirement, and active snapshot output.



## 2026-11-28 batch-next6 validation and disposition

The diagnostics-on moving workload completed one control and one candidate replay for each switch from the same debug executable. The measured full-workload rows below are the exact `BENCHMARK` values. A candidate was retained only when its target scope, frame p50/p95/p99/max, and fidelity/resource counts were all preserved or improved. The control and candidate camera paths were checked against the visibility, diffuse-residency, light, and projectile/resource rows in each log.

| switch | control FPS / frame p50,p95,p99,max ms | candidate FPS / frame p50,p95,p99,max ms | decision |
| --- | --- | --- | --- |
| `DH2_OPT_VISIBILITY_TEXTURE_FAST_PATH` | 42.8 / 20.146,42.409,66.864,221.728 | 42.1 / 21.672,42.205,64.189,96.126 | reject, control residency and visibility diverged and candidate FPS fell |
| `DH2_OPT_VISIBILITY_BOOL_WORDS` | 42.7 / 21.952,41.314,60.076,90.921 | 42.7 / 21.799,41.783,59.815,97.032 | reject, p95 and worst frame regressed and visible/diffuse rows differed |
| `DH2_OPT_ANIMATED_RENDER_ROWS` | 43.2 / 21.210,41.499,61.114,90.563 | 41.9 / 22.025,41.661,56.340,90.152 | reject, FPS and p50 regressed |
| `DH2_OPT_PROJECTILE_MEMBERSHIP` | 42.7 / 21.641,41.840,59.956,92.244 | 42.6 / 21.276,42.591,58.925,80.612 | reject, p95 and FPS regressed |
| `DH2_OPT_WORLD_TRANSFORM_SKIP` | 41.2 / 22.293,44.311,62.012,85.857 | 42.6 / 21.841,42.736,58.055,95.090 | reject, diffuse residency capacity differed |
| `DH2_OPT_FX_TIMER_SCRATCH` | 41.2 / 22.204,43.770,60.584,85.068 | 42.3 / 21.943,41.392,60.188,96.500 | reject, worst frame regressed and visible count differed |
| `DH2_OPT_PHYSICS_ENTITY_DELTAS` | 42.2 / 21.611,41.059,61.902,80.525 | 41.6 / 22.377,42.002,60.406,83.336 | reject, FPS and p50/p95 regressed |
| `DH2_OPT_PHYSICS_STEP_POLICY_CACHE` | 42.4 / 21.530,42.294,58.851,107.720 | 41.6 / 22.261,42.142,58.965,88.217 | reject, FPS and p50/p99 regressed |
| `DH2_OPT_PHYSICS_PRE_NOTIFICATION_SCRATCH` | 42.4 / 22.065,41.559,60.829,94.244 | 42.3 / 22.117,41.267,62.633,82.244 | reject, p50/p99 and FPS did not preserve the full-frame rule |
| `DH2_OPT_PHYSICS_DERIVED_SPACE_CACHE` | 42.7 / 21.774,41.248,58.771,92.728 | 42.8 / 21.926,41.545,58.745,96.920 | reject, worst frame regressed and diffuse capacity differed |

`DH2_OPT_ANIMATED_BOUNDS_INDEX` and `DH2_OPT_PHYSICS_CAPTURE_BATCH` were also removed from source after their earlier paired runs showed full-workload regressions. Their switches are no longer in the validation list. No batch-next6 candidate was promoted. The next batch continues with ten independently switch-controlled candidates and no release build.


## 2026-11-28 FX adjacent runtime audit

These candidates are independent of the earlier reservation-count, unique
rebuild, pending-path, and failed-active-index proposals. They were derived
from the current source and were not built or replayed.

1. `DH2_OPT_FX_DYNAMIC_SLOT_INDEX` targets
   `world_particle_state::sync_dynamic` around the existing per-entry
   `self.slots.iter_mut().flatten().filter(|instance| instance.entity == id)`
   loop. A dirty entity-to-slot index can be rebuilt from the authoritative
   slots only when handles change, then each dynamic owner visits its exact
   instance slots. Prediction: lower `sync_dynamic` by 0.10--0.80 ms on
   snapshots with many active particle slots and reduce worst snapshot spikes.
   Slot order, pose/parameter writes, sound and particle tails, and slot
   retirement must remain identical. The index stores slot numbers only and
   must be invalidated on every allocation, retirement, and shutdown.

Source-only opt-in implementation is now present in
`world_particle_state::sync_dynamic` and the switch is listed in
`analysis/run-blink-ab.ps1`. The disabled path retains the full slot scan.
The enabled index is rebuilt in ascending pool order after any slot membership
mutation (allocation, retirement, or shutdown), so dynamic owner updates visit the same rows without changing allocation,
retirement, or authored update order. It remains unmeasured and disabled by
default.

2. `DH2_OPT_FX_DYNAMIC_PARAM_DIFF` targets the same `sync_dynamic` update of
   `FxEntity.parameters` and every matching `Instance`. The current code
   clones location, tag, target and component parameters on every changed
   snapshot, even when only another dynamic owner moved. Compare the existing
   pose/local/location/tag/update flags first and clone only changed values.
   Prediction: 0.05--0.40 ms lower on dynamic snapshot frames with many
   unchanged owners. Target resolution, attached state, reference-event
   revisions, source and retirement `Arc`s, and per-instance update order must
   be unchanged.

Source-only opt-in implementation is now present in
`world_particle_state::sync_dynamic` and the switch is listed in
`analysis/run-blink-ab.ps1`. It remains unmeasured and disabled unless the
candidate arm explicitly enables it. The fallback keeps the original
unconditional parameter writes, while the enabled path compares each owned
field before cloning an unchanged value.

3. `DH2_OPT_FX_DYNAMIC_REMOVED_SCRATCH` targets the `removed: Vec<_>` built
   before dynamic-owner retirement in `sync_dynamic`. Retain a state-owned
   scratch vector, drain it before each changed snapshot, and return its
   capacity after the removal loop. Prediction: 0.02--0.20 ms lower on
   snapshot-change frames and fewer allocator spikes. Removal order, pending
   actor-start cancellation, `dynamic_retiring`, retirement counters, and
   source leases must remain exactly the same.

Source-only opt-in implementation is now present in
`world_particle_state::sync_dynamic` and the switch is listed in
`analysis/run-blink-ab.ps1`. It remains unmeasured and disabled unless the
candidate arm explicitly enables it. The fallback still allocates its local
vector, while the enabled path restores the scratch capacity even when a
retirement error exits the removal loop.

4. `DH2_OPT_FX_SUB_EFFECT_COMPACT` targets `update_sub_effects`, where each
   dead child calls `Vec::remove(index)` and shifts every later child. Process
   the current vector into a survivor buffer, call `SubEffect::clear` for dead
   children in the same order, then restore survivors in original order.
   Prediction: 0.05--0.50 ms lower when effects contain many expiring sub-FX
   children, with no steady cost when all children survive. Chain-head release,
   child recursion order, RNG progression, and source/material/sound lifetime
   release must be unchanged.

Source-only opt-in implementation is now present in
`world_particle_state::update_sub_effects` and the switch is listed in
`analysis/run-blink-ab.ps1`. The enabled pass transfers the existing vector's
capacity to a survivor buffer, clears dead children in authored order, and
restores the failed item plus unvisited children before returning an error.
The removal loop remains the disabled fallback and the candidate is
unmeasured.

5. `DH2_OPT_FX_EVENT_COMPACT` targets the gameplay-event loop in
   `update_chains`, which likewise removes dead events with `Vec::remove(index)`.
   A drained survivor buffer can preserve the current oldest-to-newest advance
   order without repeated shifts. Prediction: 0.05--0.40 ms lower on event-heavy
   frames and lower p99 spikes. Event execution order, gameplay request order,
   RNG draws, error propagation, and event retirement must remain byte-for-byte
   equivalent.

6. `DH2_OPT_FX_SOUND_OWNER_REUSE` targets the `WorldSounds` clone in
   `update_chains` and the per-frame owner clone in `WorldParticleState::advance`.
   Clone the shared Arc-backed sound owner once per accepted advance and pass the
   mutable owner through all chain updates, instead of incrementing the Arc
   count once per active FX instance. Prediction: 0.02--0.30 ms lower in
   `world_particle_state::advance` on frames with many active instances. Audio
   object identity, notification order, playing IDs, source leases, and teardown
   must remain unchanged.

7. `DH2_OPT_FX_SOUND_LOCK_BATCH` targets `start_groups`, whose sound loop locks
   `WorldSounds` separately for every sound to resolve start and stop event IDs.
   Resolve the same event IDs while holding one lock per group, then call
   `SoundSystems::start` in authored sound order before releasing that guard.
   Prediction: 0.03--0.25 ms lower on group-start spikes. Missing-event errors,
   event IDs, delay values, authored order, emitter allocation, and sound
   resource lifetime must remain unchanged.

Source-only opt-in implementation is now present in `start_groups` and the
switch is listed in `analysis/run-blink-ab.ps1`. The disabled path retains the
original per-sound lock and exact partial-start error behavior. The enabled
path holds one sound-state guard per admitted group while preserving the same
sound order and start failure boundary.

The earlier `DH2_OPT_FX_ENTITY_ORDER_DIRTY` re-audit is intentionally absent
from the current source batch. Its batch-next8 measurement already rejected the
same optimization family because the p99 tail regressed and the target scope
was not isolated. Carrying that switch forward would turn a known rejection
into quota-filling scaffolding, so its branch, ledger row, and harness entry
were removed before the next build.

## 2026-11-28 next candidate queue

The next source batch will contain ten independent switches. Each will have a
control and candidate replay from one debug executable. The current ten are
four FX/resource probes, two audio/visibility/model probes, the existing
physics capture-factor probe, and two new FX lifecycle probes.
Each prediction is
scoped to its named function and will be rejected if the exact scope, frame
p50/p95/p99/max, full-loadout moving benchmark, or lifecycle/fidelity counts
regress. No candidate will be enabled by default before its paired replay.

## 2026-11-28 batch-next7 validation and disposition

The ten one-switch arms used the same diagnostics-on debug executable and the
same full-loadout moving route. Two arms failed before producing a valid
candidate/control pair and receive no performance credit. The remaining rows
were rejected unless exact scope and full-frame tails were preserved together.

| switch | control FPS / p50,p95,p99,max ms | candidate FPS / p50,p95,p99,max ms | decision |
| --- | --- | --- | --- |
| `DH2_OPT_PHYSICS_WIND_WORLD_BATCH` | 43.0 / 19.798,42.824,60.719,98.114 | 43.8 / 19.492,41.364,63.243,97.159 | reject, p99 and post-update tail regressed |
| `DH2_OPT_PHYSICS_POST_NOTIFICATION_SCRATCH` | 43.9 / 19.710,41.115,56.775,93.644 | 42.8 / 20.676,43.732,57.120,96.325 | reject, FPS, p50 and p95 regressed |
| `DH2_OPT_FX_RESERVATION_COUNTS` | 43.2 / 20.758,41.543,59.569,79.322 | 48.0 / 18.867,33.945,65.023,289.208 | reject, worst frame and physics tail regressed and residency changed |
| `DH2_OPT_FX_PENDING_PATH_SET` | failed before a valid control | 42.5 / 21.144,42.159,56.676,86.212 | no credit, incomplete pair |
| `DH2_OPT_FX_FAILED_ACTIVE_INDEX` | 42.7 / 20.239,42.703,68.631,123.640 | 42.0 / 21.091,43.309,61.755,80.342 | reject, FPS and p50/p95 regressed |
| `DH2_OPT_AUDIO_ROUTE_PARAMETER_KEY` | 41.8 / 22.198,42.254,61.132,85.135 | 41.1 / 22.648,42.725,60.624,89.046 | reject, FPS and main frame measures regressed |
| `DH2_OPT_VISIBILITY_QUERY_SCRATCH` | 42.4 / 21.904,41.064,62.068,84.379 | 42.7 / 21.750,41.798,61.288,79.143 | reject, p95 and post-update tail regressed |
| `DH2_OPT_MODEL_SOURCE_INDEX` | 41.2 / 20.843,47.213,62.600,84.626 | 42.4 / 20.394,43.398,61.933,93.929 | reject, diffuse residency capacity changed and max regressed |
| `DH2_OPT_FX_SOURCE_READY_MEMO` | 41.8 / 20.993,44.209,62.701,98.389 | 41.8 / 21.229,41.680,59.343,95.109 | reject, control visibility/residency was invalid |
| `DH2_OPT_PHYSICS_CAPTURE_FACTOR_CACHE` | 43.6 / 20.124,42.422,64.491,226.010 | failed before a valid candidate | no credit, incomplete pair |

No batch-next7 candidate is enabled by default. The large remaining hot path
is `usable_effects::publish`, so the next source batch focuses on its dynamic
snapshot and event churn rather than spending another build on rejected
physics micro-caches.

## 2026-11-28 batch-next8 validation and disposition

This fresh uniquely labeled batch used a rebuilt diagnostics-on debug binary.
Rows with changed diffuse capacity or residency were invalidated before any
performance claim. The target functions in the FX rows were not separately
timed by the current trace, so a full-frame improvement alone cannot promote
them.

| switch | control FPS / p50,p95,p99,max ms | candidate FPS / p50,p95,p99,max ms | decision |
| --- | --- | --- | --- |
| `DH2_OPT_FX_DYNAMIC_REMOVED_SCRATCH` | 42.0 / 20.825,43.628,61.306,90.662 | 42.2 / 20.658,43.405,61.077,83.714 | reject, physics worst-phase timing regressed and target scope was not isolated |
| `DH2_OPT_FX_ENTITY_ORDER_DIRTY` | 41.8 / 20.896,44.968,60.108,100.626 | 42.5 / 20.886,43.050,61.230,96.736 | reject, p99 regressed and target scope was not isolated |
| `DH2_OPT_FX_DYNAMIC_PARAM_DIFF` | 43.2 / 20.862,41.901,59.815,88.744 | 44.2 / 20.138,40.591,62.621,82.955 | reject, diffuse residency capacity changed |
| `DH2_OPT_FX_PENDING_PATH_SET` | 42.5 / 21.430,42.114,59.528,85.042 | 43.2 / 20.574,42.481,61.344,82.622 | reject, diffuse capacity differed and p99 regressed |
| `DH2_OPT_FX_SOURCE_READY_MEMO` | 44.0 / 20.243,41.278,59.807,91.738 | 43.2 / 21.128,40.754,57.745,90.108 | reject, FPS and p50 regressed |
| `DH2_OPT_FX_OWNER_KEY_PERSISTENT` | 43.6 / 20.775,40.877,59.461,90.978 | 42.3 / 21.132,43.092,63.321,92.902 | reject, FPS and all frame tails regressed |
| `DH2_OPT_AUDIO_ROUTE_PARAMETER_KEY` | 41.6 / 21.390,44.540,62.461,94.756 | 42.8 / 20.629,42.247,61.344,87.331 | reject, residency and visible counts differed |
| `DH2_OPT_VISIBILITY_QUERY_SCRATCH` | 42.9 / 20.876,41.744,60.964,101.025 | 42.6 / 21.508,42.453,57.825,95.665 | reject, FPS and p50/p95 regressed |
| `DH2_OPT_MODEL_SOURCE_INDEX` | 43.0 / 20.758,42.589,63.342,86.234 | 43.0 / 20.737,42.630,61.084,88.633 | reject, visible count and worst frame regressed |
| `DH2_OPT_PHYSICS_CAPTURE_FACTOR_CACHE` | 43.7 / 20.477,41.700,59.069,90.730 | 43.4 / 20.612,41.631,60.845,96.368 | reject, FPS, p50/p99/max regressed |

No batch-next8 candidate is enabled by default. The three new FX source
changes are reverted until a trace can isolate their named functions without
parity drift. The next audit remains focused on `usable_effects::publish` and
`world_particle_state::sync_dynamic`, with target-level instrumentation added
before another promotion decision.




## 2026-11-28 baseline cleanup and corrected batch-next8 record

The four paths with a repeatable, fidelity-valid gain are now unconditional
baseline code. `DH2_OPT_WORLD_MODEL_BOUNDS_INDEX` uses the indexed placement
lookup, `DH2_OPT_AUDIO_PARAMETER_CACHE` retains the parameter-generation
snapshot, `DH2_OPT_AUDIO_ROUTE_REUSE` retains plain voice routes, and
`DH2_OPT_BLINK_SHAPE_CACHE` retains immutable Blink query shapes. Their
environment switches and the accepted-switch exception in the benchmark
harness were removed. A control arm therefore starts from the same optimized
baseline that the game uses, with every remaining candidate explicitly set to
off.

The sorted world-FX active-slot list is also unconditional now. Its dirty bit
already tracks every admission and retirement mutation, so retaining the list
does not change effect order or resource lifetime and removes another runtime
branch from `world_particle_state::advance`.

The earlier batch-next8 rows from the first 09:30--09:37 run are discarded.
That run used an older executable and its controls did not represent the
current baseline. The corrected run used one rebuilt diagnostics-on debug
executable and one candidate per fresh control. The route had all 12 owned
equipment entries, walking input, and the full 1920x1080 moving workload.

| candidate | control FPS / p50,p95,p99,max ms | candidate FPS / p50,p95,p99,max ms | decision |
| --- | --- | --- | --- |
| `DH2_OPT_FX_PENDING_PATH_SET` | 42.9 / 21.652,42.401,58.017,96.843 | 41.9 / 21.181,43.804,61.433,90.689 | reject |
| `DH2_OPT_FX_SOURCE_READY_MEMO` | 43.3 / 20.847,41.550,61.557,97.564 | 42.7 / 20.722,41.962,62.111,95.315 | reject |
| `DH2_OPT_FX_OWNER_KEY_PERSISTENT` | 43.6 / 20.439,41.313,58.900,95.432 | 42.2 / 20.558,43.494,59.802,83.853 | reject, visible roster changed |
| `DH2_OPT_FX_SOUND_LOCK_BATCH` | 42.7 / 20.606,41.708,62.132,87.873 | 42.3 / 20.598,43.813,62.089,97.231 | reject |
| `DH2_OPT_AUDIO_ROUTE_PARAMETER_KEY` | 41.6 / 21.390,44.540,62.461,94.756 | 40.5 / 21.213,46.450,76.532,609.098 | reject, invalid roster |
| `DH2_OPT_VISIBILITY_QUERY_SCRATCH` | 42.4 / 21.177,43.089,58.953,95.870 | 42.9 / 20.612,41.744,60.788,87.520 | reject, diffuse residency changed |
| `DH2_OPT_MODEL_SOURCE_INDEX` | 43.0 / 20.791,42.093,60.311,102.317 | 42.9 / 20.489,41.201,62.949,79.961 | reject, p99 regressed |
| `DH2_OPT_PHYSICS_CAPTURE_FACTOR_CACHE` | 42.4 / 20.617,42.608,59.373,94.959 | 40.9 / 21.673,43.272,66.697,227.291 | reject, invalid roster |
| `DH2_OPT_FX_ACTIVE_INDEX` | 42.8 / 20.839,41.884,61.993,93.957 | 42.3 / 20.862,42.211,62.207,98.873 | reject |
| `DH2_OPT_FX_PLACEMENT_INDEX_PERSISTENT` | 43.5 / 20.131,41.547,56.946,90.885 | 42.2 / 21.101,43.146,62.067,116.470 | reject |

These ten rejected probes are absent from the validation switch list and their
temporary source branches were not retained. The next batch contains only
unmeasured candidates or newly audited paths, each with a separate prediction
and a separate control/candidate replay.



## 2026-11-28 isolated batch-next14 predictions

### Additional isolated predictions added after the original twelve

These two candidates are source changes only until the next debug executable is
built. Each will be replayed with its switch disabled and enabled from that
same executable. They are separate candidates even though they share the FX
file, so a gain or regression can be attributed to one change. The later
placement-index candidate is also queued for that next binary, bringing the
next validation list to fifteen switches. The timer scratch correction below
adds a sixteenth switch for the same next binary.

## 2026-11-28 timer scratch correction

The earlier cleanup introduced `timer_scratch` but left an undefined
`reuse_timer_scratch` reference and never supplied the retained scratch to the
next frame. `DH2_OPT_FX_TIMER_SCRATCH=1` now swaps the two state-owned vectors
before timer processing and returns the drained capacity to the scratch owner
afterward. Prediction before implementation is a 0.02--0.20 ms reduction in
`world_particle_state::advance` on active-timer frames and fewer transient
allocations, with identical timer order, callback results, graph ownership,
and retirement. The two preparation/restore scopes are recorded separately.
The implementation audit also requires restoration on every error exit from the
timer loop. A direct `?` before the restore scope would drop pending timers and
their ownership on a graph-preparation error, so that path cannot be retained
unless restoration is proven for both success and failure exits.

1. `DH2_OPT_FX_EVENT_COMPACT` targets `world_particle_state::update_chains`.
   The current expired-gameplay-event path calls `Vec::remove(index)`, shifting
   every later event after each retirement. The enabled path drains the vector
   into a survivor buffer, advances events in the same oldest-to-newest order,
   clears expired events in the same place, and restores the unvisited suffix
   on an error. Prediction: `update_chains` falls by 0.03--0.30 ms on frames
   with several retiring gameplay events, with no steady-frame cost when all
   events survive. Event order, RNG progression, error boundaries, gameplay
   notifications, and event resource release must remain identical.

The next debug binary keeps the unconditional baseline above and exposes the
twelve candidates listed below. Each candidate is run against a fresh control from
the same executable. The prediction is recorded before replay.

| candidate | affected function/system | prediction |
| --- | --- | --- |
| `DH2_OPT_FX_DYNAMIC_SLOT_INDEX` | `world_particle_state::sync_dynamic` and `advance` | Replace active-pool scans with the maintained entity-to-slot index. Expected reduction: 0.05--0.30 ms in FX publication/update on frames with dynamic owners. |
| `DH2_OPT_FX_SUB_EFFECT_COMPACT` | `world_particle_state::update_sub_effects` | Survivor-buffer compaction should remove repeated middle-element shifts. Expected reduction: 0.02--0.20 ms on frames with retiring sub-effects. |
| `DH2_OPT_FX_PRESENT_BORROW` | `usable_effects::publish` | Borrow the immutable owner key while checking active membership. Expected reduction: 0.02--0.20 ms and fewer temporary strings, with identical owner order and leases. |
| `DH2_OPT_FX_SNAPSHOT_INDEX` | `world_particle_state::sync_dynamic` | Build one owner/revision lookup for a changed snapshot. Expected reduction: 0.03--0.25 ms when many dynamic owners are retained. |
| `DH2_OPT_MODEL_QUERY_DIRECT` | `world_models::publish_poses` | Fill the authored model query directly from the already transformed bound. Expected reduction: 0.02--0.15 ms per pose publication with identical flags, range, and bounds. |
| `DH2_OPT_ATTACHMENT_RENDER_INDEX` | `equipment_attachment::Models::update` | Index arm render rows once per publication instead of scanning them per attachment. Expected reduction: 0.05--0.40 ms with identical arm selection and pose output. |
| `DH2_OPT_SHADOW_GATHER_CACHE` | `shadow_updates::collect` | Reuse caster-gather setup while camera and source revisions are unchanged. Expected reduction: 0.05--0.30 ms in shadow collection with identical caster and draw counts. |
| `DH2_OPT_PHYSICS_SCALE_BATCH` | `physics_scene::simulation::Phase::Profiles/Scale` | Prepare motion-space data under one world read lock. Expected reduction: 0.05--0.40 ms in `physics_frame` on body-heavy frames with identical factors, velocities, and wake flags. |

Candidates are retained only when the exact affected row, p50/p95/p99/max,
full frame, visible/diffuse/light counts, equipment markers, and resource
lifetime evidence all preserve the control. A prediction error beyond 30% is
treated as a model mistake and investigated before any retention.

The isolated validation worktree extends this batch to sixteen switches so the
Blink probes and the newly audited publish/timer probes are measured in the same
executable rather than being added to `main` prematurely. Their predictions are
deliberately small because they only change capacity growth, hit-record
construction, or state-owned scratch reuse:

`analysis/report-opt-batch.ps1` is the human-readable reducer for this batch. It
prints each arm's full-frame metrics, every CPU phase, every exact scope, loadout
markers, validity counts, and the paired deltas before any retention decision.

| candidate | affected function/system | prediction |
| --- | --- | --- |
| `DH2_OPT_BLINK_HIT_METADATA` | `blink::World::blink_breakable` | Reconstructing the already returned hit metadata should remove the witness lookup. Expected reduction: 0.01--0.08 ms per breakable check, with no change to material, entity, or damage admission. |
| `DH2_OPT_BLINK_RESERVE_BREAKABLES` | `blink::Runtime::new` and breakable collection | Reserve the small breakable-hit vector once. Expected reduction: 0.00--0.03 ms during the first breakable-heavy aim sequence, with identical hit order and lifetime. |
| `DH2_OPT_BLINK_RESERVE_HITS` | `blink::Runtime::new` and `World::sweep` | Reserve the reusable hit vector once. Expected reduction: 0.00--0.05 ms during the first shape-cast sequence, with identical hit records and no retained growth beyond the owner lifetime. |
| `DH2_OPT_BLINK_RESERVE_QUERY_OUTPUT` | `blink::World::sweep_all` | Reserve the caller output for the current hit count before extending it. Expected reduction: 0.00--0.05 ms on multi-hit sweeps, with identical output order and capacity lifetime. |

Each row still receives its own fresh control and one-switch candidate replay.
The defaults remain disabled until the exact scope and full moving workload
both pass the retention gate.

## 2026-11-28 next publish audit

The current source audit found a separate candidate outside the running
batch. In `usable_effects::publish`, each active entry currently scans all
`entity_placements` and recomputes `effect_owner_key` until it finds a matching
owner. A later switch-controlled implementation can prepare a borrowed owner
key index once for the publication pass, then resolve each active entry in
constant expected time. Prediction: lower the `usable_effects::publish` scope
by 0.05--0.60 ms when many active entity effects and placements coexist, with
no steady allocation after scratch capacity is established. The index must be
discarded at the end of the publication, preserve placement insertion order,
and leave source leases, active-effect ordering, transform revisions, and
retirement timing unchanged. `DH2_OPT_FX_PLACEMENT_INDEX=1` now implements
that prediction in the isolated worktree. Its build is separate from the
running fourteen-arm executable. The next debug batch will run its control and
candidate from one binary, record both index-build and index-update scopes,
and keep the change only when the full moving workload and all lifecycle counts
remain equal. The timer-scratch correction and additions-reserve probe bring the
current list to sixteen. The previously rejected entity-order candidate is not
part of that count.

## 2026-11-28 timer scratch correction

The earlier cleanup introduced `timer_scratch` but left an undefined
`reuse_timer_scratch` reference and never supplied the retained scratch to the
next frame. `DH2_OPT_FX_TIMER_SCRATCH=1` now swaps the two state-owned vectors
before timer processing and returns the drained capacity to the scratch owner
afterward. Prediction before implementation is a 0.02--0.20 ms reduction in
`world_particle_state::advance` on active-timer frames and fewer transient
allocations, with identical timer order, callback results, graph ownership,
and retirement. The two preparation/restore scopes are recorded separately.

## 2026-11-28 additions reserve probe

`usable_effects::publish` grows its additions vector from an empty allocation
even though the wanted-entry roster already provides a safe upper bound for
this publication. `DH2_OPT_FX_ADDITIONS_RESERVE=1` reserves that capacity once
for the pass. Prediction before implementation is a 0.00--0.08 ms reduction
on admission frames with several new effects and fewer growth reallocations,
with unchanged active-effect order, source leases, and retirement. The
candidate remains opt-in until its own scope and full moving-workload pair
confirms that the reserved capacity does not increase steady residency.

## Candidate switch lifecycle rule

The switch count is a build-planning minimum, not a retention mechanism. After
each batch, every switch is classified as accepted or rejected. Accepted code
loses its switch and becomes unconditional. Rejected code and its switch are
removed. Unmeasured switches are not carried into the next batch to inflate the
count. The next batch reaches ten or more only by adding newly predicted,
independently measurable candidates.

## 2026-11-30 batch-shadow-particle-next12 predictions

The successful debug compile after the rejected FX batch confirms the clean
baseline. This new batch contains twelve fresh source candidates. None of the
switches below is present in the previous rejected batches. Each candidate has
an unconditional timing scope around its changed operation, and each will be
replayed alone against a fresh all-off control from the same debug executable.

| switch | affected operation | prediction and invariants |
| --- | --- | --- |
| `DH2_OPT_RUNTIME_SYSTEMS_RESERVE` | `shadow_updates::collect_particle_casters` system roster | Reserve the grouped runtime-shadow roster from the published draw count. Expected reduction 0.01--0.10 ms on draw-heavy frames. Preserve system order, caster count, and shadow ownership. |
| `DH2_OPT_RUNTIME_SURFACE_RESERVE` | runtime shadow surface lists | Reserve each system's surface list from its first admitted draw. Expected reduction 0.01--0.08 ms. Preserve surface order, material identity, and resource lifetime. |
| `DH2_OPT_RUNTIME_MODEL_RESERVE` | runtime instance affine scratch | Reserve model-transform scratch from the draw instance count. Expected reduction 0.01--0.12 ms. Preserve every transform and culling result. |
| `DH2_OPT_RUNTIME_BOUNDS_RESERVE` | runtime transformed-bound scratch | Reserve bound scratch from the model count. Expected reduction 0.01--0.12 ms. Preserve bounds, clip masks, and draw admission. |
| `DH2_OPT_RUNTIME_CASTER_RESERVE` | runtime caster output | Reserve the caster roster from grouped systems. Expected reduction 0.01--0.10 ms. Preserve caster order, dynamic flags, and shadow counts. |
| `DH2_OPT_SHADOW_CASTER_RESERVE` | `shadow_updates::collect_model_casters` roster | Reserve model caster output from source count. Expected reduction 0.01--0.15 ms. Preserve source ordering and retired-placement filtering. |
| `DH2_OPT_SHADOW_SURFACE_RESERVE` | reusable model-surface scratch | Reserve from the largest authored source. Expected reduction 0.01--0.12 ms. Preserve flags, mesh selection, and scratch ownership. |
| `DH2_OPT_SHADOW_INSTANCE_RESERVE` | per-caster shadow-instance scratch | Reserve from authored surface count. Expected reduction 0.01--0.12 ms. Preserve draw order, source identity, and release timing. |
| `DH2_OPT_PARTICLE_STAGE_REF_CACHE` | `ParticleSystems::update_with_motion` Havok stage references | Compare moving-world and ocean-link identities before cloning unchanged `Arc`s. Expected reduction 0.01--0.20 ms per active Havok-stage frame. Preserve collision-map, owner, ocean-query, and stage teardown lifetimes. |
| `DH2_OPT_SHADOW_MODEL_INSTANCE_RESERVE` | `prepare_parallel_model_draws` per-layer instance output | Reserve model shadow-instance output from caster count. Expected reduction 0.01--0.12 ms. Preserve layer order and shadow counts. |
| `DH2_OPT_SHADOW_MODEL_RECORD_RESERVE` | `prepare_parallel_model_draws` per-bucket record output | Reserve model shadow records from runtime and authored caster counts. Expected reduction 0.01--0.12 ms. Preserve layer order and output records. |
| `DH2_OPT_SHADOW_MODEL_KEY_RESERVE` | `prepare_parallel_model_draws` radial-sort key output | Reserve model radial-sort keys from runtime and authored caster counts. Expected reduction 0.01--0.10 ms. Preserve sort keys and draw order. |

The validation contract remains one candidate at a time. A scope gain alone
does not retain a candidate. The candidate must also preserve the full
moving-workload frame tails, all-loadout markers, visibility and residency
counts, and resource lifetime evidence.

## 2026-11-28 idle-handoff audit result

The proposed idle-handoff list was rechecked against the current source before
being used as a future batch. These paths already contain unconditional pending
work gates and are therefore not new candidates. `equipment_admission::advance`,
`equipment_admission::publish_callbacks`, `runtime_entities::advance_frame`,
`entity_messages::finish_accepted`, `animation_effects::capture_accepted`,
`animation_effects::prepare`, `world_models::advance_after_materials`,
`dark_vision::update`, `script_spawner::update`, `melee::update`, and
`melee::finish_accepted` all return before their owner handoff when their
queues, receipts, or retirement work are empty. They are excluded from the next
candidate count. A future batch must use a materially different implementation
or a newly measured hot path.

## 2026-11-28 projectile and physics follow-up predictions

The next source audit found ten candidates outside the current sixteen-arm
executable. They are recorded before implementation so each can be added as
its own switch and measured against the same all-loadout moving control. None
is accepted or enabled yet.

| candidate | affected function/system | prediction and invariants |
| --- | --- | --- |
| `DH2_OPT_PROJECTILE_GRAVITY_CACHE` | `app/projectiles.rs::advance`, `PhysicsScene::projectile_gravity` | Resolve immutable projectile gravity once per accepted batch instead of taking a world read lock per projectile. Expected reduction: 0.05--0.30 ms on projectile-heavy frames. Preserve the exact gravity value, batch order, and frame-local lifetime. |
| `DH2_OPT_PROJECTILE_WATER_STATE_CACHE` | `physics_scene::projectiles::step_projectile` | Cache the witness water-trigger classification for one projectile step instead of querying it repeatedly. Expected reduction: 0.02--0.20 ms per hit-heavy frame. Invalidate on each step/body generation and preserve active, inactive, and pass-through-water decisions. |
| `DH2_OPT_PROJECTILE_TARGET_CLASS_CACHE` | `step_projectile::class_matches` | Resolve the target class chain once for player/NPC checks that currently traverse it independently. Expected reduction: 0.01--0.12 ms per contact-heavy frame. Preserve class inheritance, generation checks, and NPC rejection. |
| `DH2_OPT_PROJECTILE_IMPULSE_BODY_CACHE` | `step_projectile` contact impulse path | Snapshot target body flags while the existing projectile world read lock is held, avoiding a second acquisition after the ray query. Expected reduction: 0.03--0.25 ms on contact-heavy frames. Preserve static/keyframed gates and stale-body errors with frame-local data only. |
| `DH2_OPT_PROJECTILE_RUNTIME_SNAPSHOT` | `app/projectiles.rs::advance`, `update_trail` | Carry one borrowed runtime snapshot through trail update and movement instead of fetching the same projectile runtime twice. Expected reduction: 0.02--0.20 ms per active-flight batch. Preserve trail suspension, effect ownership, declaration arcs, impact state, and retirement. |
| `DH2_OPT_PHYSICS_ACTIVATION_BATCH` | physics activation publication | Coalesce contiguous body activation updates while preserving FIFO order and active/inactive boundaries. Expected reduction: 0.03--0.25 ms on activation-heavy frames. Preserve every wake/sleep notification and body lifetime. |
| `DH2_OPT_PHYSICS_CONTACT_CLASS_PREFILTER` | physics contact admission | Reject impossible contact classes before full contact dispatch while preserving authored filters and event order. Expected reduction: 0.02--0.20 ms on contact-heavy frames. Preserve all accepted contacts and damage/effect notifications. |
| `DH2_OPT_PHYSICS_TRIGGER_EVENT_BATCH` | trigger subscriber publication | Group repeated trigger subscriber lookups for one physics step while retaining authored subscriber order. Expected reduction: 0.02--0.18 ms on trigger-heavy frames. Preserve enter/leave/change order and subscriber lifetime. |
| `DH2_OPT_PHYSICS_WATER_BODY_SNAPSHOT` | water-body eligibility checks | Snapshot the eligible water-body set once per physics frame instead of rebuilding it for each water contact. Expected reduction: 0.02--0.20 ms during swimming/projectile water work. Preserve body generation, water transitions, and retirement. |
| `DH2_OPT_PHYSICS_CONTACT_IMPULSE_SCRATCH` | throwable nearest-contact loop | Reuse state-owned scratch for nearest-contact candidates rather than allocating a temporary vector per contact. Expected reduction: 0.01--0.12 ms on throwable/contact frames. Preserve nearest-point tie order, impulse magnitude, and scratch release on every error path. |

Every row requires exact function timing, calls, p50/p95/p99/max, worst-frame
timing, full-frame timing, and resource/fidelity counters in its own control
and candidate replay. A prediction miss greater than thirty percent is an
investigation trigger, not a reason to keep the candidate.

The original native audit narrows the safe boundaries. Projectile gravity may
be cached only as a frame-local scalar while each runtime keeps its authored
factor and sentinel. Water classification must preserve the inactive rejection
and active pass-through decisions in their original order. Target-class results
must be generation-checked and keep the player predicate before the NPC
predicate. Contact body flags may cross the query-to-impulse boundary only as
numeric generation-checked values. A runtime snapshot must end before a
pending delivery or retirement retry so simulation, RNG, damage, and FX are
never repeated.

The native physics audit also rejects unsafe broad batching. Activation and
deactivation callbacks are per-ID and resumable, trigger subscribers have a
fixed callback order, water queries create and destroy collectors around their
primary/fallback sequence, and contact impulse packets are cleared per
manifold. Any candidate that cannot preserve those cursors, orders, generation
checks, and error cleanup receives no implementation credit even if its broad
frame time improves.

## 2026-11-28 FX and particle follow-up predictions

The adjacent FX audit also found twelve source-grounded candidates outside the
current sixteen-arm executable. These remain prediction-only until a later
debug binary can expose one switch per row.

| candidate | affected function/system | prediction and invariants |
| --- | --- | --- |
| `DH2_OPT_FX_SOUND_OWNER_REUSE` | `world_particle_state::update_chains` and `advance` | Reuse the Arc-backed sound owner across active FX updates. Expected reduction: 0.02--0.30 ms on sound-heavy frames. Preserve audio object identity, notification order, playing IDs, leases, and teardown. |
| `DH2_OPT_FX_PENDING_START_SCRATCH` | `WorldParticleState::advance` pending-start drain | Swap a state-owned vector instead of taking and dropping a new vector per frame. Expected reduction: 0.01--0.15 ms on start-heavy frames. Preserve start order, error retirement, and slot/resource ownership. |
| `DH2_OPT_PARTICLE_FX_START_SCRATCH` | `ParticleSystems::take_fx_starts` | Reuse the drained FX-start vector between frames. Expected reduction: 0.02--0.20 ms when deliveries occur. Preserve every start's order, target, and ownership. |
| `DH2_OPT_PARTICLE_DRAW_RESERVE` | `ParticleSystems::publish_draws` | Retain draw and world-mesh capacities from the prior publication. Expected reduction: 0.05--0.35 ms on draw-heavy frames. Preserve system/slot order and level-pool residency. |
| `DH2_OPT_PARTICLE_STAGE_REF_CACHE` | `ParticleSystems::update_with_motion` | Compare moving-world and ocean Arc identities before cloning unchanged stage references. Expected reduction: 0.01--0.20 ms per Havok-stage frame. Preserve collision-map, owner, and ocean-query refresh lifetimes. |
| `DH2_OPT_PARTICLE_EVENT_START_SCRATCH` | `ParticleSystem::start_fx_events` | Retain per-event start scratch instead of allocating and dropping it for every FX event. Expected reduction: 0.02--0.15 ms during FX-event bursts. Preserve authored order, target selection, and queue lifetime. |
| `DH2_OPT_PARTICLE_DELIVERY_STAGE_INDEX` | `ParticleSystem::route_havok_events` | Build a receiver-to-stage index once per system update instead of linearly searching stages for each delivery. Expected reduction: 0.03--0.40 ms with many deliveries. Preserve duplicate-receiver first-match semantics, delivery order, and enqueue lifecycle. |
| `DH2_OPT_FX_FOV_ORDER_COMPACT` | `world_fov::Systems::update` | Compact expired FOV order rows once instead of repeated retain shifts. Expected reduction: 0.01--0.10 ms on FOV-retirement frames. Preserve sample order, pool release, and shutdown. |
| `DH2_OPT_FX_QUAD_ORDER_COMPACT` | `world_screen_quads::Systems::update` | Compact expired quad order rows once. Expected reduction: 0.01--0.12 ms on quad-retirement frames. Preserve draw order, blend state, and slot lifetime. |
| `DH2_OPT_FX_FADE_ORDER_COMPACT` | `world_screen_fades::Systems::update` and `finish_frame` | Compact expired fade order rows once. Expected reduction: 0.01--0.12 ms on fade-retirement frames. Preserve composition order, frame output, and slot lifetime. |
| `DH2_OPT_FX_LIGHT_PUBLICATION_INDEX` | `world_light_effects::LightSystems::publication` | Maintain allocated light-slot order instead of scanning the full retained pool. Expected reduction: 0.02--0.20 ms when few lights are active. Preserve publication order, disabled allocations, and shutdown/drain counts. |
| `DH2_OPT_FX_GROUP_WATER_CACHE` | `world_particle_state::start_groups` | Cache a group-start water admission result only when the point query is proven pure for identical position and frame. Expected reduction: 0.01--0.10 ms on multi-group starts. Drop the candidate if query scratch or ordering is observable. |

## 2026-11-29 batch-next10 predictions

This debug-only batch contains twelve independent switches. The two FX-start
scratch candidates are deliberately separate because one owns the manager-level
drain and the other owns each particle system's event queue. Each candidate has
an exact scope around the changed operation and will be replayed once disabled
and once enabled from the same executable. A candidate is retained only when
its exact scope moves in the predicted direction and the full moving workload,
worst-frame tails, fidelity counters, and resource-lifecycle counters are
unchanged or better.

| switch | affected operation | prediction |
| --- | --- | --- |
| `DH2_OPT_FX_SOUND_OWNER_REUSE` | FX sound-owner publication | Reduce sound-heavy exact scope by 0.02--0.30 ms per frame while preserving owner identity, notification order, leases, and teardown. |
| `DH2_OPT_PROJECTILE_GRAVITY_CACHE` | projectile batch gravity lookup | Reduce projectile-heavy scope by 0.05--0.30 ms by removing repeated immutable world reads while preserving scalar value, order, and frame-local lifetime. |
| `DH2_OPT_PROJECTILE_WATER_STATE_CACHE` | projectile water witness classification | Reduce hit-heavy scope by 0.02--0.20 ms while preserving active, inactive, and pass-through decisions. |
| `DH2_OPT_PROJECTILE_TARGET_CLASS_CACHE` | projectile target class checks | Reduce contact scope by 0.01--0.12 ms while preserving inheritance, generation checks, and rejection order. |
| `DH2_OPT_PROJECTILE_IMPULSE_BODY_CACHE` | projectile contact body flags | Reduce contact scope by 0.03--0.25 ms while preserving static/keyframed gates and stale-body errors. |
| `DH2_OPT_PARTICLE_ALPHA_SCRATCH` | particle draw alpha scratch | Reduce draw publication by 0.01--0.10 ms while preserving underwater ordering and pool release. |
| `DH2_OPT_PARTICLE_FX_START_SCRATCH` | manager FX-start drain | Reduce delivery bursts by 0.02--0.20 ms while preserving start order, targets, and ownership. |
| `DH2_OPT_PARTICLE_EVENT_START_SCRATCH` | per-system FX-event scratch | Reduce event bursts by 0.02--0.15 ms while preserving authored order, target selection, and queue lifetime. |
| `DH2_OPT_PARTICLE_DELIVERY_STAGE_INDEX` | Havok receiver-to-stage lookup | Reduce delivery-heavy scope by 0.03--0.40 ms while preserving duplicate-receiver first-match semantics and delivery order. |
| `DH2_OPT_PARTICLE_STAGE_REF_CACHE` | unchanged particle stage Arc references | Reduce Havok-stage updates by 0.01--0.20 ms while preserving collision-map, owner, and ocean refresh lifetimes. |
| `DH2_OPT_FX_PENDING_START_SCRATCH` | deferred FX-start vector | Reduce start-heavy frames by 0.01--0.15 ms while preserving order, error retirement, and slot ownership. |
| `DH2_OPT_PARTICLE_DRAW_RESERVE` | particle draw/world-mesh capacities | Reduce draw-heavy publication by 0.05--0.35 ms while preserving system order, output counts, and pool residency. |

The completed 20-arm report rejected all of its candidates. In particular,
`DH2_OPT_PROJECTILE_GRAVITY_CACHE` had invalid residency counts,
`DH2_OPT_PROJECTILE_IMPULSE_BODY_CACHE` regressed FPS and p95, and the target
class and water caches worsened tail timing. Those four switches were removed
from the source and will not be retested. The current ten-arm batch keeps the
eight untested FX/particle candidates above and adds these two new predictions.

| switch | affected operation | prediction |
| --- | --- | --- |
| `DH2_OPT_FX_FOV_ORDER_COMPACT` | FOV order removal during update/clear | Reduce retirement-heavy exact scope by 0.01--0.10 ms by reusing state-owned order scratch, preserving registration order, slot release, and shutdown. |
| `DH2_OPT_FX_QUAD_ORDER_COMPACT` | screen-quad order removal during update/clear | Reduce retirement-heavy exact scope by 0.01--0.12 ms by reusing state-owned order scratch, preserving draw order, blend state, and slot release. |
## 2026-11-29 batch-next20 decision record

The same debug executable ran one control and one candidate arm for every
candidate. The moving workload walked the fixed Edge of the World route with
the complete implemented loadout, audio enabled, fixed simulation frames, and
the existing residency and equipment gates. All accepted comparisons had
matching visible, diffuse, equipment, and marker counts. The per-system report
also recorded p50, p95, p99, maximum frame time, worst-frame phase breakdowns,
and exact scoped function timings.

No candidate met the retention contract. The FX membership-borrow arm was the
largest frame result, with a 1.6 FPS pair delta and lower tail metrics, but its
exact `usable_effects::publish::present_membership` scope improved by only
0.0004 ms per frame against a 0.02--0.20 ms prediction. That is a prediction
miss and the apparent tail gain was dominated by a control outlier, so it was
rejected. The timer-scratch, placement-index, attachment-index, and projectile
water arms lacked a valid inner scope for the changed operation. The remaining
valid arms either regressed FPS or worsened p95/p99/max timing. Three arms also
had resource-count mismatches and were invalid regardless of frame timing.

All twenty tested implementations and switches were removed. Their source
files now contain the pre-batch behavior plus only the general scope recorder.
The next batch must add new candidates with a scope around the exact changed
operation before any build is started.

## 2026-11-29 FX empty-queue gates

These three source-only probes skip dispatch loops after their existing queue
drain has proven that no work is pending. They do not alter queue ownership,
ordering, error handling, or resource teardown. Each has an independent switch
and scope so the debug batch can compare a disabled and enabled arm from the
same executable.

| switch | exact scope | prediction and invariants |
| --- | --- | --- |
| `DH2_OPT_FX_GAMEFLOW_EMPTY_GATE` | `fx_graphs::poll_gameflow_dispatch` in `FxGraphInstances::poll_gameflow` | Avoid the notification-to-runtime nested loop when the mailbox swap is empty. Expected reduction: 0.005--0.05 ms on frames without objective updates. Preserve mailbox drain, runtime order, `collect` calls, and gameflow resource lifetime. |
| `DH2_OPT_FX_SPAWN_EMPTY_GATE` | `fx_graphs::poll_spawn_dispatch` in `FxGraphInstances::poll_spawns` | Avoid the spawn-reply loop when the spawner result swap is empty. Expected reduction: 0.005--0.05 ms on frames without completed spawns. Preserve receipt routing, reply order, error reporting, and pending-spawn retirement. |
| `DH2_OPT_FX_PENDING_START_EMPTY_GATE` | `world_particle_state::pending_start_dispatch` in `WorldParticleState::advance` | Avoid taking and iterating the deferred-start vector when it is empty. Expected reduction: 0.005--0.04 ms on steady-state frames. Preserve start order, shared RNG consumption, slot ownership, error retirement, and all deferred-start lifetimes. |

## 2026-11-29 batch-fx-projectile-shadow-next12 predictions

This is the current debug-only batch. Every switch is default-off in the source and is enabled alone for its candidate arm. The control arm keeps every current-batch switch disabled. Each pair uses the same executable, moving route, full implemented loadout, six timeline windows, exact scope recorder, worst-frame tails, and resource/fidelity counters.

| switch | exact affected operation | prediction before measurement | invariants |
| --- | --- | --- | --- |
| `DH2_OPT_FX_GAMEFLOW_EMPTY_GATE` | `FxGraphInstances::poll_gameflow` dispatch loop | Skip an already-drained gameflow mailbox, expected 0.005--0.05 ms on idle objective frames | Preserve mailbox drain, runtime order, collect calls, and gameflow lifetime |
| `DH2_OPT_FX_SPAWN_EMPTY_GATE` | `FxGraphInstances::poll_spawns` dispatch loop | Skip an already-drained spawner result queue, expected 0.005--0.05 ms on idle spawn frames | Preserve receipt routing, reply order, errors, and pending-spawn retirement |
| `DH2_OPT_FX_PENDING_START_EMPTY_GATE` | `WorldParticleState::advance` deferred-start dispatch | Skip taking and iterating an empty pending-start vector, expected 0.005--0.04 ms on steady-state frames | Preserve start order, shared RNG use, slot ownership, error retirement, and deferred-start lifetime |
| `DH2_OPT_FX_COMPLETED_DRAIN_GATE` | `WorldParticleState::advance` completed callback drain | Skip an empty completed-callback drain, expected 0.005--0.05 ms when no callbacks complete | Preserve callback order and resource release |
| `DH2_OPT_FX_ACTOR_COMPLETED_DRAIN_GATE` | `WorldParticleState::advance` actor-completed drain | Skip an empty actor-completed drain, expected 0.005--0.05 ms when no actor callbacks complete | Preserve actor completion order and retirement |
| `DH2_OPT_FX_ENTITY_ORDER_RETAIN_GATE` | `WorldParticleState::advance` entity-order cleanup | Skip retain when admission and retirement did not change the order, expected 0.05--0.25 ms on stable FX frames | Preserve authored entity order, retirement order, and removal cleanup |
| `DH2_OPT_WORLD_SHADOW_BOUNDS_CACHE` | `world_models::shadow_bounds_prepare` transformed caster bounds | Reuse unchanged transformed bounds, expected 0.20--0.80 ms on stable shadow frames | Invalidate on descriptor, pose, scale, flags, visibility, geometry, and caster retirement changes |
| `DH2_OPT_PROJECTILE_GRAVITY_CACHE` | `Projectiles::advance` active-flight gravity lookup | Reuse one immutable gravity scalar per advance, expected 0.05--0.30 ms on projectile-heavy frames | Preserve exact integration order, gravity value, and frame-local lifetime |
| `DH2_OPT_PROJECTILE_RUNTIME_SNAPSHOT` | `Projectiles::advance` runtime and trail handoff | Avoid a duplicate runtime lookup, expected 0.02--0.20 ms per active-flight batch | Preserve trail suspension, declaration ownership, impact state, and retirement |
| `DH2_OPT_PROJECTILE_WATER_STATE_CACHE` | `PhysicsScene::step_projectile` water-hit filtering | Reuse the witness water classification within one step, expected 0.02--0.20 ms on hit-heavy frames | Preserve inactive rejection, active pass-through, contact effects, and body-generation behavior |
| `DH2_OPT_PROJECTILE_TARGET_CLASS_CACHE` | `PhysicsScene::step_projectile` target hierarchy checks | Resolve the target class chain once, expected 0.01--0.12 ms on contact-heavy frames | Preserve inheritance, generation checks, player-before-NPC order, and NPC rejection |
| `DH2_OPT_PROJECTILE_IMPULSE_BODY_CACHE` | `PhysicsScene::step_projectile` contact impulse body flags | Reuse body flags captured with the selected hit, expected 0.03--0.25 ms on contact-heavy frames | Preserve body identity, stale-body errors, static/keyframed gates, and impulse magnitude |

A prediction miss above thirty percent triggers investigation. Retention requires the affected scope to move in the predicted direction, shared scopes and worst-frame tails to remain non-worse, and all resource, loadout, and fidelity counters to match.

## 2026-11-30 batch-fx-projectile-shadow-next12 result

The corrected rerun used the diagnostics-on moving workload, the complete
implemented loadout, matched control and one-switch candidate arms, and the
last six gameplay timeline windows. One candidate passed the full retention
gate. `DH2_OPT_FX_COMPLETED_DRAIN_GATE` reduced its exact callback scope by
0.003058 ms per frame, increased FPS by 1.0, reduced p50 by 0.520 ms, p95 by
0.862 ms, p99 by 5.322 ms, and reduced the maximum frame by 61.805 ms. Counts,
equipment markers, and worst-frame-tail validation remained valid. Its empty
completion drain is now unconditional and its switch was removed.

The other eleven candidates were removed after the same valid paired run.
Their exact scopes either failed to improve or their full-frame and worst-frame
timings regressed. The rejected switches and their source branches were
deleted. The report is `artifacts/blink-pair12-report.txt`.

## 2026-11-30 blink and particle reserve predictions

The next debug batch contains ten new default-off candidates. Each has a
separate scope and is measured alone against a fresh control from the same
debug executable. These changes only alter owned vector capacity preparation.
They preserve element order, output contents, and owner lifetimes.

| candidate | exact scope | prediction before measurement |
| --- | --- | --- |
| `DH2_OPT_BLINK_RESERVE_HITS` | `blink::runtime_hits_reserve` | Reserve the reusable runtime hit vector once, expected 0.00--0.03 ms reduction during first aim queries with unchanged hit order and lifetime. |
| `DH2_OPT_BLINK_RESERVE_CONTACTS` | `blink::runtime_contacts_reserve` | Reserve retained Blink contact scratch, expected 0.00--0.02 ms reduction on active blink frames with identical contact output. |
| `DH2_OPT_BLINK_RESERVE_BREAKABLES` | `blink::breakables_reserve` | Reserve the breakable-hit list for the component lifetime, expected 0.00--0.03 ms on breakable aim paths with identical admission and retirement. |
| `DH2_OPT_BLINK_RESERVE_SWEEP_HITS` | `blink::sweep_hits_reserve` | Avoid first sweep hit-vector growth, expected 0.00--0.04 ms on the first shape cast with identical sorted hits. |
| `DH2_OPT_BLINK_RESERVE_SWEEP_ALL_HITS` | `blink::sweep_all_hits_reserve` | Avoid multi-hit sweep growth, expected 0.00--0.04 ms on breakable and mantle casts with identical hit order. |
| `DH2_OPT_BLINK_RESERVE_QUERY_OUTPUT` | `blink::sweep_output_reserve` | Reserve caller output before extending sweep results, expected 0.00--0.04 ms on multi-hit casts with unchanged output contents. |
| `DH2_OPT_PARTICLE_DRAW_RESERVE` | `particle_systems::draw_reserve` | Reserve the particle draw list from current capacity, expected 0.00--0.10 ms on draw-heavy publication with unchanged draw order. |
| `DH2_OPT_PARTICLE_WORLD_MESH_RESERVE` | `particle_systems::world_mesh_reserve` | Reserve world-mesh publication capacity, expected 0.00--0.08 ms on model-particle frames with unchanged mesh ownership. |
| `DH2_OPT_PARTICLE_EVENT_START_SCRATCH` | `particle_system::event_start_scratch` | Reserve per-event start scratch, expected 0.00--0.06 ms during event bursts with unchanged start order and queue lifetime. |
| `DH2_OPT_PARTICLE_FX_START_RESERVE` | `particle_system::fx_start_reserve` | Reserve the manager FX-start output for the event count, expected 0.00--0.06 ms during event bursts with unchanged target ownership. |

## 2026-11-29 valid debug batch result and next candidates

The reserve-only Blink and particle batch was measured against a fresh control on the full moving route with the complete implemented loadout. All ten candidates were rejected. The report is `artifacts/blink-pair10-report.txt`. Every candidate either regressed the worst frame, failed the affected exact-scope rule, changed validation counts, or regressed full-workload FPS. No reserve candidate was retained and no switch remains in source.

The next batch targets different mechanisms and does not repeat the rejected reserve changes.

| Switch | Exact scope | Prediction and invariant |
|---|---|---|
| `DH2_OPT_FX_EVENT_COMPACT` | `world_particle_state::event_compact` | Compact retired gameplay-event entries after the update pass, reducing repeated middle-element shifts during retirement-heavy frames. Preserve event order, RNG order, callbacks, and retirement timing. |
| `DH2_OPT_FX_SUB_EFFECT_COMPACT` | `world_particle_state::sub_effect_compact` | Defer retired sub-effect removals and remove them in reverse index order, reducing repeated vector shifts. Preserve child update order, cleanup, and resource release. |
| `DH2_OPT_FX_GROUP_WATER_CACHE` | `world_particle_state::group_water_cache` | Reuse the pure water-admission result across groups in one start operation. Reduce repeated point queries while preserving group admission and query lifetime. |
| `DH2_OPT_FX_PENDING_START_SCRATCH` | `world_particle_state::pending_start_scratch` | Reuse the deferred-start vector capacity between frames. Preserve start order, shared RNG use, error retirement, and slot ownership. |
| `DH2_OPT_PARTICLE_DELIVERY_STAGE_INDEX` | `particle_system::delivery_stage_index` | Build a receiver-to-stage index for one Havok delivery pass instead of linearly scanning stages for each delivery. Preserve first-match duplicate semantics, delivery order, and queue ownership. |
| `DH2_OPT_FX_FOV_ORDER_COMPACT` | `world_fov::order_compact` | Defer FOV order removals and compact once per update. Preserve registration order, pool release, and samples. |
| `DH2_OPT_FX_QUAD_ORDER_COMPACT` | `world_screen_quads::order_compact` | Defer screen-quad order removals and compact once per update. Preserve draw order, blend state, and slot lifetime. |
| `DH2_OPT_FX_FADE_ORDER_COMPACT` | `world_screen_fades::order_compact` | Defer screen-fade order removals and compact once per update. Preserve composition order, frame output, and slot lifetime. |
| `DH2_OPT_FX_LIGHT_PUBLICATION_INDEX` | `world_light_effects::publication_index` | Publish allocated light slots from a maintained sorted index instead of scanning every slot. Preserve ascending slot order, disabled allocations, and shutdown behavior. |
| `DH2_OPT_FX_SOUND_EMPTY_GATE` | `world_particle_state::sound_empty_gate` | Skip the sound-system update and clone when an FX chain has no sound head. Preserve sound chain admission, playback, and teardown. |

Each candidate is independently switch-controlled. The batch is valid only when exact-scope timing, full-frame timing, worst-frame tails, counts, and lifecycle markers all remain valid.

## 2026-11-29 corrected FX compaction and indexing batch result

The second ten-candidate debug batch used unconditional exact-scope instrumentation in both control and candidate arms. Counts and full loadout markers were valid. All ten candidates were rejected by the retention gate.

- `DH2_OPT_FX_EVENT_COMPACT` worsened the exact scope by 0.000498 ms per frame and regressed the worst frame.
- `DH2_OPT_FX_FADE_ORDER_COMPACT` worsened the exact scope by 0.000152 ms and regressed the worst frame.
- `DH2_OPT_FX_FOV_ORDER_COMPACT` worsened the exact scope by 0.000152 ms. Full tails were preserved, but the affected scope did not improve.
- `DH2_OPT_FX_GROUP_WATER_CACHE` improved its exact scope by 0.000088 ms, but regressed FPS by 0.3 and the worst frame by 31.395 ms.
- `DH2_OPT_FX_LIGHT_PUBLICATION_INDEX` failed lifecycle/count validation and regressed FPS and the worst frame.
- `DH2_OPT_FX_PENDING_START_SCRATCH` worsened the exact scope by 0.016080 ms and regressed FPS and the worst frame.
- `DH2_OPT_FX_QUAD_ORDER_COMPACT` improved its exact scope by 0.000153 ms, but regressed FPS and the worst frame.
- `DH2_OPT_FX_SOUND_EMPTY_GATE` improved its exact scope by 0.002940 ms, but regressed FPS and the worst frame by 45.769 ms.
- `DH2_OPT_FX_SUB_EFFECT_COMPACT` worsened the exact scope by 0.010073 ms and regressed FPS and the worst frame.
- `DH2_OPT_PARTICLE_DELIVERY_STAGE_INDEX` worsened the exact scope by 0.068669 ms and regressed FPS and the worst frame.

No switch from this batch remains in source or the candidate ledger. The original reserve batch and this FX compaction/index batch are separate rejected sets. The report is `artifacts/blink-pair10-report.txt`.

## 2026-11-30 batch-shadow-particle-next12 results

The debug moving benchmark completed with the full 12-item loadout and offscreen host. Two changes were retained permanently because their exact scope improved and full-workload FPS and tails were preserved. `DH2_OPT_SHADOW_CASTER_RESERVE` improved its exact scope by 0.030700 ms/frame, raised FPS by 0.4, and reduced p50/p95/p99/max frame time by 0.404/0.380/0.812/7.149 ms. `DH2_OPT_SHADOW_INSTANCE_RESERVE` improved its exact scope by 0.009492 ms/frame, raised FPS by 0.3, and reduced p50/p95/p99/max frame time by 0.342/0.382/1.466/5.843 ms. Their reserves are now unconditional and their switches are removed.

The other ten candidates were rejected and removed from source and the active harness. Rejections were based on worst-frame or FPS regressions, affected-scope non-improvement, or count validation failure. No release build was used.
