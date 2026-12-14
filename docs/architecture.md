# Architecture and maintenance

The desktop client and diagnostic executables use one library: a format parser
or original engine rule is compiled once. The `game` feature adds Bevy
integration; asset inspection and CPU rules compile without it. `Cargo.toml`
lists executables explicitly so helper modules cannot become programs.

| Location | Responsibility |
| --- | --- |
| `src/assets/` | Read installed indices, archives, shader caches and original file formats; locate the installation and resolve native level companions. |
| `src/rendering/` | Original material, model, light, image demand and render-state rules as CPU data. |
| `src/rendering/bevy_backend/` | Bevy resources, GPU buffers, pipelines, depth, exposure and shadow passes. |
| `src/visibility/` | Tome spatial, cell, portal, coverage and caster algorithms. |
| `src/gameplay/` | Game clocks, navigation, collision queries and entity runtime. |
| `src/platform/` | Read original user settings, task scheduling and profiling. |
| `src/app/` | Compose systems, own scene state, load a level, prepare materials, stream assets, accept input and publish UI/diagnostic adapters. Domain owners remain behind explicit state bridges. |
| `src/savegame/` | Native save format/document/state boundaries and save/load phase contracts; it owns no live gameplay registry or resource cache. |
| `src/bin/` | Executable entry points and command-line inspection reports, including private native slot/profile inspection. |
| `assets/shaders/` | Rewrite-authored WGSL embedded in the executable. |

`tests/fixtures/` holds synthetic numerical vectors measured from the original,
with no game assets. Private captures live under ignored `artifacts/`.

## Naming

Game behaviour is the default; do not prefix names with `native_` or `original_`.
Mark integration and deliberate departures explicitly (`bevy_backend/` owns host
renderer integration; `debug_` and `approximate_` name deviations). A renamed
file is not evidence of parity. `FUN_...` addresses belong in comments and docs,
not API names.

## Main world and render world

Bevy 0.19 has a simulation (main) world and a separate render world because GPU
preparation may run on a render thread. Extraction transfers a frame-stamped
read-only view; the renderer never borrows mutable gameplay resources.
"Host" in old comments means the rewrite's Bevy side, not a network host.

Moving-body particle collision is the case that keeps this boundary honest. The
original reads Havok state directly because effects and gameplay share the
engine owner; the rewrite still materialises an `Arc<MovingWorld>` snapshot for
`simulate_effects` even though that system already runs in the main app's
`PostUpdate` after physics. Removing that duplicate is pending work. The
pending pose vector belongs to `ModelMotionBindings`; there is no separate pose
queue between physics and model publication.

## Dependency rules

Application modules may compose all subsystems. Shared parsers and CPU rules must
not depend on application state or the executable. Bevy integration belongs in
`bevy_backend/` or feature-gated adapters. Keep archive IO out of per-frame
queries: resolve immutable resources at startup and stream through the workers.
Do not create crates merely to mirror folders; original format and renderer
metadata legitimately cross-reference within this library.

Shared application state is private to `app/`; siblings use only parent-visible
types. Put new coverage beside the owning algorithm. Preserve source-backed
numeric behaviour when moving code — a structural change must not quietly
change a material default or a renderer algorithm.

Machinery asset bindings live in `assets/entities/machinery.rs`; compressed
shape mass lives in `assets/physworld/mass.rs`; both read the shared catalog.
`gameplay/machinery.rs` evaluates motor commands, `gameplay/rigid_body.rs` owns
mass frames and pose integration, and `gameplay/constraint_solver/` owns solver
phases and coupled rows. `gameplay/machinery_world.rs` owns bodies, pivots,
hinge limits, friction and motor history; `app/machinery.rs` advances it from
clock groups 3 and 4 and queues pose deltas before transform propagation.
`gameplay/deactivation.rs` is the stillness check, `gameplay/entity_lod.rs` the
view-distance LOD that freezes constraints at level 6+. `app/model_motion.rs`
publishes body deltas to geometry, visibility and both shadow-bound sources and
propagates `bindInfo` children from their nearest moved ancestor.

Scripted machinery reads motion-only scenes in `assets/entities/scene_motion.rs`
and evaluates curves in `gameplay/motion_curve.rs`; `gameplay/scene_motion.rs`
gates playback on the authored loading events, variables and relays. Physics and
scripted motion share the `app/model_motion.rs` handoff. Unsupported assembly
recipes produce diagnostics rather than substitute animation.

## Installed resources

`assets::installation::game_base` uses a `DH2_GAME_BASE` override or Steam
manifests for AppID 403640. The catalog retains native override ordering.
`assets::level::LevelResources` resolves an exact world resource or unambiguous
stem to its entities, Tome and compiled physics; ambiguous companions error.
There is no production fallback to `artifacts/`; client shaders are embedded so
launch is independent of the working folder. Never distribute archive contents,
original shaders, decompiled code or executable bytes.

## D3D12 shader builds

Cargo runs `shader_build/main.rs` for the Windows game feature. Building the
library requires no adapter, game archive, level list, gameplay capture or
previous bytecode. The build uses the same Naga and Naga Oil versions as the
renderer. `shader_build/host.rs` covers the engine and indirect validation
programs. The WGSL in `shader_build/effect_stack` and `shader_build/ui` comes from Bevy Post Process and Bevy UI Render 0.19.1 under their included licenses. Keep these files synchronized on upgrades.

A standalone WGSL file in `assets/shaders` with an inferred layout and a single
vertex/fragment pair or compute entries is picked up by the build. Declare
multi-file programs, explicit layouts, custom stage pairings and override
domains in `shader_build/inventory.rs`. Put shared source generation in
`src/rendering/bevy_backend/shader_sources.rs`. The material program table in
`src/rendering/material_surface/program.rs`
supplies both the renderer and the build with their stage switches. Cargo
enumerates every row and shares stages for programs with identical interfaces.
Register changes to mesh and depth interfaces in `shader_build/composed.rs`.
Place all entry points in WGSL files, including those used for diagnostics.
The checks in `coverage.rs` reject inline stages, undeclared literal stage names,
missing entries and overrides per source, unknown switches and direct pipeline
constructor calls in the rewrite. They cannot infer legal combinations
from arbitrary Rust control flow. The build also checks entry points in vendored Bevy render, core pipeline, PBR, UI and post-processing sources. Optional engine passes that the client does not use are listed in `check_host`.

The build directory contains `inventory.txt` and `shaders.dxil`. Rows identify
the family, entry points, layout, switches and stage hashes. Inferred layouts
are written out in full. Cargo rejects two different stage pairs for the
same inputs. In a layout, `/` separates groups, `-` skips a binding, and
`+` reserves immediate constants. Uniforms use `b` (static) or `d` (dynamic).
`s` is a sampler, `t` a read-only resource and `u` a writable resource.
Uppercase `T` and `U` indicate dynamic storage offsets. Fixed-function
raster, depth and blend changes can share stage hashes. Each compiled blob is
verified against the packed lookup table before Cargo links the executable.
Rebuilding reuses verified DXIL for unchanged inputs within the same compiler
directory. Only the build uses those files.

At pipeline creation the backend uses Naga's HLSL output, stage and entry
point as a BLAKE3 key into the embedded index. This still incurs WGSL/IR
processing and D3D12 pipeline creation costs. The driver owns native GPU
code generation. Missing records return a linkage error with the requested
hash. The client cannot invoke DXC, FXC or write new records. Session logs
count bytecode hits and misses at exit. `DH2_DEBUG_LOAD_TIMING=1` also reports
the counts at scene readiness. Setting `DH2_DEBUG_SHADER_MISS_DIR` to an
existing directory writes only the failing HLSL for diagnosis. The build
never reads that directory.

The Bevy patch enables wgpu’s `std` feature so worker threads have independent
error scopes. On Windows the Bevy queue checks each pipeline immediately for validation
and internal errors before publishing its handle. A failed queued pipeline
stays unavailable and its draw is skipped. Alpha and hair batches stay in
the ordinary transparent pass until the replacement passes are ready.
Device loss and memory exhaustion still reach the device error handler.
Immediate wgpu pipelines outside Bevy's queue use the device error handler
directly.

## Level loading

`app::loading_screen` coordinates bootstrap, map acquisition, the loading movie
and play. `app::level_prepare` and `app::scene_preparation` acquire on a worker;
`app::level_lifetime` releases after render acknowledgement. `crate::loading`
collects every subsystem: startup reads are recorded by kind, post-start work
opens and completes a named gate, and the level is ready only when all gates
close. Never read installed resources lazily during play. See
[loading.md](loading.md) for evidence and measurements;
`DH2_DEBUG_LOAD_TIMING=1` prints the per-kind coverage table.

## Verification

```powershell
cargo check --locked --all-targets --features game
cargo clippy --locked --all-targets --features game
.\build-game.ps1
```

`cargo test --locked` runs the small library suite; `--ignored` cases need an
installation, a private capture or a GPU. Final visual and play confirmation
belongs to the user. Build output, measurements and private comparisons stay in
ignored `artifacts/`.

## Third-party patches

Patched crates live in `vendor/` with notes, purpose and validation. Retain
licenses, compare against the matching upstream release before upgrading, and
rerun GPU and numeric checks. Never edit the Cargo registry cache. Keep original
game logic in project code; patches cover only hooks, GPU layouts and lifecycle.
The winit, DX12-HAL allocator and Naga texture-query patches each carry a numeric
or readback check.

## Player locomotion

`gameplay/player/` ports the first-person player in the game's stage order
(FUN_1408ad260): input on simulated frames only, ground/ceiling queries,
controller → state machine → camera and FOV, physics step, view. The step uses
the player clock group's whole 1/120 s ticks.

`controller.rs` turns IN_GAME bindings into held/pressed/toggled masks, move and
look input. `states.rs` runs the rule table and the Running, Sneaking,
Sprinting, Jumping, Falling, Sliding, Slipping, AutoCrouch, Catfall, Mantle and
Vault states, with Leaning beside them. `physics.rs`, `character_proxy.rs`,
`simplex_solver.rs` and `shape_cast.rs` port the proxy, surface constraints and
cast/closest-point kernels. `camera.rs`, `body.rs` and `animation.rs` drive the
`camera_jnt` view, loco anim tree and lean offsets. Measured against the game:
run 4.14 m/s, jump apex 1.500 m, fall 29.43 m/s², eye 1.678 m standing and
1.010 m sneaking; the port matches within idle bob. WallCrouch's sensor is
disabled by installed data and the state stays unreachable.

Open: non-midnight velocity term, vault LCG seed, animBasic command timing and
lean's post-step position target are traced but not finalised.

## Background materials and fog routing

Placed props and world surfaces use the installed HDR reflection cubemaps and
diffuse probes. `dh2_reflection.wgsl` evaluates the Ward lobe, parallax
correction and luminance factors; the per-object SH record carries its probe and
gain and updates with model motion. `assets/level.rs` resolves probe networks in
the exact world directory. Alternate-capture weather blending and the 512-probe
residency mode are separate work.

`material_surface::Program` separates `arkVista` (lightmap BRDF, sun from
environment globals) from ordinary layered materials. `atm/worldDistanceFog/
arkInteriorVolume` writes signed depth with additive blending into the fog
target and is excluded from forward submission by program class. `rendering/fog`
owns the fog equations and lookup history; `bevy_backend/fog_scene` submits
interior geometry, local-light scattering and the composition. Water colour,
ocean and underwater sequences live under `rendering/water`, `rendering/ocean`
and their `bevy_backend` owners. Sky and clouds use `dh2_sky.wgsl`; the sun
sprite, bloom, lens dirt and tone mapping have their own producers and shaders.

## App composition and gameplay owners

`app/` composes the subsystems. `physics_scene` owns the trigger and component
lifecycle and is the single collision world for render views. `runtime_entities`
prepares and constructs projectiles and breakables; `physics_scene` supplies
their typed lifecycle and frame driver. `entity_removal` advances the one managed
removal batch, and level shutdown drains every worker. Damage, health, powers,
mechanics and the HUD each compose existing collision, damage, FX and audio
owners rather than creating a second copy.

`app/ai_world` prepares the authored default and section-world demand through the
same factory as placed objects; `gameplay/ai_world` holds manager state. These
startup dependencies do not implement NPC behaviour, which remains the largest
open area, alongside saves, missions and parts of lighting and animation.
