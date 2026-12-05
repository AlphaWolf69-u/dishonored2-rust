# Resource parity ledger

## Owned equipment admission lifetime (2026-12-02)

- `ported:` session inventory rehydration retains metadata for every owned weapon and power, but full descriptor, animation, model, material and FX leases are admitted only for the item occupying an authored slot.

## Diffuse image residency lifetime (2026-12-02)

- `ported:` common/shared images and explicit inline views remain available at scene admission.

## Ocean CPU result residency (2026-11-21)

- `host:` `140304c40` maps the selected completed GPU staging slot and writes the initialized prefix once into the shared CPU result ring.

## Throwable launch and contact lifecycle (2026-11-21)

- `host:` placed Throwable components now enter the normal rigid Initialize/Start path, acquire their authored body and material resources, and retire through the existing Stop/Deinitialize/release callbacks.

## Particle collision query storage (2026-11-21)

- `host:` `140fc1370` / `140fe3360` run the static collision pass and visit ordered mesh leaves.

## Animated collision, breakable handoff and player FX (2026-11-21)

- `host:` unconstrained keyframed PhysicsSystems use every authored RAG6 row.

## Pickup ambience, animated collision and damage HUD (2026-11-20)

- `host:` successful collection withdraws the actor's placed looping events from the existing Audio object.

## Destruction requests and retirement (2026-11-20)

- `ported`: `140c85860`/`140c88590` update a moved static body's packed bounds, wake overlaps at the old and new positions and post the existing transform signals.

## Loot attachments, contact damage and particle mesh passes (2026-11-20)

- **Ported.** `140624300` admits a bolt on a Pickable with a started Loot component when the contact material and approach angle allow it.

## Pickup completion, destruction dispatch and traversal recording (2026-11-20)

- **Ported.** `14076e750` uses the Pickable interaction name for valuables, including paintings.

## Motorized rigid hinges on the gameplay bodies (2026-11-19)

Placed and runtime children now share the original unbind rule.

## Passive constraint endpoint lookup and collision suppression (2026-11-19)

Actual release-candidate observation now found both real fixtures Initialized, Started, enabled and linked through 120 physics steps, with 218 live joints.

## Selected decal program pipeline admission (2026-11-18)

Prediction before implementation: the two actual bullet-on-stone ContactFX inherit stone_bullet_decal and pellet_bullet_decal.

## Player animation leaf events and swimming closure (2026-11-18)

Source before change: Loco `1406f9a90` dispatches its22 actual inputs in reverse, excluding transition child2 and requiring current weight greater than `141acd7c8` (bits0x358637bd).

## Openable primary interaction and animated-part ownership (2026-11-18)

Source owners: `assets/openable.rs`, `app/physics_scene/openable.rs`, `app/runtime_entities/openables.rs`; the existing runtime factory, AnimBase, Audio, reference-frame/binding, material/GPU and ordinary removal owners remain authoritative.

## Usable initial animation admission (2026-11-18)

Source before change: `14077a880/14077b3b0` selects the authored initial state's idle/held transition pose at component Start.

## Swimming, breath FX/FOV and power scene lifecycle (2026-11-18)

Source before changes: UsePower `140856c50` checks completion of both the entry and current loop scene and re-enters the authored loop while execution has not occurred.

## FX rumble family (2026-11-17)

`ported:` the existing FX declaration owner now projects `arkFXRumbleDesc` (`2281f0`/`2282b0`) once per source generation, including all five scalar envelopes, timings, radius/distance modulation and impulse modulation.

## Effect resource readiness and contact descriptors (2026-11-17)

Owner: `app/usable_effects.rs` and its `prepared_resources` child, with the existing runtime material/decal owners.

## Fullscreen FX distortion consumer (2026-11-17)

CPU owner: the existing `assets::fx::definition` resource generation holds the typed `screen_distortion::Asset`; `WorldEffectGroup` prepares its canonical renderParm references; `WorldParticleState` owns the64-slot family and each root/sub-FX's chain head.

## Owned equipment retention and action validation (2026-11-17)

Owner: `app::player_actions::input`, using the existing inventory and equipment actor owners.

## PlayerChaos ownership and source incapacitation packets (2026-11-16)

Owners: `gameplay::player::chaos`, `app::player_chaos`, and the canonical `assets::slash_rules::chaos` projection of the existing RuleHandler registry.

## Navmesh admission metadata and demanded DSM layouts (2026-11-16)

Owner: `assets::physworld::navmesh`.

## Player clip sounds and focused-thrust camera environment (2026-11-16)

Owners: `gameplay::player::midnight::animation_sounds`, the existing player clip banks/scene acquisition, `gameplay::sound::Emitter`, and the existing audio object FIFO/retirement owner.

## World FlashSurface movies and model texture scopes (2026-11-17)

The host completes first-frame admission after the current movie frame is bound and the actor's visibility update succeeds.

## Melee query ownership and result order (2026-11-16)

Owner: `app::physics_scene::melee`, requested by the actual melee equipment owner.

## Heart pulse and RuneCharms source ownership (2026-11-16)

`ported:` Heart DEVICE_BARK context is borrowed from the actual current owners by `app/heart_context.rs` and `physics_scene/heart_context.rs`.

## Power cast callbacks and shared animation phase (2026-11-16)

`ported`: UsePower8567a0/856b00/856b30 delegates action type, scene-wait and execute-wait to the selected component's +138/+140/+148 virtuals.

## Equipment reference-actor integration (2026-11-16)

### Production AI manager startup dispatch repair (2026-11-17)

Heart animation/dependency follow-up:6ba's `heart_use.midnightscene was not prepared for this player` warning came from an existing scene with missing current-equipment clip banks, not an absent declaration.

## Equipment animation integration (2026-11-15)

The player arm owner now accepts demanded equipment locomotion definitions.

## Current supported lifecycle disposition (2026-11-15)

The reopened audit is complete for currently implemented consumers, including active streaming, tails, replacement and interrupted acquisition.

| Current consumed owner / boundary | Original basis | Current disposition and exact limit |
|---|---|---|
| Archive/Catalog, selected declarations, init/common/map histories and shutdown | `1400607f0`, `14005feb0`, `140060b60`, `1400661e0`, `140060180`; persistent-type table `142280ee0` | **Complete for supported acquisitions; host representation.** A proves scoped sharing, cancellation, outgoing history release and final Catalog destruction. Demand-only typed payloads and direct installed archive/format consumption remain; no extracted asset prerequisite. This does not instantiate every registered class. |
| World/Tome/model/immutable common GPU meshes | `14026a5a0`, `140259d50`, `140278df0`, `14026a240`; WORLD tree `140295fa0` | **Supported owner lifecycle complete/host.** A: all36 initial publication/removal and intended host/common baselines. CPU upload staging retires; required collision/visibility query representations remain map-owned intentionally. B/C add real normal-frame retirement. Full original model/visibility feature coverage is not claimed. |
| MD6, skeletons, animation/AnimSet, Midnight and blueprint projections | `1401c8cf0`, `14024f2a0`, `14024adf0`, `140247a40`, `1402462b0`, `140193a10`, `1413517a0`, `1401c10d0`; generic scope/purge above | **Supported source/instance lifecycle complete/host.** A closes demanded identities/typed projections and histories; no eager parse-all or duplicate mutable instance world. D supersedes the later palette-layout defect: logical inverse-bind projection removes33/3 palette errors on the two observed routes. Unimplemented cinematic, animation-LOD and cloth simulation consumers are separate features. |
| Cloth-bearing standard MD6 base selection | `140088c10 -> 140087820/140087a20`; registry `141356d10` | **Consumed header projection complete/host, not cloth runtime.** A selects real generated noncloth products, reads five demanded compact headers, retains zero header payload bytes at final purge; remaining common header identities die with Catalog. `md6-cloth-map-demands-20261114.json`, `cloth-md6-header-products-20261114.json`, `cloth-header-projection-storage-20261114.json` establish installed metadata scope. No cloth simulation/render companion promise. |
| Physics shape/source/history, real body/component retirement | `14006a910`, `140060180`, mutable detach `140cdfcb0/140ce03d0/140ce04a0`; Stop/deinitialize pool owners cited in ledger | **Supported lifecycle complete/host.** A:116 common shape headers, one demanded payload, coin reads3→1, outgoing body/shape consumers and final Catalog release. All36 real prepared snapshots have zero mutable shapes/subscribers and no supported mutation emitter: nonempty mutation is **N/A**, not a fabricated passed runtime case. Dynamic solver/general body families remain separate unsupported consumers. |
| Streamed scene images, resident views, materials and map withdrawal | `1402e9ff0`, `14030dbf0`, `1402f5530`, `1402df8c0` | **Current supported streaming and release complete/host.** A covers initial identity/upload/removal; G identifies114 actual post-playing read/upload/commit chains and7147 exit/return cycles across521 slots. Ordinary scene withdrawal correctly retains an in-flight read through commit. The four pressure256 reductions and slot4117 reduction/reupgrade/reduction occurred during loading, not the moving walk. No in-flight cancellation was observed on those completed walks; B exit-reading separately supplies16 inflight/14 queued/one active read before canonical closure. Existing installed archive observer separately covers partial read cancellation. This is not every possible image-read failure or a claim about opaque driver allocations. |
| Render programs, shader metadata/device caches, quality/resize targets and callbacks | `141352730`, `1402ca9c0`, `1402c9f00`, `1402ca440`; `14036f8a0`, `140372db0` | **Current supported device/map owner lifecycle complete/host.** A releases67 shader-library handles. C/D complete seven fenced quality and resize states on EotW and Dust, including real callback Drop; Corrected B GPU accounting reports1,118,986 matched creates/frees and zero final resources; occupied slack is not empty heaps, and transient unmatched records remain visible. D supersedes luminance thrash prediction: quality485→5 creations per map; resize7→7. This establishes owner events/counts, not original GPU-bank/source-preload parity, upload traffic, RSS, walking CPU or FPS. |
| Iggy sources, imported libraries/fonts/glyphs, live VM and modal worker | Named snapshots `1410150f0`, `14101d290`, `1402df8c0`, `1402f5530`; VM `1410298b0`, `1410629a0/141086460`; live trace/sweep `1410642f0/141064430/141063ed0/141063530`; modal exit `140790ea0 -> 140788d70` | **Supported lifecycle complete/host within stated evidence.** Earlier live-VM/closed-movie results retained; B actual ui-transition proves EotW→Dust→EotW with one surviving worker, zero outgoing checkpoint weak leases and one final join. Earlier a122 early-quit proves actual pending reply drain+join, not destructor wake (wakes0; no movie published before that quit). F finds215 UI identities, zero cross-role scene/env matches: do not invent active scene/UI replacement content. Normal nested Journal subscreen return is source-backed; no new human appearance claim. |
| Readable/Pickable item, accepted pickup cursor, usable animation assets | READ_NOTE `1407905e0`; pickup `140844bf0 -> 14076e2b0/14076ec20`; usable `14077b3b0`, `14077b610/14077bda0`, `1407e5190`, `140257330`, `14025aa00` | **Current supported acquisition/action retirement complete/host.** B read-exit uses an actual admitted portable item and canonical shutdown; its accepted_pickups=0 snapshot does not prove a nonempty pending cursor at exit. The accepted-cursor drain correction is source-backed; A closes typed components. Existing installed usable clip/model cancellation and real worker retirement are recorded at54dc48d9 in the ledger; Stop drops the same placement/node/asset owners. This does not certify every interactive object, normal document UI appearance, full inventory/equipment or arbitrary gameplay entity removal. |
| Banks/package/media/setup, ordinary playing cookies and real audio output | `1400c93c0/1400c93f0/1400c97e0`, `1400c0360/1400c0620`; `1400c4550/1400c6030`; Stop `141127000 -> 1410e9950`; End `1410e1290` | **Current supported source/output lifetime complete/host.** B/C actual paced decoder/output,16 admitted cookies/17th rejection, watch replacement, finite FX EOF/End and final shutdown. F establishes zero production ordinary watched-Post producers, so watched+uncached asynchronous cold Post/Stop is **N/A for current gameplay**; source cancellation remains API correctness, not observed cold coverage. Failed cold-player runs remain failed/inapplicable. No hardware-audio or full Wwise algorithm claim. |
| FX immutable definitions, PMODEL/fields, material/image dependencies and live instances/tails | `1413630d0`, `140022fd0`, `1400607f0`, `1401c5990`, PMODEL `140232220`, renderer surface `1401fbad0/14031ad30`; chains/Stop `140223dd0/140223f60/140220520/140230960/140230980/1402307e0/140199df0` | **Supported lifecycle accepted/host.** H confirms the late material-owner handoff repair, actual WORLD fly admission/overlap/gap/restart and canonical clear, plus candle natural drain and persistent decal ownership through map clear. I proves the fly sound intentionally persists under native Stop; its earlier natural-drain timeout remains failed. F/G close current cross-role/purged-live applicability and source-backed exact-task cancellation/revival without fabricated consumers. |
| Screen-water/ocean histories and source-owned asynchronous readbacks | Existing water/fog/native framebuffer boundaries in ledger; `1402fdea0`, `14036f8a0` | **Current supported owner lifecycle complete/host.** B actual contact/wave-driven true/false/true/false water-screen transitions, both particle heads/quads cleared at shutdown. C real callback retirement has no surviving owner states/strong source leases/overflow; quality/resize fenced samples complete. This is not every water appearance/physics feature. |
| Faction, contact/configuration, player-mode/state/component and option metadata | Family-specific original functions retained in each E row; registry/scope boundaries above | **Current consumed projections owned and retired; gameplay remains scoped.** E resolves every positive consumed row to an owner, including temporary setup parsing whose generic syntax is intentionally discarded. A graph/faction fingerprints and hierarchy closure match. Unsupported playerState variants, NPC/equipment/mission/audiograph/save consumers do not become implemented merely because configuration is read. |
## Classes

### Bend Time world clocks and retained sound consumers (2026-11-15)

`app/power_world.rs` consumes the existing clock and sound declaration owners; it creates no archive or resource cache.

| Boundary | Original basis | Status |
|---|---|---|
| World/unbent request arbitration and removal | `14080eb40`, `14080ede0` | `ported`: independent minimum targets feed channels3/4 of the existing clock. |
| Clock target easing | `140059890`, `140059990` | `ported`: uses existing `GameClock::set_rate_target`; no extra interpolation or wall-clock timer. |
| Player and registered entity root unbent requests | `14080d8c0`, `14080f040`, `14087ce70`, `14087d050` | `ported` countdown/selector/projection for admitted actual identities: one `ClockRuntime` owns the reverse-ordered override list, source offsets and retained publication acknowledgements. The actual Player identity aliases its existing Player clock fields; it does not receive a second clock record. See time-root lifecycle below for admission and unsupported producer boundaries. |
| Bend Time expiry and cancellation | `140778f40`, `140779010`, `140778a00`, `14061d350`, `14061cd60` | `ported` for this consumer's slot0/mode2: its real spawner delta drives expiry; pause/unsimulated frames do not advance it. |
| Sound acquisition, use and retirement | `14061cd60`, `14061cbd0`; shared sound-event class lifecycle below | `host`: prepare retains the existing typed sound-event leases. Explicit power retirement publishes the stop event before canonical audio retirement; leases remain in the retired level resource until audio acknowledgement. |
| Dark Vision effect and script callbacks | `14049e9d0`, `14049ed20`, `14049eff0`, `14049f250`; `1408848a0` | `blocked`: actual dark-vision trigger/proxy/outline/sound-pulse and script callback consumers remain absent. The power protocol does not substitute a screen tint or pretend those callbacks ran. |
Prediction before these integrations: no per-frame archive reads or resource uploads; hold changes replace the existing clock lease and touch clock targets.

#### Entity time-root lifecycle (2026-11-16)

Owner: `gameplay::game_clock_runtime::ClockRuntime`; application bridges are `app::time_sync`, `app::player_lifetime`, `app::runtime_entities` and the existing actual entity destructor.

| Boundary | Original basis | Status |
|---|---|---|
| Actual root admission and resolution | `140874c50`, `14080cee0`, `140877530`, `14080cd60`, `14080e050` | `ported` for admitted actual actor bindings and LootObject47 explicit attachments: constructor-null time parent remains distinct from actor binding. Resolve explicit parents first, then actor parents, stopping below an excluded parent. Actual Player admission uses the existing clock bridge without a duplicate generic/Scene record.83f590 binds after actual eligibility/before Begin;841500 and83fe70 detach before their qualified completion, with the held-exit cancel-before-detach order.80e050 transfers the old-root countdown only for selector1, requiring the actual worldspawn duration for an infinite old root. Full retirement detaches surviving children before header/identity loss, then unlinks exact generations in both directions. Unadmitted NPC root producers remain unsupported. |
| Contact root synchronization | `1407ee0e0`, `14080e910`, `14061c890`, `140882300` | `ported`: actual child release precedes synchronization, then instigator publication. Respect the real bent-time byte and entity exclusion flags, resolve both roots, and select the larger actual countdown with the source instruction tie/unordered behavior. Infinite duration resolves through actual worldspawn `m_contactUnbentTimeDuration` (constructor0.3 seconds), not a Player field or invented timer. Existing infinite root requests are preserved. |
| Countdown and root retirement | `14080f040` | `ported`: only requested actual roots are visited in reverse list order; expiry removes entries by source swap-removal. Paused clock frames do not invent progress. Actual root countdowns use the canonical group4 delta and source infinite sentinel. |
| Selector, model clock and notification publication | `14087ce70`, `14087d050`, `14080f620` | `ported` source state/order: preserve elapsed local time with the source float rounding, project the actual selector into its owner, publish raw entity clock offset and mapped model group, then send real `AD`/`AC` events. Traverse actual actor children first, then explicit attachment children through their877500 binding roots, depth first; an excluded node skips its own selector update while its children remain visited. The Player bridge retains its actual selector instead of inventing a Scene header. Retained stage acknowledgements prevent duplicate notifications after a fallible callback. `host`: model-clock fields use the existing model shader-data/SH publication owner and matching CPU shadow clock because the renderer has no original model-memory layout. |
| Identity destruction and buffer reuse | actual managed identity retirement and `14080f040` root removal | `ported`: runtime entity retirement unregisters only after graph/render/audio acknowledgements and before actual Live identity destruction. Whole-world retirement unregisters actual nonexternal Scene roots; the Player owner unregisters its own external root. Component-only Stop retains a still-live identity's clock. Unregister removes its override and queued publication references; reusable traversal buffers retain capacity without retaining retired identities. |
Far Reach released-target timestamps440db0/878030 lazily admit placed entities through `time_sync::register_entity_time` before the first149 timestamp and released-target interval read.

### Power-system projections and cast lifecycle (2026-11-15)

Expected ownership result: resolving the power-system projection during level acquisition should leave **zero archive reads on power selection, casting, and Journal purchase callbacks**.

| Boundary | Owner / original functions | Status and limits |
|---|---|---|
| Power/upgrade topology and equipment component projection | `assets::power_journal`, shared `app::powers::Powers`; `140455000`, `1404563a0`, `140456590`, component constructors `14061d660` / `14043d2d0` | **ported projection**: consume the setup's borrowed power-system fields; one `Arc` definition set shared with Journal; no per-open reacquisition. Actual inventory declaration leases and modifiers remain with the Catalog/item owner and session inventory. Projection drops with the level resource/worker snapshot. |
| Mark/owned-power admission and purchase | Same `Powers` + session inventory; `1404c1f20`, `140455850`, `140455ab0`, `140521580` | **ported** starting-item mark predicate, character/ownership eligibility, upgrade ancestry and rune affordability checks, item admission then rune removal, successful movie cost/rune refresh. New-game-plus is explicit state, pending saved-game manager restoration; never inferred from map. |
| Base power action and mana payment | `gameplay::powers::{Cast,action::Action}`, player mana; `14061bce0`, `14061bc20`, `14061be50`, `14061bea0`, `14061c060`, `14061c0e0`, `14061c350`, `140746cf0`, `140856160`, `1408564e0`, `1408566f0`, `140856c50` | **ported shared protocol**, host callback integration required: numeric authored replenish amount, locks/suppression, cooldown/free-window deadlines, conditional double/free native random-roll order; real in/loop/out/slide/cancel scene handles. Family callbacks (frequently release) must accept actual effects before committing payment. No input-triggered fake effect or timer-driven cast. Health-overcast deficit is returned to health owner. |
| Windblast power dispatch | `gameplay::powers::{windblast,blast}`, `app::windblast`; `140448780`, `140448590`, vtable `141b53488 + 0x120` | **ported selection/spawn and real rigid-body component runtime**: inherited descriptors prepare once; `idEntity` constructor `140874c50` supplies flags0/MAIN; canonical managed auto-name `140657ae0`/`14087b780` registers the actual live component instance. Entity/source/clock leases remain until real FX callbacks acknowledge retirement. Host integration requires the canonical FX adapter and static-body damage callback. Living actor/AI/projectile branches remain blocked on their actual component owners; no targets or receivers are fabricated. |
| Blink collision targeting, mantle lock and state12 motion | `gameplay::powers::traversal::{Blink,BlinkSettings,BlinkWorld,BlinkMotion}`; `14061e230`, `14061ede0`, `14061f9e0`, `14061fd20`, `1406205e0`, `14061ec20`, `140857300`, `140857df0`, `140858010`, `140858950` | **ported query and velocity-request algorithms / host bridge required**: actual 20 posture shape slots, all-hit breakable filtering, two clearance sweeps, native backwards search, ground/ceiling posture fit, mantle sensor overrides and angular hysteresis; state12 velocity request, shortened final step and next-update completion, contact abort and breakable anticipation. Scratch hit/breakable vectors persist with the equipped family; they do not own shape resources. Host state entry/exit must own camera, collision/proxy restoration, shared time leases and real breakable damage; a transform-only teleport cannot substitute. |
| Far Reach object pull | `gameplay::powers::{far_reach,traversal::PullSettings}`, `app::far_reach::{acquisition,objects}`, shared `physics_scene::occluded_sensor::SensorQueries`, `grapple_release`, `grapple_catch`; `1403b3d10/1403b6c90/1403b49c0/1403b4420`, `140441220/14043f9b0/140440db0`, `140691110/140691550/140691970/140691510` | **ported in feature, combined validation pending**: actual asynchronous sensor27 primary/fallback/sample tickets, main/all-hit convex and closest-ray collector policies, canonical material/class/bit15 filtering and current-vs-base object attribute test; existing safe-position/world traversal consumes the acquired witness. Prepared source shapes/settings/FX use the existing power dependency reservation and one shared query pool. Accepted object beam arrival uses the existing source impulse kernel, Grenade4915a0 delay restore, ordinary Movable's checked body conversion/queued149, actual Pickup47 handoff, retained entity-local clock interval, Request84/catch/filter restoration, source completion queues and target-context impact FX. Cancel/Stop/selection cleanup releases tickets before family caching/drop; pending requests keep shape leases through worker drain, and accepted one-shot FX retain their existing independent tail acknowledgements. **Unavailable target families**: NPC/ragdoll and BloodFlyNest-specific effects require their actual admitted runtime owners; Climbable instigator, PickableHolder and PhysicsSystem exceptional branches are explicit prerequisites when those currently-unhosted owners are encountered. No synthetic NPC, instant targeting heuristic, private query world, invented velocity or duplicate pickup/body resource is admitted. |
| Bend Time component and shared clock requests | `gameplay::powers::world_effects::{BendTime,TimeRequests}`; `14061c670`, `14061cd60`, `14061d1c0`, `14061d350`, `14061c5f0`, `14061cbd0`, arbitration `14080eb40` / `14080ede0` | **ported component protocol and min-scale lease reducer**: actual timer-owner expiry, relativity changes, hold-pressure lowering, stop and per-owner release. **host/blocked integration**: clock channels3/4 publication/easing, timer/message callbacks, per-entity clocks and stopped-NPC release. No local effect-duration countdown substitutes for the engine timer. |
| Dark Vision power protocol | `gameplay::powers::world_effects::DarkVision`; `14043d3c0`, `14043d490`, `14043d300` | **ported component lifecycle requests / mana-cost protocol**. **blocked: real cpntDarkVision broadphase trigger/proxy lifecycle** (`14049e9d0`, `14049ed20`, `14049eff0`, `14049f250`), outline rendering, sound pulses and reveal filters. An absent effect component is failed admission; no timed screen tint substitutes. |
The shared protocol is not a claim that possession, swarm, doppelganger, mesmerize, shadow-walk or domino effects exist.

### GPU heap occupancy attribution (2026-11-09)

Prediction before extending the existing opt-in allocator snapshot: prior quality replacement reports show stable live allocation bytes but1GiB more reserved heap capacity.

### MD6 cold-load/purge serialization (2026-11-09)

Prediction before the owner change: cold declaration loads release their record mutex while reading/parsing inherited declarations, then republish a resident payload under the existing Catalog loader guard.

### Inventory owner allocation attribution (2026-11-09)

Prediction before adding debug attribution: item header/payload/read-generation allocations currently inherit a loading-thread tag, so their retained bytes cannot be separated from unrelated loading data.

### Main window-close and UI-readiness acceptance (2026-11-09)

Main sourceb12e6bfc built cleanly with game/release, unchanged source before and after compilation; binary SHA256850a0842a7a392bc980dff90442e2d0293decb8453f29891178229fd776346aa.

### Backend runtime and loading-publication retirement (2026-11-09)

`host:` the original renderer uses D3D11; the rewrite's vendored wgpu D3D12 backend owns its own dynamically loaded runtime and COM objects.

### Resource manager (all classes)

| Original | Behavior | Status |
|---|---|---|
| `FUN_1400661e0` (`ResourceManager.cpp`) | loads every entry of the `init`, `common` and map `.mapResources` lists by (kind, name) before play; `+0xfe24` = loaded/total | partial: `assets::map_resources` reads the lists, `crate::loading` derives approximate progress from a session read history, and readiness uses independent gates; `app::loading_screen` presents bootstrap/map stages in one renderer. Loads are not driven by the lists, and some historical successful reads can still be credited as acquisitions; failed reads no longer advance progress. Owner-driven retirement covers animation clips, probe sets, images and scoped physics sources; see the loading read-history investigation below |
| `FUN_140064720`, `FUN_140064820` | per-container registration of a map's list | host: lookup is `140064590` (vtable `141acc328` + `0xb0`), which normalizes the manifest path and searches registered container name tables; `assets::map_resources::load_list` resolves the manifest's owning archive, then interprets ids against that archive's index. Installed input audit: 38 manifest paths, no cross-container duplicates. Redundant index rescans are separate acquisition work, not an unresolved virtual call |
| "%i streamed" entries (`140066ac0`-`140066b8c`) | the map preloader skips index flag `0x20` and `.sbcm`/`.tbcm`/`.bwm` records | partial: classification traced in installed instructions; `140068800` reads the index flags into record+`0x4a0`. In installed `game1_001.index`, 6,952 flagged records are image mips (6,476), Iggy (350) and generic files (126). This does not imply that every ordinary placed mesh is spatially streamed. Typed rewrite owners request these payloads themselves; unified registry-driven loading remains partial |
Contact declaration ownership prediction (2026-11-10).

### Parameter-block sharing across consumers

Prediction before implementation (2026-11-09): native0607f0/05feb0 returns one resource identity,98cdd0 deserializes its typed assignments and060180 retires unused resources.

### Item declaration identity across world transitions

Prediction before implementation (2026-11-09): the weak process lookup currently allows the item source registry to die with map resources while admitted inventory definitions survive.

### Primary header containers and payload archives

Prediction before implementation (2026-11-09): registration must use the first primary header container in mounted master order (140064590), while payload acquisition keeps its existing selected data archive.

### Image (`idImage`)

| Original | Behavior | Status |
|---|---|---|
| `1402ea140` LoadResourceInternal | reads the `.bimage` and uploads its base mip chain through `1402e9ff0` at load | ported: setup initializes every scene image's base chain |
| `1402e9ff0` / `1402f5500` | uploads each authored image record | host: `assets::texture` also supplies contiguous Bevy upload payloads. The shared 2D material reader and Ward reflection lookup reuse the decoded archive member in place. Particle field sampling keeps only the first authored RG8 mip after validating the complete chain. |
| `1400607f0` / `14005feb0` acquired image lookup | returns the resident resource identity | host: `texture_streaming::SharedImages` captures committed init/common images on map teardown and transfers matching handles/states into destination setup without a base read/upload. Transfer removes the old session-held handle, preventing it from pinning a superseded active texture. Inactive common images remain charged and eligible for mailbox-acknowledged pressure reduction. Scene and particle 2D identities share the streamer. UI, fog, lens, area-light and cloud/depth-default full-mip consumers share the session ResidentImages owner; original 14005feb0/140060180 lookup/purge boundaries are implemented with Bevy handles and explicit movie leases. Equivalent initial base views now transfer from the registered owner; named UI bindings acquire committed scene/common views and retain snapshot leases. Different source-mip views remain distinct to preserve the scene minimum policy |
| `1402e9ff0` | the base-chain GPU upload | host: existing Bevy image owner uploads reserved image identities; loading waits for generation-tagged GPU readiness, with common/init before map images. Custom material/sky/audio asset tracking remains active while map systems are suspended; dependent materials retry until images are ready. Original upload dispatch is traced: 1402f5500 selects 1402f50c0 (2D/cube UpdateSubresource1 or Map/copy/Unmap) or 1402f52f0 (3D row/slice pitches); 1402f4060 finalizes descriptors and releases replaced views/resources. Host Bevy/wgpu preparation and compressed queue uploads replace those D3D11 calls |
| `FUN_14030e840` arkTextureStreamer | streams `<image>.bimage%d_mip%d` during play | host: scene images use the original pressure gate, expired/minimum and density/one-level reductions (`14030f3d0`, `14030d7a0`, `14030d8d0`), sampling-role priorities (`1402d4e20`), static/dynamic mode and path/age keys. Pending reservations count against finer-mip residency; completed reads/uploads stay until pressure requires eviction. Common images transfer between active/map-cache ownership, with inactive pressure using the same GPU mailbox. Stable host tie-breaking and padded-block byte accounting differ explicitly. Default/constrained-budget walking and three-map execution are recorded below. Particle 2D demand uses this same streamer; named UI acquisition now reuses committed scene/common views without forcing full mips; compatible registered base views avoid scene reacquisition |
| `r_textureStreamingPerFrameBudgetKB` | upload budget per frame (4096 KB) | ported |
| `listImages` / readonly resource registry | the original's named image residency (sizes, classes, views) | verified snapshots: bootstrap has 643 resource registries / 23,534 entries including 1,548 named images; full-Steam Institute and EotW snapshots capture named image scopes and current views, including the EotW ocean streamer record. The user-driven waterfront observation sampled that record over movement; precise coverage and limits are recorded below. Allocator totals alone do not supply named image residency |
| `1400607f0` / `14005feb0`, `1402ea140` | particle image acquisition independent of materials/draw state | host: `rendering::particles::image_resources::ParticleImages` shares compiled 2D/volume chains by resolved path and dimension during level acquisition. `bevy_backend::particle_images::ParticleImagesGpu` owns one GPU texture per acquired identity; sampler/state variants only bind it. Both release with level/pass ownership. Production release A/B: 102 -> 62 CPU image acquisitions, 22,200,416 -> 16,134,008 acquired bytes; 190 -> 59 GPU uploads, 43,785,808 -> 16,046,296 uploaded bytes. Image acquisition/upload CPU 37.240 -> 11.323 ms (repeat 12.003 ms). EotW -> Dust -> EotW releases each outgoing pass and reacquires 59/54/59 unique textures, with zero client errors. Particle 2D identities/demand now use the scene owner (3dd8a11); remaining volumes retain complete single-mip authored data. Equivalent registered scene-base views and current named-UI snapshots now share handles; intentionally different mip views remain independent |
Unpublished scene image rollback prediction (2026-11-10).

### Sound (Wwise)

| Original | Behavior | Status |
|---|---|---|
| `FUN_1400bd480` arkWwiseBankLoader::LoadBanksAndPackages | loads the `common`, `init` and map packages (`FUN_1400bd510`; loose banks `FUN_1400bca10`) | ported: `app::audio::level_banks` reads `wwisedescription.txt` (`FUN_1400c0cb0`, path `FUN_1400c1480`) and loads the `common`, `init` and current-map entries' packages (prefix + language / `sfx.pck`, plus `main-init.pck`) and banks (FNV-1 ids, verified on `main-common-sfx.pck`). Loose-bank mode (`FUN_1400bca10`) not ported |
| Wwise codecs | media stay encoded; Vorbis and IMA ADPCM decode per voice; Vorbis packets are decoded as installed | ported: `assets::wwise::VorbisCursor`, `AdpcmCursor`; installed Wwise Vorbis packets decoded in place through vendored `lewton` (window flags from the neighbouring packets' modes), with the decoder setup rebuilt once per distinct Wwise setup. Verified: all 132,518 installed Vorbis media give the samples of their ww2ogg conversion |
| `141122400`, `1411284e0`, `1410f1910` | a source references its loaded Sound/bank media rather than copying it | ported: prepared media shared by Wwise sound id; owned bank DATA ranges share their encoded backing through ADPCM/Vorbis preparation and playback. Borrowed diagnostic banks copy because they do not own their source lifetime. Parallel preparation publishes one cached source identity. `host:` Arc-backed byte ranges retain their bank until its last user releases it; complete map unload remains partial |
| stream manager (stream type != 0 sources) | streamed sources (type 2, no bank prefix) are read from their package while they play; prefetched sources (type 1) start at once from a bank prefix while the rest streams | host: required format metadata is prepared for graph construction; selected voices stream installed Vorbis/IMA packets through a shared 2 MiB, 16 KiB-granularity reader. Type 1 borrows its authored bank prefix and streams continuation. Packed seek tables stay packed; metadata/setup and decoder workspaces are separate from that device budget. Three-map default playback, the final walking PCM/CPU comparison and installed byte-prefix comparisons are recorded below. The legacy full-reader path is diagnostic-only |
| listed `soundevent` decls | loaded with the map | ported: prepared at startup |
| `1400c93c0`, `1400c93f0`, `1400c97e0` -> `1400c0360` / `1400c0620` | startup and map bank/package acquisitions have separate unload lists | partial: common/init banks and their media stay resident; map banks, map-only cached media and world playback/actions release on transition. Host: one Arc package index per path, a stable startup-bank prefix and one persistent audio output; verified in repeated-map client acquisition (three retained startup bank identities). Prepared event graphs are rebuilt against the current bank registry rather than retaining references to unloaded map actors |
Wwise property staging prediction (2026-11-10).

### Material, model, animation, physics, FX, Iggy, entities

The per-kind rows and subsequent acceptance records distinguish traced owners from remaining gaps.

### Parameter-block failed acquisition (2026-11-09)

Prediction before changing the owner:05feb0 clears the lazy-load flag before 05ede0 runs;05ede0 records a failure on the admitted resource, and0607f0 consults that same record instead of retrying immutable failed acquisition every time.

### MD6 parent-chain admission follow-up (2026-11-09)

Prediction before changing the resolvers: Rig acquisition and compiled-mesh lookup still reject an acyclic MD6 parent chain after16 declarations even though their existing visited-identity sets already reject actual cycles.

### Swimming hand observation (2026-11-09)

The existing bounded hand history now retains one swimming action alongside mantle/catfall.

### Journal input availability (2026-11-09)

HUD equipment and pickup bindings (2026-11-16): `app::hud_movie::equipment` ports 672780/672880/6729b0/672f70 and 673760/673a50/673d30 using the actual selected equipment metadata, weapon magazine/ammunition and live power admission.

### Live quality replacement observation (2026-11-09)

Main release4e7683a2 completed the existing production quality observation A/B/C/A/B/C/A with exit0.

## Kinds

Every kind in the installed load lists has a row (`loading::tests`).

| Kind | Owner | Status |
|---|---|---|
| `Achievement` | none | none: no owner yet |
| `achievementManager` | none | none: no owner yet |
| `activeRagdoll` | none | none: no owner yet |
| `anim` | `assets::edge_animation::{EdgeAnimation,residency}` | host: immutable compressed resource identity; requested init/common clips persist, map-only entries are weak and prune after actor release. Original lookup/purge `1400607f0`/`140060180`, blob loader `14024adf0`; sampling reads the same compressed bytes. Three-map production acquisition 600 -> 276, with identical fingerprints for all 600 requests and zero outgoing map leases. Per-character playback state stays separate; no GPU upload belongs to the clip itself |
| `animBasic` | `assets::animation_rig`, `gameplay::player::animation`, `app::usable_animation` | host: declaration syntax converts to a model-specific immutable item slice; a BasicRig template and its instances share that slice, with independent commands, clocks and blend/playback state. Last template/node release retires item metadata; animation clips retain their existing scoped owner. Native1407e4540/1407e5190/1406e4af0/1406e51d0. Source scopes and generic native registry phases are not reproduced by this model-resolved representation. Four-load actual prop acquisition/instance-data and retirement comparisons passed; see scope below |
| `animSet` | `assets::animation_rig::animset` | host: Catalog-owned per-declaration records coalesce cold acquisition and share immutable aliases/generated movement while consumers overlap. Rigs retain ordered leases; editable generations and in-flight loads survive purge. Dead records retire their read history after consumers release, and Catalog shutdown drops registry allocations. Working-main three-map execution created/released44 matching identities and ended with zero owner-tag bytes. Original247a40/2462b0/060180 boundaries are traced; lazy header registration, bootstrap promotion and scoped retirement are connected through the existing resource manager and included in021c7586 all36 acquisition/retirement. Unsupported Midnight event consumers remain separate. No sharing saving is claimed for main's current three-rig route |
| `animTree` | none | none: no owner yet |
| `areaTagCollection` | none | none: no owner yet |
| `arkCloth` | `assets::bmd6::cloth` | host: demand-only LOD0 header projection under the Catalog Registry; registration1356d10, five-product header088740, generated identity087f50/0882e0/088460 and MD6 remapping088c10/087820/087a20/088150 are source-backed. Preload/bootstrap/map/persistent/session purge, failure sharing, overlays and cancelled publication follow the common resource owner; arkCloth is absent from the conditional heap1 promotion table142280ee0. Header bytes and checksum scratch retire after selection; ordinary generated noncloth meshes use the existing model owner. Other LOD names are validated without retention. Full Havok cloth payload, simulation and cloth-companion rendering remain unimplemented; no frozen cloth substitutes are rendered. Verified at021c7586: dev game/tools and default-library builds pass; all36 actual publication/retirement and GPU upload/removal complete with zero acquisition errors. Only five requested headers load across the route; final header payload count and bytes are zero. |
| `arkTree` | `src/gameplay/gameflow/program.rs` | ported: demand acquisition, shared metadata and scope purge; host: typed runtime/mailboxes; verification below |
| `baseModel` | `assets::bmd6::ModelSources`, `assets::entities` | host: preparation scopes own immutable decoded BMD6 identities; setup explicitly borrows live physics model sources and runtime skin/usable consumers retain their required Arcs. Final consumer drop frees model payload, with optional acquisition/release identity diagnostics. The extra process-wide weak/coalescing cache was removed: a four-map debug production comparison completed with 210 requests, 203 reads/decodes and 76 matching source/decoded path signatures in BOTH modes, with no client errors. It supplied no measured reuse. First-person render models now use the same loader instead of direct read/decode; the routed loader and removed-cache batch compiled in the release game and completed both four-map runs, with matching model content signatures. Original identity/load provenance: `1400607f0` / `14025aa00`; read-history teardown: `140060180`. No CPU/RSS gain is claimed from debug duration. Supported source acquisition and final-consumer retirement are covered by the recorded comparisons and021c7586 all36 observations. GPU mesh residency remains with its existing owner; active skin/animation and runtime replacement observations are separate from these source-lifetime results. |
| `blueprint` | `assets::entities::blueprint` | host: batch-owned typed child paths/transforms coalesce immutable acquisition/failure, mutable overlays bypass sharing, and definitions retire after static expansion instead of retaining unused assembly descriptors. Native1413517a0/1401c10d0/1401c1270/1401bc1f0; no installed init/common references or conditional marker-1 promotion. Verified06ec97ab: EotW/Dust/EotW placements, reads and transient descriptors unchanged; final consumer retirement clears13/10/13 successful history records. Independent Catalog scopes pass, session consumers return to0. Evidence: DH2-fx-level-lifetime/artifacts/blueprint-history-20261114-comparison.json. Source-reviewed rigid material handoff140807c80/1401bd910/1401bdd60 now borrows child model materials through the same preparation owner, forms the unique material identities in143650 case-insensitive name order (1401be980), and lets the actual parent RenderModel apply custom slots. Child/custom material paths are temporary and retire after physics-material acquisition; there is no independent assembly cache or GPU upload. The installed65blueprints contain446LWOchildren and no authored custom-material fields; existing child override handling is preserved. Combined compilation/loading verification of this new handoff is pending. No gameplay CPU/GPU gain claimed |
| `boneCharmCollection` | `assets::bone_charms::Collection` | Player declaration acquires typed identities, traits and spawn requirements (610700). Level holds one shared lease. The last lease releases the rows. Session inventory retains only reserved and owned identity strings. No GPU payload. |
| `boneCharmLoadout` | `assets::bone_charms::Collection` | 60e8b0 applies the authored initial availability and ownership while preparing the player collection. The temporary declaration tree drops after preparation. |
| `climb` | none | none: no owner yet |
| `contactSystem` | none | none: no owner yet |
| `ContactSystemDB` | `assets::entities::contacts`, `app::audio::contacts` | host: the common parsed database is shared by catalog identity; level-specific contact chains and sound state stay independent. Four-map clients reduced reads/parses 4 -> 1 with matching 7,407-entry fingerprints; a three-load release acquisition comparison measured 26,196,065 -> 9,042,530 thread cycles. Editable overlays retain separate reads. Original common acquisition is 1400661e0 / 1400607f0. The Catalog owns this intentional session metadata until session destruction; no current producer requests native class-wide forced purge. Active contact sound/FX playback remains a separate runtime scope |
| `curvefloat` | `app::fog_scene`, `app::resident_images` | host: registered fog curves use installed compiled R16F images, shared through the image owner and purged by image scope; `1402edb60`/`1402ade20`/`1402add00`/`1402adf20` generate and upload the original lookup. All 16 indexed curve declarations have matching 4096x1 R16F compiled image names. An original EotW GPU capture matches its installed image in all 4,096 samples; other curves have descriptor/index coverage, not original-output comparisons. Scripted curve producers remain separate |
| `damage` | `assets::damage`, `gameplay::damage`, `gameplay::player::health`, `app::physics_scene::damage` | ported: typed damage amounts/masks, constructor defaults and parameter amount selection (14138c810/140780490/140780260/140780a80); Catalog registry registration, bootstrap promotion and marker purge use 1400607f0/14005feb0/1400661e0/140060b60/140060180. Host: immutable typed payload leases; no GPU upload/streaming exists for these declarations. Ported calculation: allowed/ignored masks and facing (140717800/140717dc0/140717e40), evolved additive resistance/attributes and mana split (140718fe0/140719d20), health threshold (140717950), actual numeric A2/A3/A5/1A6 message bridge (140876660/1408767a0/1408769f0), player food/potion heal target/rate (140719fe0/14071b7c0) and falling request production (1408657c0/1408658c0). Actual base world health attaches to existing admitted entity/component owners, starts/stops/releases through their registry and requests live DEAD/asleep contexts (1407181c0/140718240/140878d20/140879410). HealthDoor calculation39edc0/39eed0/39ef50 is implemented as a typed kernel, with actual greater-strength and NPC reaction inputs. Blocked: no live arkDoor/arkBreakable owner exists to perform hidden render/body transitions, pre-spawn/release chunk entities, break FX or sound-occlusion updates (1407ed430/1407ed000/1407ee0e0/1407ee610); neither authored breakable tags nor colliders imply such ownership. NPC/AI/armor producers and arbitrary script receivers remain dependencies. Player notifications use app::player_damage plus the actual player_lifetime identity. No measured performance/memory saving claimed. |
| `decal` | `assets::decal` | partial: typed `arkFXDecalDesc` acquisition (`143ae3730`/`217d50`), shared declaration references and ordinary FX chain playback (`222f80`/`2191f0`/`2191d0`/`218980`); installed projection-program defaults/overrides and the FX opacity image are resolved by the existing material owner; host: shared-geometry receiver submission, borrowed skin palettes and depth-box reconstruction are connected; typed acquisition covers all 25 installed decal declarations and 99 material variants; a D3D12 capture verifies the animated depth-box draw changes scene RGB pixels. WORLD receiver admission reuses the `298ee0` cursor/material rules. Clip-model bounds use fragment clipping in place of D3D clip-distance exports. Skin-decal FX remains a separate unsupported family. Catalog-scoped decal references now use selected lazy headers, bootstrap promotion and map/persistent purge, with immutable failure reuse and editable bypass; all25 installed declarations and controlled owner scopes passed, and actual header selections match all36 primary/reuse maps. Renderer residency/unload evidence is recorded below. |
| `DevGui_Menu` | none | none: no owner yet |
| `difficultyManager` | `assets::difficulty`, `gameplay::options::gameplay` | host: scoped immutable definition identities coalesce player/options acquisition; runtime managers retain a generation lease, shared direct preset/slot arrays and independent custom/current values. Selected headers/bootstrap promotion/map purge/Catalog release follow the common registry; no heap-1 promotion is invented for this class. Native141387290/1406472a0/140648590. Four-map CPU acquisition comparison verified (015e50e8); see acceptance below |
| `difficultyPreset` | `assets::difficulty` | host: scoped typed presets with immutable failure reuse and overlay bypass; manager definitions retain source-generation leases while contiguous copied preset tables preserve direct runtime lookups. Native1413872f0/140647550 and common registry phases. No shader/GPU/streaming objects. Four-map CPU acquisition comparison verified (015e50e8); see acceptance below |
| `drop` | none | none: no owner yet |
| `entityDef` | `assets::entities`, `assets::entities::light_sources`, `assets::entities::player::DeclarationSource` | host: placed models cache inherited model references per preparation; lights borrow ordered decoded source layers from a temporary owner, with editable-overlay/pure-reader bypass and complete retirement after typed light construction. Player/arm source bundles release after setup consumers. Native registration141352590 and identity1400607f0; light-source four-map production acquisition comparison verified (557dbc1a). Production literal entityDef consumers are source-reviewed in EntityDef consumer review below; each releases transient parser syntax after producing its typed output. Full generic declaration-header parity and unsupported consumers remain outside these host-scoped representations |
| `env` | `assets::entities`, `assets::environment`, `rendering::environment` | host: area and physics consumers reuse one resolved volume preparation; runtime physics/water records retain only needed fields and ordinary area parameters move to the area owner. Editable overlays preserve separate acquisitions. EotW / Dust / EotW resolutions fell 1,000 -> 500 and inherited declaration reads 2,636 -> 1,318. Four-map comparisons, including Dust return water, match ordered area and compact-volume fingerprints. A level-scoped parsed-parent cache avoids 1,351 inherited reads on the four-map route, with 516 matching profile signatures; it drops after preparation. This transient typed projection intentionally omits a second generic declaration payload registry; supported volume/source leases retire through the level owners, including the021c7586 all36 route. Generic unimplemented environment consumers are not counted as covered |
| `EnvProbe` | `assets::bprobe`, `assets::pnetwork`, `rendering::probe_lighting` | host: original `1402b15e0` consumes the network sequentially; bounded archive streaming retains parsed query tables and retires source staging. Scene/particle leases share a probe set and release its read-history names on last owner drop. All 36 installed network records matched the previous reader; EotW / Dust / EotW released 3,312 / 2,825 / 3,312 history entries. GPU resource ownership remains host-specific |
| `equipmentUpgrade` | none | none: no owner yet |
| `explosion` | none | none: no owner yet |
| `fade` | `assets::fx::fade`, `app::loading_fade` | host: select the initial or later authored declaration at `1408aac09` / `1408aac1f`, acquire only that curve for the direct-map load, sample with `140166f60` / `140166e40` / `140167170`, and release the loading controller's curve lease at fade completion; the Catalog retains any bootstrap or map-scoped identity until its purge. Priority/listener/script arbitration remains outside the direct-map loader. Catalog-scoped immutable fade identities now own selected header registration, bootstrap promotion, cached failures and conditional map/persistent purge; loading controllers lease curves while keeping independent clocks. Installed seven-definition content and controlled bootstrap/map/persistent/final-lease observations passed; all36 actual manifest selections match independent primary/reuse data |
| `File` | `assets::level`, `assets::world_mesh`, `visibility::tome` | host: world (BWM) vertex data and the shared shadow source meshes are released after setup's uploads, as the original keeps no CPU copy of uploaded world geometry (F8 re-reads the world on demand); host: one lazily prepared immutable `295fa0` WORLD bounds tree is shared by shadows and projected decals (three consumers: 13,864,920 -> 4,622,536 requested bytes, identical installed EotW query output); the Tome blob stays resident and its cell tree is descended in place (axis codes, planes, implicit children and leaf ranks from a 64-node rank directory, bounds split from the root), as the original reads it; the decoded traversal/object tables intentionally retain flat runtime query data. Historical source a34a947 measured the associated query package at 826 -> 682 CPU ms/s and 3.05 -> 2.30 ms median query span; this is a host performance representation, not abandoned parse staging. The source blob and typed query data share map ownership and release together |
| `Font` | `assets::iggy::font`, `flash::text`, `flash::glyph_cache` | host: metadata reads do not decode glyphs; live movie consumers share metrics, kerning and lazy outlines over retained Iggy source bytes through a weak provider index (original14102bd60/14102ba20). Source/provider/movie ownership has no strong cycle. Existing R8 glyph pages, dirty updates, installed atlas caps and inactive GPU eviction remain unchanged. Working-main same-binary production acquisition created35->7 providers, peak record bytes400964->200634, and released every created identity in both modes. This validates provider lifetime/reuse, not CPU speed or total IGGY parity |
| `footStepPhysMat` | none | none: no owner yet |
| `fx` | `assets::fx::declaration`, `assets::fx::definition` | host: Catalog-owned selected headers, demand-decoded immutable typed groups/families, cached immutable failures, bootstrap/map/persistent markers and scoped purge (1413630d0 / 140022fd0 / 1400607f0 / 1401c5990). World, screen, pause and contact consumers share descriptors while retaining independent material/image bindings and playback state. Source syntax retires immediately; live root leases preserve inherited read credit through purge. Mutable overlays bypass sharing. All36 CPU acquisitions and final three-map/runtime GPU publication/removal passed; warm addition of another family role remains outside observed coverage. See FX acceptance below |
| `fxactor` | none | none: FaceFX arkFaceActor resources (registration1413529f0), not idEntityFx actors. The92 indexed .arkfaceactor files have no production reader; supported visual-effects actors acquire entityDef/fx resources through their own owners. Facial animation remains unimplemented |
| `fxanimset` | none | none: no owner yet |
| `gameflowManager` | `src/gameplay/gameflow/program.rs` | ported: demand acquisition, shared metadata and scope purge; host: typed runtime/mailboxes; verification below |
| `gameLogicManager` | `gameplay::game_logic::Declaration`, `app::level_prepare` | ported: worldspawn-selected inherited declaration, initial state and ordered transition matrix (140787770); host: temporary syntax is dropped after conversion to the level-owned typed declaration, which releases with GameLogic after UI-state retirement. Registered backends are listed under gameLogicState*; unsupported states remain unregistered |
| `gamesoundproperties` | none | none: no owner yet |
| `gameVideoClip` | none | none: no owner yet |
| `greatestMomentsManager` | none | none: no owner yet |
| `iggyFile` | `assets::iggy::FileScope`, `flash`, `gameplay::pause_state` | host: worker-scoped immutable source/ABC acquisition and movie-local runtime ownership; installed imports now acquire their complete authored dependency closure once per player VM through the existing shared source owner, before entry scripts/movie construction; `flash::bitmap_resources` owns immutable library bitmap payloads, shared across menu instances. `1402e2c00` uploads format 13 as BC7_UNORM directly; gameplay now retains/uploads those blocks rather than expanding to RGBA. GPU bitmap/glyph textures release on movie close (`m_cacheResources = 0`); old unique glyph IDs no longer accumulate across opens. Host fallback: non-block-aligned base extents retain the existing cropped decode because wgpu requires block-aligned BC extents. Original `1402e2c00` mip-chain acquisition/upload is connected; its sampler filters follow `1402dfd40`. Host: immutable CPU library bitmaps remain a shared session cache to avoid repeated reads/decoding; movie GPU images release separately. Three-map acquisition used 34,556,544 CPU bitmap bytes against the retained 86,057,717-byte IGGY tag baseline (which includes additional UI owners). File-to-font provider links are weak; retained file bytes support lazy outlines and parsed ABC. Source-backed bitmap ranges share their member allocation, and Catalog retirement releases session cache ownership. Font/provider and bitmap-reopening evidence is recorded below. Active movie replacement and modal transition retirement remain separate runtime observations |
| `image` | `app::texture_streaming`, `app::resident_images`, `assets::texture`, `rendering::bevy_backend` | host: indexed compiled images are acquired through shared scene and resident-view owners; scene mips stream on demand, GPU upload staging is retired, and map images release while reusable common/UI views remain leased. Original acquisition `1402e9ff0` and streamer `14030dbf0` are mapped to the host backend. Scoped loading-history cleanup now removes stale names after level release while preserving reusable image and UI bindings. Full backend fence and device-allocation parity remain partial; see the image sections below |
| `inventoryitem` | `assets/inventory_item.rs`, `assets/inventory_item/sources.rs` | host: Catalog identity, live readable/history leases and inherited read-generation retirement; ported readable defaults63c510; blocked: full general item/equipment variants |
| `inventoryItemCollection` | `assets/inventory_item/configuration.rs` | ported:613ae0 construction, inherited item list, first-occurrence6136e0,613930 destruction; host: scoped Catalog resource records; verified: EotW/Dust/EotW CPU preparation shares bootstrap definitions and releases the item owner at Catalog destruction; gameplay quantities/eligibility are separate |
| `inventoryLoadout` | `assets/inventory_item/configuration.rs` | ported:613b60 construction, signed ordered assignments/flags,613930 destruction; host: scoped Catalog resource records; verified: EotW/Dust/EotW and same-map CPU preparation acquisition/purge scopes; gameplay equipment variants remain separate |
| `jointInfo` | none | none: no owner yet |
| `jumpProfile` | none | none: no owner yet |
| `kiscule` | `assets::entities::effects::declarations`, `assets::resource_registry` | host: catalog-scoped immutable declaration identity, cached immutable failures, selected preload headers, bootstrap/map phases and scoped purge follow 14138ca50 / 1400607f0 / 14005feb0 / 1400661e0 / 140060b60 / 140060180. Deferred bootstrap dependencies preserve later explicit map markers and recursive references keep first-reference order. Entity-embedded roots remain map-owned; runtime variables, gates, owner overrides and queues stay instance-local (`7bc1d0`/`7bb9d0`). Payload decoding remains demand driven. Same-build acquisition and normal-client observations passed; see measured tradeoff below |
| `layer` | none | none: no owner yet |
| `loco` | none | none: no owner yet |
| `mapInfo` | `gameplay::map_info` | host: session declaration index follows `1400607f0` / `14005feb0`; only requested parsed declarations are retained and aliases share the same immutable identity. A five-level production comparison reduced reads 50 -> 19 and decoded bytes 200,076 -> 77,776 with matching declaration fingerprints. Overlay and read-failure paths retain the existing scan. The Catalog owns the intentional session index and requested declarations; no current producer requests native class-wide forced purge. Session retention is an explicit host policy rather than a pending unload operation for an implemented caller |
| `massprops` | `assets::physworld::mass::{MassSources,resources}` | host: demand-decoded principal frames replace original Havok resource payloads; Catalog identity, selected headers, bootstrap/map scopes, immutable absence/failure, purge and final release follow 141356de0 / 140089390 / 140089690 / 140089320 and the common registry rules. Body overrides still apply to a copy. Four-load production CPU acquisition/purge observations passed; live cross-map appearance is not claimed |
| `material` | `app::material_loading` (material class), `app::runtime_materials` (host preparation) | partial: startup cache ownership is transferred to the level for runtime reuse. Workers use the same resolver and asset providers, validate image readiness, and discard failed or superseded batches. Windowless Dunwall Escape observed installed decal admission, cancellation of a replacement batch, and zero outgoing decal materials and images after release. Windowless runtime mesh and slot observations are recorded below. Active draws, live tails, and an installed image-read failure remain outside that coverage |
| `md6Def` | `assets::animation_rig::declaration`, `assets::bmd6` | host: Catalog-owned ordered resource headers, shared immutable declaration generations and retained parent/model references. Creating lookup and existing-only lookup remain distinct; failed/absent loads stay attached to their actual header. Preload registers lazy identities from the actual primary/reuse manifests; bootstrap promotion and map-marker retirement follow060b60/0661e0/0410f0, with dead read history removed after all generations release. Unused declaration payloads remain demand-loaded. The working-host owner compiled in release4e7683a2 and completed the recorded EotW/Dust/EotW CPU-preparation acquisition and purge route; all 51 common MD6 headers remained unloaded while the three requested Corvo declarations loaded per batch. The earlier ad376ca0 three-map GPU acceptance covers AnimSet ownership and must not be used as MD6 acceptance. Full MD6 render-transition and nonloading-query coverage remains separate from this CPU-worker scope evidence. Joint-helper/pose consumers still have explicit admission limits; no unimplemented consumer is reported as active |
| `midnightScene` | `assets::midnight_scene`, `assets::entities::{midnight,scene_motion}`, `gameplay::scene_motion`, `app::player` | host: supported autonomous machinery clips share immutable map-owned definitions across graphs/playback, with separate clocks and bindings (1405329c0 / 140533460 / 1407d6040); temporary source syntax and lookup cache retire after preparation, final leases retire with machinery. Canonical declaration identities now have demand-only player/motion/animated views, preload/bootstrap/map/persistent/session scope hooks and production cancellation propagation; generic cinematic runtime remains partial. Verified at200df5cf: independent scene scopes, read cancellation and Catalog-history checks passed; paired windowless EotW/Dust/EotW acquisition and retirement completed with matching source content, and sharing reduced projection decodes65 to39. These observations exclude gameplay frames, playback and GPU upload. Verified at371c6435: game/tools compilation, default-library check, scope/cancellation/history observations and paired acquisition/retirement pass. Source021c7586 additionally passes all36 publication/retirement and initial GPU acquisition/removal paths. Earlier four-load source identity/initial pose and retirement observations remain separate; see scope below |
| `model` | `assets::bmodel`, `app::setup` (model class) | partial: shared world/model surfaces upload normal and tangent as SNORM8x4 and colour as UNORM8x4, as installed (bitangent derived in the vertex shader); packed meshes retain both authored half-float UV sets; rigid and skinned model shadow programs keep the game-space position they consume, and vegetation uses additional wind inputs; sheared baked instances keep float vertices. Map acquisition and release use temporary model preparation data and Bevy mesh handles. Windowless EotW and Dust uploads followed by map clear return to the four preexisting host mesh IDs. Pre-level host slabs are sealed before map allocation so map buffers retire after their last level lease. Demand-decoded immutable init/common BML1 sources now share Catalog ownership across levels; Device-scoped immutable common meshes now have transactional publication and separate vertex/index allocation domains; actual GPU ranges, immutable contents, cancelled nonpublication and final release passed at2d666eb6. Persistent free-space lookup reuse passed at02200717, keeping two common buffers across Edge/Dust/Edge. Original static-model loader and retirement are `14026a5a0`, `140259d50`, `140278df0` and `14026a240`, with lookup/purge `1400607f0`/`140060180` |
| `musicManager` | `gameplay::music`, `app::audio::music` | ported: inherited compact definition (140662be0, 141804e20, 1418052b0, 1418054d0), inline ten-request owner (140662fe0, 140663fe0, 1406645e0), stage/threat/stinger decisions (1406647d0, 1406649b0, 1406634c0), start/stop/reset (1406637e0, 1406641e0, 14054ced0). Live admission uses the authored worldspawn audio component and actual entity timespace; stop precedes its output/stream/bank retirement. Host: this client admits a normal gameplay world (AllocGame feature 0x20 also gates difficulty and Kiscule); player callbacks use the app message adapter while request notifications use the shared entity queue, with its native two-word inline payload. NPC perception/combat callbacks require the corresponding NPC producers; this owner does not fabricate them from camera distance or movement. Music scheduling and encoded media remain in the sound owner; see the music playback section below. |
| `navigation` | none | none: no owner yet |
| `Navmesh` | none | none: no owner yet |
| `navmeshLayerSettings` | none | none: no owner yet |
| `navmeshMapSettings` | none | none: no owner yet |
| `NPCVariationDef` | none | none: no owner yet |
| `particledt` | `assets::fx::particle_resources`, `rendering::particles::definition` | host: catalog identity, coalesced immutable acquisition, cached immutable failures, bootstrap/map markers and scoped purge follow 1400607f0/14005feb0/140060b60/1400661e0/140060180; payload decoding is demand driven. Live generations outlast purge through consumer leases; overlays bypass immutable sharing. Caller-local tables retain the existing fast path. Same-build four-load CPU comparison and normal-client GPU-validation route passed; runtime simulation and GPU publication remain with their existing owners. Stage trail strips (1402107b0's per-renderer dynamic idTriangles, vertex format 4) are host: one `ParticlePass` vertex buffer created at the first strip draw, grown to the next power of two and released with the pass. Beam strips (1401d8d50, the same format) use that buffer too. The beam noise permutation window (rva 0x1ae8930, read by 14010dff0) is read from the hash-checked executable once per catalog (`Catalog::beam_noise`) when a loaded definition has a noisy beam |
| `pauseMenuSectionOptions` | `gameplay::options`, `gameplay::pause_state` | host: requested options declarations initialize owned typed sections/state; root syntax retires after initialization, subclass syntax after its last constructor reader, and the actual pause/preparation owner releases typed state. No movie or GPU resources are owned by this CPU declaration layer. Native14137dcc0/140516d70/140516e40; four-load source-retirement and typed-state comparison passed; see scope below |
| `pblock` | `assets::parm_block`, `rendering::render_program`, `rendering::particles::definition` | partial: the installed registry has 96 declarations; typed acquisition and weak declaration/history ownership are connected to particle definitions and retained through runtime tails, and compile in the integrated game build. Metadata is acquired lazily through the shared program library; mutable overlays bypass sharing. FX descriptors preserve `m_parmBlock` but the world FX owner still rejects those systems because per-instance binding and actual masking-pass activation remain unconnected. Original registration is `141351ed0`, value deserialization `14098cdd0`, and particle application `140227cd0` / `140228110` / `1403421e0`. The masking executor is `1403222f0`, registered by `14034fe00`: it binds maskBuffer with scene depth, selects slots 15/16, and preserves material state except depth writes; `render_state::masking_surface_draw_state`, `material_lists::model_masking_admitted`, and `render_model::update_particle_parameters` port the traced rules but await renderer integration. EotW / Dust / Dust return / EotW measured coverage remains 0/33, 0/37, 0/31, 0/33 listed declarations. Complete per-instance binding, target execution and color-grading consumer before lifting rejection. |
| `physhape` | `assets::physworld`, `assets::entities::triggers` | host: trigger physics retains owned query geometry, bounds and cached mass results; immutable trigger HKX source/schema retire after scene initialization, while mutable shapes keep their source. EotW / Dust / EotW releases 332 / 259 / 332 sources and matching geometry/mass fingerprints were recorded. Area, physics and wind preparation share matching immutable source/schema identities through the last consumer; 1,013 reads were avoided across four loads and the temporary cache released afterward. Model collision and machinery requests now route through the physics source owner. The candidate cache of alias targets was removed after the Dust return comparison showed extra temporary storage and slower acquisition with no saved reads. The current source owner now provides demand-only common/init source retention, independent map/read-history leases and retained standalone/alias/ExtraHD query leases; old temporary area-map sharing remains. Its native registry/bootstrap/map/session routes are ported; uncached spatial Polytope/Box mass calculation is implemented, and200df5cf completed paired EotW/Dust/EotW acquisition and retirement. That cohort registered zero physhape headers, so common-source retention/reuse was not verified. The corrected preload admission gate in389ad6ff is verified at371c6435:116 common headers are registered, only one requested payload is resident, common coin source reads fall from3 to1, and final Catalog consumers release. Verified at021c7586 across all36 publication/retirement and GPU acquisition/removal paths. Original 14006a910 pushes the map heap for named maps; physhape is absent from 1400661e0's conditional persistent-type promotion table at 142280ee0. Init/common inherit their caller's scope |
| `physicsMaterial` | `assets::entities::physics_material::resources`, `assets::declaration_texts` | host: Catalog-owned selected headers, lazy shared complete typed values and immutable failures, bootstrap promotion, conditional persistent-map markers and scoped purge. Collision, machinery and world material libraries acquire through that owner. Collision queries retain their existing contiguous value snapshot, while material libraries lease immutable definitions and keep mutable numeric records separately. Editable overlays bypass sharing. Original registration 141352520, construction 14008b640 and common registry rules apply. Installed acquisition, all 314 typed values and contact ancestry, bootstrap/map/persistent/final-lease retirement and independent catalog observations passed at ae50334e; see acceptance below |
| `physSystem` | `assets::physworld::physics_system` | host: Catalog-owned selected headers, lazy shared decoded systems and immutable failures, bootstrap promotion, explicit map markers and scoped purge. Recipes retain generation leases and instantiate independent mutable bodies and constraints. Original lookup and instance boundaries `1401c9630` / `1400607f0` / `14076abc0` / `14008d7b0`. Installed four-map acquisition matches all twelve admitted recipe/mapping inputs. Bootstrap reuse, live-map purge protection, exact read-history release and final consumer release were observed at b7bacad0. Unsupported character-system parser inputs remain explicitly rejected. See physics-system registry acceptance below |
| `physworld` | `assets::level`, `assets::physworld`, `app::physics_scene::level_bodies`, `gameplay::physics_world`, `gameplay::compressed_mesh_query` | ported/source-reviewed: selected map companion is read once; level preparation transfers the retained bytes/schema/shape construction tables into the actual idWorldspawn PhysicsWorld component (140852560), shared canonical body storage and shape owner. Real per-body collision userData, full body generations and the component material table are retained through query/contact consumers. Compressed section/primitive trees, packed keys, triangle/quad/convex leaves, ray/convex/point queries use retained source representation (14124e030/14124f7e0/14124faa0/14127f590), rather than a body per navigation triangle. The existing NavigationWorld representation remains for its separate player-navigation consumer. Component retirement destroys canonical bodies, invalidates contact/query references and drops geometry/material/source leases in order; failed preparation drops the same owners. Host setup records each body before material registration so rollback can retire it, and advances only after registration succeeds. No GPU upload or process-session pin. Combined-build and runtime verification of this new canonical-world admission/query/contact cohort remain pending; earlier static NavigationWorld lifecycle observations do not verify the new paths. |
| `playerLocomotion` | `assets::entities::player::DeclarationSource`, `app::player`, `gameplay::player::animation` | host: inherited declaration syntax is acquired during player setup and shared with arm/body consumers through the temporary setup owner. Runtime body/bob/arm LocoData owns model-specific clip indices, speed sets and transitions; mutable playback remains per node. Generic syntax is dropped after setup consumers, with no frame-time archive reads or permanent source cache. Original registration14138cdb0, common identity1400607f0 and animation update1406f4c70; selected native registry header/purge phases remain a host deviation, not ported |
| `playerMode` | `assets::entities::player::DeclarationSource`, `gameplay::player::decls`, `gameplay::player::states` | host: startup and swimming modes resolve inherited sources during setup; typed rules, default IDs and supported state records move to level-owned runtime StateMachine data. Generic mode syntax drops after the player/arms consumers; no mode-declaration source trees survive in the player runtime. Original registration14138f7d0 and common identity1400607f0. Unsupported player modes are not acquired for runtime use. Selected native registry header/purge phases remain a host deviation, not ported |
| `playerStatisticsManager` | none | none: no owner yet |
| `proceduralLookAt` | none | none: no owner yet |
| `ragdoll` | `assets::physworld::physics_system` | host: Catalog-owned selected headers, lazy shared immutable mapping slices and retained failures, bootstrap promotion, explicit map markers and scoped purge. Original generated identity/read boundaries `14009a3c0` / `14009a530` / `14009a670`. Ragdoll instances retain their mapping generation while mutable bodies and skinning remain separate. Installed four-map definition fingerprints and b7bacad0 bootstrap/map/final-lease observations passed. Session requests survived map purge and reused their identity without IO. See physics-system registry acceptance below |
| `ratLocomotion` | none | none: no owner yet |
| `renderParm` | `assets::render_parameter` | host: Catalog-owned static code-default bytes, coalesced immutable reads/failures and lazy numeric metadata; editable paths create fresh leases. Catalog retirement drops session ownership; renderer/environment/sampler readers share this owner. Original1402d82c0/1402d8310/1402d8820/1400606f0; no native purge marker inferred. Four-load acquisition/storage and installed decal-material observations passed; see scope below |
| `renderProg` | `assets::shader_cache::ProgramLibrary`, `app::scene_preparation`, `app::runtime_materials` | host: immutable compiled indices share Catalog ownership; definitions decode on demand into the level program library, temporary compressed/unpacked RPD/RPVD/UCD buffers retire after conversion/admission, and prepared variants retain their required binding metadata. Validated UCD stage checksums share the level library so material variants avoid re-inflating the same stage. Runtime preparation leases the same library; final level/worker release closes its cursors and drops definitions/variant caches. Original141352730/1402ca9c0/1402c9f00/1402ca440; native GPU-bank publication, source/include validation and optional preload are not implemented by this serialized-source owner. Backend GPU objects retain their existing renderer owners |
| `ruleHandler` | none | none: no owner yet |
| `skeleton` | `assets::edge_skeleton`, `assets::animation_rig` | host: a catalog/path-keyed weak/coalescing Edge skeleton owner serves player body/arms, first-person rendering, rest-skin preparation and physics. Live consumers retain one immutable full skeleton; mutable poses and derived physics rest matrices stay separate. Final-drop tokens retire identity metadata; failed loads and level teardown prune empty entries. Editable overlays bypass sharing. Original lookup/load/purge: `1400607f0` / `14024f2a0` / `140060180`. Parent arrays are no longer copied into every body-camera pose. The full skeleton retains names/inverse binds until the last consumer. The release four-map comparison recorded 225 -> 208 decodes for 225 requests, 17 live reuse hits, 79 matching resource signatures and zero final live identities in both modes. Peak full-skeleton logical payload was 60,006 -> 34,265 bytes. This compares full unshared/shared representations, not historical subset-only player RAM. Walking parent-source medians were 2,905 -> 1,540 thread cycles, with 320 -> 0 copied bytes and one allocation removed per pose. Actual original tag budgets cover additional unimplemented consumers; complete class parity is not inferred. |
| `soundauxbus` | `assets::wwise::auxiliary_resources` | host: demand-decoded immutable bus IDs share Catalog identities, native selected headers/bootstrap/map scopes and purge (141351fa0 / 1400b4460 / 1400b44a0, common resource registry rules). Acoustic zones retain their local ID lookup; bank DSP ownership remains separate. Four-load production CPU acquisition/purge observations passed |
| `soundengineinternals` | `assets::wwise::engine_controls`, `app::audio::AudioMix` | host: supported initialization inputs resolve through one resource reader (141352010 / 1400c84d0 / 1400c88c0); source syntax retires after conversion, copied IDs/ranges stay with the audio session across maps. Unused engine-declaration fields are not retained or implemented. Windowless production-path initialization observations passed |
| `soundevent` | `assets::wwise::event_resources` | ported: lazy selected headers, immutable shared acquisition/failure, bootstrap/map scopes, purge and Catalog release; production acquisition observations passed; see scope below |
| `gamesoundproperties` | `assets::wwise::game_properties` | ported: constructor7e5480/reflection1415a56a0, inherited typed descriptor acquisition through the existing Catalog registry, selected map headers, bootstrap promotion, marker0/1 purge and Catalog release. Actual sound-event and callback-cookie Arcs retain dependencies; execution verification belongs to the coordinated feature build. |
| `soundrtpc` | `assets::wwise::rtpc_resources` | host: typed Catalog identity, selected headers/bootstrap/map phases, immutable failure cache, overlay bypass, purge and final release (1413520e0 / 1400b4510 / 1400b4560 and common registry). AudioMix retains copied IDs/ranges. Original clamp1400b45c0 unchanged; production initialization and four-load scope observations passed |
| `speechBarks` | `src/assets/speech.rs` | ported: demand acquisition, shared metadata and scope purge; host: typed runtime/mailboxes; verification below |
| `speechCharacter` | `src/assets/speech.rs` | ported: demand acquisition, shared metadata and scope purge; host: typed runtime/mailboxes; verification below |
| `speechScene` | none | none: no owner yet |
| `speechVoice` | `src/assets/speech.rs` | ported: demand acquisition, shared metadata and scope purge; host: typed runtime/mailboxes; verification below |
| `staticParticleModel` | `assets::fx::particle_resources`, `assets::particle_model`, `assets::fx::particle_mesh` | host: same catalog header/purge owner as particledt; demand-loaded mesh dependencies inherit the declaration acquisition scope only when creating a new identity, preserving explicit preloaded markers. One immutable payload is shared by emission/render consumers; GPU upload remains the particle renderer responsibility. Same-build four-load CPU comparison and normal-client GPU-validation route passed |
| `strIdFormating` | none | none: no owner yet |
| `swarmGlobalConfig` | none | none: no owner yet |
| `tutorial` | none | none: no owner yet |
| `UIPauseStatisticEntry` | none | none: no owner yet |
| `vault` | none | none: arkJumpDef_Vault resources for NPC navigation (2 installed navmesh/npc_movement declarations), with no production reader. Player vaulting uses its separate player-state/sensor declarations; it does not acquire this resource class |
| `vaultClimb` | none | none: no owner yet |
| `vaultDrop` | none | none: no owner yet |
| `cpntAudio` | `assets::entities::audio`, `app::audio`, `app::player` | host: inherited fields resolve during scene/player preparation. World emitters retain typed settings, event leases and a reference frame. Player arms retain typed sound settings. The generic component text and resolved field caches retire after their preparation consumers. Sound banks and playback retain their separate audio scopes. |
| `cpntAudioListener` | `assets::entities::player`, `app::player`, `app::audio` | host: the selected character's inherited listener fields convert to typed listener settings before the declaration bundle is returned. The active listener is a world/audio runtime object. |
| `cpntFaction` | `gameplay::faction_registry`, `gameplay::faction_manager`, `app::faction_component` | ported: session declaration identities05fc00/0610d0 and real component Initialize/Start/Stop5bd9a0/5bda20/5bdad0; host: Catalog-scoped declaration/header registration and typed Arc leases, independent level runtime matrices/entity registrations, consumed preload gate and final release. Source021c7586 passes paired graph/faction semantic equality and all36 acquisition/retirement. This supplies faction resource/runtime ownership, not unimplemented NPC behavior. |
| `cpntInventory` | `assets::inventory_item`, `app::interaction_focus` | host: the inherited component contributes initial item references. Runtime inventory owns item leases and quantities, with no component text cache retained by those entries. |
| `cpntPickable_Simple` | `assets::entities::{usable,carrying}`, `assets::inventory_item::sources`, `gameplay::pickable_component`, `app::physics_scene` | ported: typed READ_NOTE bindings share the scoped item Arc with the admitted component and read UI; per-batch syntax retires after preparation. Stop cancels pending acquisition, source retirement joins the reader, and component shutdown releases its item after body/graph retirement. The native pickedUp-before-inventory ordering and ordinary readable keyframe/filter/hide branches are connected to the same body. Hold-and-throw fields now share this same definition/component owner; the 2026-11-16 carrying section records its separate runtime/body integration. Other pickup families remain outside this coverage. The200df5cf cohort completed supported readable-body acquisition and retirement across EotW/Dust/EotW. Final371c6435 compiles and passes paired acquisition/retirement; it additionally admits hidden readable physical descriptors without creating color projections. Their six affected variants pass the021c7586 all36 publication/retirement and GPU acquisition/removal sweep. Runtime pickup interaction and general pickup families are not certified by these acquisition observations. |
| `cpntPlayerSensorInteraction` | `assets::entities::usable`, `app::interactions` | host: the selected character's inherited definition supplies the interaction distance and five cast radii (1403b7a40, 1403b8d60). Only the typed sensor settings survive acquisition. |
| `cpntPlayer*` | `assets::entities::player`, `app::player`, `gameplay::player` | partial: observed physics, camera, controller, body, state machine, auto-crouch, lean, mantle, breath and FX-manager fields feed supported runtime owners. Shared player/arm preparation retains field leases until their final setup and screen-effect consumers. This row covers the observed inputs, with unimplemented component behavior excluded. |
| `cpntTrigger` | `assets::entities::triggers`, `gameplay::trigger_volume`, `gameplay::physics_world::{contact_modes,trigger_events}`, `app::physics_scene::trigger_events` | ported/source-reviewed: typed declaration/shape leases are admitted through actual component/body owners. Real key-0 body-event subscriptions feed broadphase mode1 (140ce4cc0), narrow/contact-solver modes2/3 (140cf1c30/140cf1d10/140cf1f00/140cf1fe0), final-phase impulse-limit validation (140cb9c90/140ce9b00), numeric per-userData overlap counts (140095730/14018cf60) and the post-physics dirty-list drain (140094700). Enter/Exit receipts retain acknowledgement cursors across callback failure; retirement emits source Exit before body/userData/listener removal, then clears numeric lists without retaining component or shape resources. Gameplay receiver dispatch uses actual Trigger callbacks140779d30/140779e00 and shared canonical world/shape owners; water/wind receiver completion is tracked by their respective owners. Generated key1 shape properties use the actual sphere/capsule geometry virtuals140ca5f50/140cb3820: the256-point140ba06a0 lattice and existing140b88330 hull owner, with temporary samples dropped after property publication; compressed vector-convex geometry uses140ca3920/140ce1720/140ce1e30 and the same hull owner's140baba50 planar/linear/point fallback plus140b8c950 radius expansion for every dimension. Generic inherited fields retire after preparation, and physhape owns source residency. Combined build and runtime entry/exit/retirement verification for this cohort remain pending; earlier query-driven water/wind behavior is not evidence of these Havok event paths. |
| `cpntWind` | `assets::entities::wind`, `gameplay::machinery_world` | host: typed wind settings feed supported world and trigger wind consumers. The inheritance cache is local to component preparation and drops with its reader. |
| `cpnt*` | `assets::entities` (components of placed entities) | partial: the named rows cover independently traced consumers. The observed health, mana, adrenaline and attribute inputs use the player declaration bundle and typed runtime settings. Other indexed component types may have no consumer. |
| `UI_HUDElement*` | `app::hud_movie` | host: in-game HUD configuration resolves installed state/HUD declarations on its existing movie worker; typed thresholds, bindings and gauge state live with HudMovie, temporary declaration fields drop after loading, and movie/image/font leases use the shared Flash owners. Supported interaction, breath, health and mana consumers are present; this does not claim all HUD families. Source consumer 14078b550 / 14038f7d0 / 140674be0 |
| `playerState*` | `assets::entities::player::DeclarationSource`, `gameplay::player::decls`, `gameplay::player::states` | host: ordered inherited mode/state declarations are resolved during player preparation; only supported state trees survive to typed StateDecl/Midnight construction. Setup subtrees release after their last player/arm consumer; mutable state, clocks and clip leases live with the level player. Unimplemented state mechanics are excluded. Generic native registry header/preload phases remain 1400607f0 / 1400661e0; this host does not pin unused state syntax to a session registry |
| `gameLogicState*` | `gameplay::game_logic`, `app::pause_menu`, `app::loading_movie`, `app::hud_movie` | ported: world-selected transition matrix and stack (140787770 / 1407886c0 / 1407885b0 / 140787510); host: registered in-game, pause, read-note, Journal and map-transition backends retain their actual movie/declaration leases and retire through the existing UI-worker acknowledgement before level support resources drop. This does not register unimplemented states or claim their lifecycles |
| `mainMenuSection*` | none | none: no main menu |
| `menuSectionOption*` | `gameplay::options` | host: supported Controls/Visuals/Audio/Gameplay fields convert to owned widgets, categories, presets and quality tables. Parser edit trees retire after subclass initialization (14137d600/14050a480/14050df80), rather than duplicating typed data through the open menu. Pure format readers retain staging until their caller finishes. Four-load typed-state/source-retirement comparison passed; unimplemented subclasses are not claimed |
### Active implementation: original lifecycle completion

- Camera depth owner retirement (`14036d0c0`, `1402fbe40`, `1402fc6a0`, `140351780`).

### Loading presentation and shared UI acquisitions

Closed movie runtime: `flash::avm2::{Vm,heap::Heap,unit::Unit}` owns per-player objects, classes, methods and decoded bodies.

| Original | Owner / behavior | Status |
|---|---|---|
| `140369120` | `app::loading_screen`: installed startup image before map publication | host: Bevy image composition in the existing gameplay window |
| `1400410f0`, `1408a96e0` | `app::level_lifetime`, `app::loading_screen`: outgoing world teardown and destination acquisition | host: suspend map producers and wait for render acknowledgement, drop map entities/resources, reset scene publications, rerun map startup in the same application. Re-arm all loading gates and movie interaction. Shared catalog/UI/image owners, renderer, clocks, settings and audio output persist. General resource-class purge remains partial; verified host integration: four same-map loads and EotW -> Dust -> EotW retain one window/device/output; exact counts and memory in docs/loading.md |
| world/render target teardown | `bevy_backend::shadow_pass`: outgoing shadow target and descriptor ownership | host: map-boundary release clears directional/local target references, prepared caster records, alpha material views and mesh/resource bindings, while preserving compiled pipelines/samplers and upload capacity. Before correction, actual GPU diagnostics showed 3/6/9 static-cache textures after three map loads; verified: three textures / 60 MiB on all four repeated-map loads |
| `1400473b0`, `1400479a0` | `app::loading_movie`: installed mapinfo data and authored Iggy layout/callbacks | partial: mission/map text, image, shuffled tips, actual resource progress, authored continue/close callback connected; cinematic and saved-transition variants remain outside this direct-map flow |
| `1400607f0` -> `14005feb0` | `flash::bitmap_resources`: shared immutable compressed library images; `app::resident_images`: shared game-image handles; `gameplay::map_info`: shared immutable parsed declarations | host: Arc registry lifetime; acquisition returns the resident identity, movie state remains separate; forced purge classes remain partial |
| `1410150f0`, `14101d290`, `14103bb40` | `flash::iggy_functions` / `flash::render` / `bevy_backend::flash_ui`: named game image bound to Bitmap | host: binding obtains the resident image's dimensions before layout; bounds/drawing use those dimensions and full UVs. Display objects and submitted draw lists own shared opaque binding leases (14101d160); publishing forwards those handles instead of reacquiring names. Map purge drops non-common UI registry entries while actual consumers retain their leases; init/common identities survive. Worker-to-main request/reply transports the synchronous callback without blocking the window thread. Cross-domain image identity remains incomplete |
Expected cost of this change: `level_prepare::prepare_level` moves its existing parsing off the event/render thread, without changing the parsers or geometry.

### Responsive loading and load fade

Contact-sound declaration admission (`1400661e0` listed resources) stays in `app::audio::contacts`.

| Original | Owner / behavior | Status |
|---|---|---|
| `1400661e0`, `1400607f0` / `14005feb0` | resource acquisition with pre-registered identities | host: `bevy_backend::asset_preparation` prepares CPU payloads using the existing asset handle providers; `app::setup_commands` reserves entities with the live world's remote allocator. `app::scene_preparation` runs the existing setup implementation on the acquisition worker and transfers payloads/commands once. Canonical asset stores, shared resource caches and GPU uploads stay in their existing owners. Scene base-image bytes are read by the same texture owner on that worker; common/map GPU upload phases remain separate. Audio owner data moves to that worker while map systems are suspended, retaining its resource identities/output and shared-bank backing; the same bank/event preparation helpers serve synchronous diagnostic callers. Screen-shadow/depth preparation runs before setup transfers the catalog. GPU attachment/mesh/buffer readiness precedes camera activation; forward and shadow submissions precede continuation. EotW -> Dust -> EotW completes without shader errors; remaining subsecond loading stalls are under investigation (docs/loading.md) |
| renderer-complete handoff | `bevy_backend::display_scene`, `app::texture_streaming` | host: initial gameplay readiness requires successful atmosphere/camera/lens composition and initial visible image residency, in addition to pipeline/upload gates. No timer substitutes for missing rendering |
| `1408aac09` / `1408aac1f` / `1408aac49`, `140166f60`, `140166e40`, `140167170` | `assets::fx::fade`, `app::loading_fade` | partial: read world initial/later-load declarations and durations, parse colour/opacity curves using the existing partial-edit array readers, advance/sample the fade after loading. Host: black loading cover is a persistent UI node below the authored Flash presentation, then fades into gameplay. Native priority/listener arbitration and script-triggered fades remain separate. Direct first launch maps to the initial-load variant; later host map commands map to the later-load variant. No save-game mode is inferred |
### Acquisition descriptors: completion and measurement

Expected gain: release each map's parsed source request list after assembly, then release the combined list and its progress hash/chains after the loading presentation closes.

### Stream format acquisition

Original `1411606d0` takes source format/frame count from RIFF metadata and `141149320` handles the pre-data loop record.

### Glyph page residency and updates

Original `14107b7e0` creates one R8 page when player+0x468 is empty; `14107b2d0` uploads only a bordered glyph rectangle through GDraw+0xa8.

### Animation resource ownership

Original `14024adf0` replaces/releases the previous resource buffer at +0x48, then allocates only the authored Edge blob (+0x54 size rule) under TAG_ANIMATION.

### Stream classification in acquisition progress

`140068800` reads the resource-index flags into record+0x4a0.

### Authored Iggy bitmap mip chains

Original `1402e2c00` takes the raw entry's mip count from byte+5, builds one subresource record for each authored mip, advances by ceil(width/blockEdge) * ceil(height/blockEdge) * blockBytes, and creates the texture with that count.

### Pending sound acquisition ownership

Source inspection found a pending-event lifetime defect: both ordinary and FX queues discarded completed StreamHolds whenever any other source was still loading.

### Session shader metadata reuse

Shader metadata catalog acceptance (2cf152fb).

### Prediction correction: selected-source admission

The pre-change statement specified selected-only reads and voice-owned residency, but did not specify a quantitative CPU prediction.

### Scene and named-UI image views: implementation prediction

1402df8c0 resolves the registered image through 14005feb0 and acquires its current SRV with 1402bd380.

### Sound property-chain ownership: prediction before implementation

Original first-owner actor registration (`1410f2370`/`1410f2270`) and node initialization (`1410de430`, `1410deb00`) retain authored properties on actors.

| Level | Independent chains | Shared chains | Removed chain bytes |
|---|---:|---:|---:|
| EotW | 30,302 / 43,882,288 | 12,822 / 17,602,144 | 26,280,144 |
| Dust | 29,521 / 42,336,448 | 11,881 / 15,857,296 | 26,479,152 |
| EotW return | 30,302 / 43,882,288 | 12,822 / 17,602,144 | 26,280,144 |
These are actual flat Arc slice/header and nested Vec capacity bytes from live weakly observed chain allocations; the weak lookup table/diagnostic metadata and allocator reservation are excluded.

### Init/common animation reuse: prediction before implementation

The previous one-map animation-cache candidate was correctly reverted: 200 requests were 200 distinct clips.

### Tiled-light upload staging: prediction before implementation

The ported `1402f7260` producer already prepares 112-byte lighting records and 48-byte cull packets; shadow records are 144 bytes.

### Cube/array image identity and staging: prediction before implementation

WaterImageSources already canonicalizes authored aliases to one Arc chain per resource.

### Verified typed-image and lighting-staging ownership (2026-11-04)

Source c9b2206 completed the production EotW -> Dust -> EotW route in both copied/separate and shared modes, exit 0 each.

| Affected operation | Copied/separate | Shared | Scope |
| --- | ---: | ---: | --- |
| Cube/array uploads | 8 | 4 | Three-map route |
| Cube/array upload payload | 41,592,992 B | 36,000,928 B | Cumulative logical bytes |
| Caustics uploads | 5 | 1 | Same common source across consumers/maps |
| Procedural image uploads | 12 | 2 | One session factory instead of six |
| Procedural upload payload | 1,579,008 B | 263,168 B | Same generator CRC ad10a461 |
| TLF intermediate allocations | 1,016 | 0 | First map: exactly 254 preparations |
| TLF intermediate copy bytes | 3,710,432 B | 0 | Same first-map upload count/bytes |
| TLF required queue uploads | 762 / 2,930,144 B | 762 / 2,930,144 B | Unchanged first-map submitted record volume |
Shared sources retired 36,700,160 B of used CPU staging capacity during the route.

### Resolution replacement: investigation before changes

Source inspection finds replacement Options for ocean colour/underwater targets, one current camera configuration, and a host texture-cache retirement age of three frames (`vendor/bevy_render-0.19.1/src/texture/texture_cache.rs`).

### Water material preparation: prediction before ownership cleanup

The typed water owner still retains three preparation-only fields: a copied MAIN name, the pre-specialization option dictionary, and copied declaration bytes.

### Fixed inline ocean images: prediction before consolidation

OceanScene currently uploads four authored 2D masks itself while the main-world WaterImageSources retains their compressed chains.

### UI image-cache bounds: prediction before implementation

Native fill submission `141089760` validates static gradient handles through `14107cf80` (+0x78 callback), but invalidates morph-gradient associations through `14107cea0` (+0x90) before generation.

### Original Institute image residency capture (2026-11-04)

The user confirmed the loaded level was Institute.

### Edge of the World environment-image streamer evidence

The user loaded Edge of the World in the full Steam process.

### Common placed-model residency scope

The installed common manifest contains 131 static `model` entries and 88 `baseModel` entries.

### Texture-event diagnostic allocation prediction

`StreamingDiagnostics::texture_event` discards events immediately unless `DH2_TRACE_TEXTURE_STREAMING=1`, but each of its 15 streamer call sites first constructs a formatted `String`.

### Texture completion and upload scratch prediction

The read-completion consumer collects a temporary vector and immediately moves its items into its existing `ready` queue.

### Completed-read path ownership prediction

Each received image read clones its indexed resource path before handling the result, but uses the clone only for immediate diagnostic or error messages.

### Fog curve resource ownership

The original `1402edb60` constructs a temporary curve-image builder on the stack; `1402ade20` acquires the `.curvefloat` declaration and calls `1402add00`, which fills 4,096 float samples, and `1402adf20` creates and uploads the image.

### UI library session scope

The production loading/pause route acquired 12 bitmap libraries.

### Map-info lookup prediction

Map-info catalog ownership prediction (2026-11-10).

### Map-info lookup result

The same-binary EotW low / Curator boat / Dust / EotW low / EotW high route completed in both modes.

### Loading read-history ownership investigation

The original load loop at `1400661e0` advances its request cursor after `1400607f0` acquires the indexed resource identity.

### Probe-network staging prediction

The original network loader `1402b15e0` reads from its input stream and acquires probe identities while loading; it does not need the rewrite's whole source file to remain live after decoding.

### Animation history and probe staging results

The same-build four-load EotW / Curator boat / Dust / EotW comparison completed in both probe-staging modes.

### Contact declaration reuse prediction

`app::audio::contacts::texts_at_load` rereads its complete init/common/map contact, physics-material and sound-event list for every world, then stores per-level decoded text.

### Streamed probe and shared declaration results

All 36 installed probe networks were parsed by both the buffered stream and the prior whole-input path; all parsed-record fingerprints match.

### Stream completion and mutable manifest correction

The former whole-member archive reader reads one byte past the indexed decoded size, which both detects oversized output and forces compressed trailer validation.

### Archive, player rig and loading-history comparison

The two production clients completed EotW / Dust / EotW without errors.

### Physics-material sharing prediction

Installed world-physics acquisition recorded 134 reads of 45 distinct physics-material paths in EotW (89 repeated reads, 3,261 repeated decoded bytes), 115 of 41 in Dust (74, 2,548 bytes), and 114 of 40 in Institute (74, 2,387 bytes).

### Physics-material sharing result

The separate/shared EotW / Dust / EotW production clients both exited 0.

### Area-environment preparation result

EotW / Dust / EotW separate and shared production clients exited 0.

### Immutable trigger source retirement

The retained/released EotW / Dust / EotW clients exited 0 with identical trigger geometry and root-mass fingerprints and matching area, collision, contact and recorded rendering-resource fingerprints.

### Environment-volume ownership and trigger overlap

The EotW / Dust / Dust return / EotW retained-versus-compact production clients both exited 0.

### Localization value ownership

`1401653e0` and `140165420` resolve numeric IDs and text keys to the same original language-dictionary entry.

### Physics-shape scope evidence

Demand-loaded bootstrap shape ownership prediction (2026-11-14).

### Immutable world and reflection buffer ownership

Host: `app::world_instances::WorldMatrices` owns one immutable GPU matrix buffer per level, shared by world shadow and water consumers; CPU world-query matrices remain in the scene.

### Model, particle and camera-metadata scopes

The host keeps static model read-history credits through preparation, render release and the end of level teardown.

### Common declarations and level material history

Host loading history now borrows the already retained common declaration text owner rather than allocating a second copy of each name.

### Player declaration setup ownership

The host shares a successful immutable player declaration preparation among arms, player setup and underwater effects during one level setup.

### Editable declaration, animation and UI resources

The host catalog's editable layers can change their file contents without a new catalog identity.

### Combined manifest lifetime

The combined level request list now leases the existing init and common lists and the active map list as three immutable sections in their authored order.

### Particle parameter-block publication under integration

`assets::parm_block` now exposes the last authored numeric assignment without copying its declaration.

### BMD6 owner comparison: remove a disproven cache

The integrated debug client at `f6c186c` completed Edge of the World -> Dust District -> Dust Return -> Edge of the World in both separate and shared modes.

### Particle simulation versus ocean readback scheduling

The shared gameplay FX-owner migration must preserve this original ordering: `1403619d0` dispatches render-world vtable `+0xe0` (`14023ad00` -> `1402031e0` -> `140202740`) to submit `arkParticleSystemTask` work; `+0xe8` (`14023aea0` -> `1402037c0`) waits for that task group and `+0xf0` finalizes it.

### First-use sound preparation scheduling

Host owner: `app::audio::acquisition::SourceJobs`.

### Runtime initial-image failure retirement

Original `1402ea140` reports an invalid binary base image through `14005f790` with code `0x0d`; that path is fatal (`140166830`), rather than a successful acquisition or an invented white/default image.

### Shared skeleton and body-camera pose: release acceptance

Release game source `a8fc323` compiled successfully.

### Catalog-owned read history

Host owner: `loading::ReadHistory`, selected by immutable `archive::Catalog` identity.

### Action-only arm geometry capture

`app::player_arm_capture` records at most 64 camera/palette snapshots per model/action only with `DH2_DEBUG_HAND_GEOMETRY=1`.

### HUD ownership and sensor scheduling integration (2026-11-05)

`app::hud_movie` uses the installed HUD movie and the existing Flash player, font, bitmap and GPU texture owners.

### Reusable penetration scratch (source integration, 2026-11-05)

`convex_support::solver::PenetrationScratch` is a lazy query-owned host workspace for 140c231b0's bounded penetration search.

### Scaled compressed cast preparation (source integration, 2026-11-05)

`gameplay::compressed_cast_scaled` ports 14124faa0's scaled-target setup: query calcAabb uses the original world frame, with columns multiplied by query scale and shape-info offset added directly to translation.

### Component slot destruction and failed acquisition (2026-11-05)

`component_state::pool::ComponentPool::release` and `component_state::roster::ComponentRoster::release` port 14048ff20's slot release through 14048ff80 before the virtual destructor.

### Music-track clip timing (source implementation, 2026-11-05)

Historical acquisition-only status below; the 2026-11-15 music playback section records the completed scheduler and current live resource owner.

### Retired catalog accounting (2026-11-05)

Host read accounting now clears the retired active catalog's play flag and releases both manifest lookup buffers, alongside its existing history and manifest release.

### Acquisition-batch production transitions (2026-11-05)

The a85088d game build completed EotW -> Dust District -> Dust Return -> EotW in one production client, exit 0, with no panic/ERROR/client failure.

### Host archive-session teardown

Hidden rigid render predicate correction (2026-11-14).

### Audio session producer drain and final cache retirement

Host integration for the existing Wwise source lifetime (`141122400` / `1410f1910`) and dedicated streaming/preparation owners (`1400bc8f0` / `1410bf740`): `app::audio::session` now closes admission, drains work leases acquired before map preparation, event-decode and stream-read submission, then retires the prepared MEDIA/STREAMED and Vorbis header/setup cache roots.

### Empty declaration acquisition

The installed `generated/decls/fx/models/effects/empty.fx.decl` is a valid six-byte empty object.

### FX release error ownership

`WorldParticleState::retire` retains its live instance slot while particle, decal, sub-effect and sound chain releases can still fail.

### World FX release at the host level boundary

`LevelLifetime::clear` now invokes the existing `FxSimulation` owner's explicit world shutdown after the outgoing GPU publication acknowledgement and before removing its supporting resources.

### Journal construction and readable focus repair (2026-11-09)

Release acceptance: main85690fa6 built both game and tools successfully with unchanged committed source.

### Journal focus and mantle corrections (2026-11-09)

Journal keeps its existing per-open Player/library/image owner.

### Shared skeleton retirement race (2026-11-09)

Prediction before the correction: EdgeSkeleton's final release currently checks the header Arc count and name-table entry, but not the header's payload state.

### D3D12 immutable sampler-index ownership: prediction (2026-11-09)

Completed main6b15daea EotW quality A/B/C/A/B/C/A capture exits0.

### Retained declaration-family audit and allocator result (2026-11-09)

The saved147-consumed-kind audit was compared with current consumers, not with the old ledger's unimplemented labels.

### Particle declaration failure lifetime (2026-11-09)

Prediction before the correction: ParticleResources retains Result entries, but retire_unused currently deletes every Err, causing the same immutable failed declaration to be read/parsed again after cache retirement.

### Sampler-buffer comparison and consumed-class coverage (2026-11-09)

Releasea348ba7e, same executable with separate/shared controls, completed both seven-step quality routes with exit0 and no validation/panic/allocation-leak errors.

### Animation preload override and deferred initialization (2026-11-09)

Prediction before implementation: source0661e0's selected-kind pass calls 0607f0, then explicitly writes resource+24=1 even if lookup returned an existing record (resource-preload-return-flow-fixed.c).

### Particle catalog identities: prediction before acquisition observations (2026-11-09)

Original 1400607f0/14005feb0 reuse one class/path identity; 140060b60 promotes existing bootstrap headers, 1400661e0 explicitly writes marker 1 for its selected classes even on an existing identity, and 140060180 purges the selected marker.

### Shader-index session retirement: prediction before implementation (2026-11-09)

Original cache DAT_142be6ee0 is constructed once by 140064e00 -> 1402c8d50, initialized by 1402ca800/1402ca9c0 and destroyed at engine exit (including its 1402c8eb0/1402c8ee0/1402c8f30 backing containers).

### Kiscule declaration scope: prediction before implementation (2026-11-09)

The current FxDeclarations table shares graphs between instances within a level, but each new table reads/decodes the same declaration again.

### FX parent acquisition and temporary declaration lifetime (2026-11-09)

Original FX registration is 1413630d0; its base parser 140022fd0 acquires the named parent through 1400607f0, copies its reflected typed state, then applies the child's edits.

### Owned declaration-text handoff: prediction before implementation (2026-11-09)

The existing declaration_text reader already preserves the signed-byte lexer behavior of 140135f70/140135ff0/140136028.

### Sound-event declaration ownership (2026-11-09)

Prediction before measurement: one immutable typed declaration per Catalog/path should remove repeated reads/parses across placed components, listed-event preload, world FX and contact FX.

### Mass-property scoped ownership (2026-11-09)

Prediction before measurement: keep the existing preparation-local fast lookup, with Catalog ownership underneath, to avoid decoding surviving common/same-map resources on repeated loads.

### Auxiliary sound bus lifecycle (2026-11-09)

Prediction before measurement: each requested immutable soundauxbus should decode once per surviving resource scope instead of once per map.

### Sound RTPC lifecycle (2026-11-09)

Prediction before measurement: route currently supported engine-initialization RTPC declarations through their class owner rather than direct Catalog reads.

### Floating render defaults: namespace/edit-generation correction (2026-11-09)

Prediction before correction: ProgramLibrary::parameter_value_metadata already bypasses its cache when the supplied Catalog differs or its declaration is editable, but registered_float_vector does not.

### Autonomous motion scene ownership (2026-11-09)

Prediction before implementation: scene_motion::load currently caches one parsed MotionClip per path but deep-clones its groups/keys into each entity Graph; every Play action clones the entire clip again and then once per bound group.

### Player Midnight sound-event ownership follow-up (2026-11-09)

Audit correction: the earlier sound-event owner integration missed player Midnight prepare_sounds, which directly read declarations and parsed IDs once per scene.

### Blueprint preparation ownership (2026-11-09)

Prediction before implementation: expanded_model_placements currently reads/parses a blueprint for every placed instance, independently during machinery and render setup.

### Audit allocator label lifetime correction (2026-11-09)

Prediction before implementation: load_timing::mark currently Box::leak's a freshly formatted label on every call, including repeated labels and sound/streaming labels containing variable counts/durations.

### Options declaration staging retirement (2026-11-09)

Prediction before implementation: options::read builds typed SectionDecl settings/categories, Controls gamepads/presets and Visuals quality tables, but retains the complete generic edit tree in every live SectionDecl.

### AnimBasic immutable item ownership (2026-11-09)

Prediction before implementation: BasicRig is shared by live usable instances, but AnimBasicNode::clone deep-copies its immutable alias/clip-index/blend item Vec and alias strings into each placement.

### Difficulty declaration ownership (2026-11-09)

Prediction before implementation: player and options create independent mutable Manager state by reading the same immutable difficulty manager/preset sources.

### All-level CPU acquisition and retirement coverage (2026-11-09)

The clean557dbc1a game/Tools build completed actual CPU preparations for all36 installed level manifests in one Catalog: boat maps, both chaos variants, interiors, return maps, menu/tutorial and Void maps.

### Player mode and locomotion source-lifetime review (2026-11-09)

Installed inventory:3 playerLocomotion resources/150207 source bytes, including2 inherited character declarations;15 playerMode resources/50044 bytes, including2 inherited default modes.

### Archive identity and sound diagnostic shutdown (2026-11-09)

Host catalogue identity acceptance: coherent dev game/tools06ad18dc completed from clean unchanged source.

### Sound cache container retirement (2026-11-09)

Prediction before implementation: existing final-session MEDIA/STREAMED/header/setup retirement clears entries but leaves process-static HashMap backing allocations resident.

### Windowless render-asset lifecycle observation (2026-11-09)

The previous windowless publication observer intentionally ran no render extraction/preparation, so its unchanged device allocator totals cannot establish GPU asset retirement.

### Host mesh allocation failure rollback (2026-11-09)

Source audit found that SlabAllocator::allocate_general reserves an offset before requesting backing-buffer growth, but skips a slab on CantGrow without freeing that reservation.

### Runtime material acquisition cancellation

Host worker audit found that a running material batch could continue resolving further meshes, decals and images after level cancellation or request supersession.

### Layered water image acquisition on the GPU

The installed windowless EotW and Dust District routes from 56a90471 explicitly acquired their prepared water sources through LayeredImageSource and completed with exit zero.

### Common static model source reuse

Original lookup 1400607f0 reuses resource identities and 140060b60 promotes bootstrap residents.

### Isolate pre-level GPU mesh slabs

Prediction before change: once the first scene publishes its mesh IDs, stop assigning new allocations to the already initialized bootstrap slabs.

### Installed shader stage admission metadata

Prediction before change: 1402ca440 has a stage-indexed resident path and reads and inflates the UCD span only when no resident payload exists.

### Render placement staging transfer

Prediction before change: the original render assembly 1401bc1f0 resolves child models into ordered instance records.

### Bootstrap intrinsic image placement

Prediction before change: original 14036f800/14005fde0 registers intrinsic resource identities with class 2 and the renderer's image initialization 1402ec020/1402f5920 invokes the builtin generators before map acquisition.

### Loading movie bitmap lifetime

Prediction before change.

### Preserve authored static model UVs

Original 14026a5a0 / 140259d50 reads the BML1 triangle records with half-float UVs.

### Host performance overlay ownership

Prediction before change.

### Wwise bank read backing

Original 1400bd510 selects the common, init and map packages and 1400c97e0 / 1400c0360 releases map banks independently.

### Compiled world UV staging

The original dispatcher 140295fa0 routes the installed BWM version word 0x00010015 to 1402974c0.

### Scene worker cancellation

Prediction before change.

### Stream compiled world geometry into shared sections

Prediction before change.

### Packed mesh position staging

Prediction before change.

### Vertex probe upload staging

The installed PNW reader 1402b15e0 supplies typed probe records.

### World geometry release before base textures

Prediction before change.

### Probe vertex source retirement

Prediction before change.

### Retire collision acquisition staging at its last consumer

Prediction before change.

### Direct acquisition of separately streamed mips

Separate mip read history prediction (2026-11-10).

### Retire replaced scene images after the last view owner

Prediction before change.

### Keep collision decoder detail on its audit callers

Prediction before change.

### Direct acquisition of whole inline image payloads

Prediction before change.

### Runtime material batch publication

Prediction before change.

### Runtime FX image binding retirement

Prediction before change.

### Abandoned runtime texture reads

Prediction before change.

### Parsed Iggy worker ownership

Prediction before implementation.

### Vorbis decoder cache keys

Prediction before implementation.

### Installed localization dictionary lifetime

Prediction before implementation.

### Cancelled texture acquisition

Prediction before implementation.

### Usable rig and LOD0 acquisition

Prediction before implementation.

### Runtime skin publication ownership

Prediction before implementation.

### Usable animation skin-source storage

Prediction before implementation.

### Runtime particle acquisition cancellation

Prediction before implementation.

### Usable animation read withdrawal

Prediction before implementation.

### Wwise Vorbis setup packet acquisition

Prediction before implementation.

### Raw declaration buffer handoff

Prediction before implementation.

### Iggy string buffer ownership

Prediction before implementation.

### Edge clip joint weight backing

Prediction before implementation.

### Physics material packing constants

Prediction before implementation.

### Component class metadata session ownership

Prediction before implementation.

### Typed physics material resource ownership

Prediction before implementation.

### Contact preparation catalog context

The scene acquisition worker owns the exact Catalog and archived map companions.

### Audio preparation source context

Original bank selection 1400bd510 / 1400c0cb0 loads the preparing map's packages, and declaration acquisition 1400607f0 uses its resource manager.

### Canonical trigger body retirement (2026-11-14)

- **Prediction before implementation:** supported trigger Stop/deinitialize will return their existing body and final motion slots to their owning free lists, destroy per-body event chains, and unregister mutable-shape observers.

### Autonomous skeletal scene recovery (2026-11-14)

`assets::entities::scene_motion` now retains supported skeletal plus motion definitions as shared `Arc<AnimatedMotionClip>` values.

### Canonical Midnight declaration owner (2026-11-14)

Owner: `assets::midnight_scene`, shared by player preparation, autonomous motion and skeletal scene acquisition.

### Ordered sound-object return and acknowledgement (2026-11-14)

- **Prediction before implementation:** accepted FX tickets remain in their existing queue while media is pending, submit before the object's return, and retain their declaration/source leases until actual voice or delayed action completion.

### Rigid-body source leases and retireable geometry (2026-11-14)

Prediction: admitted rigid components retain their actual primary/extra-HD shape, wrapper identities and resolved material table through body and callback retirement.

### Session quit uses the canonical level retirement boundary (2026-11-14)

- **Prediction before implementation:** a normal quit/close will request the same component/FX/audio teardown as a map handoff, before Winit clears owners.

### Canonical per-body activation wrapper (2026-11-14)

- **Prediction before implementation:** added/removed/destroyed publication updates one compact per-slot state.

### Admitted entity graph and pickup receiver ownership (2026-11-14)

`gameplay::effects::instances::FxGraphInstances` remains the single manager for declaration instances and map FX.

### Body-owner interface integration correction (2026-11-14)

The cohesive compilation exposed two source integration defects.

### Document rigid component composition (2026-11-14)

The ordinary readables' actual authored RigidBody records now instantiate the shared `808ea0`/`809d80` owner in PhysicsScene, using the same declaration Arc, standalone/alias/ExtraHD shape leases, canonical materials, motion properties, and world body.

### Portable readable consumers (2026-11-14)

Sleeping readable rigid admission (2026-11-14): the read-only installed map metadata census `artifacts/readable-rigid-installed-20261114-v2.json` found 17 authored dynamic document bodies (one Dunwall book and eight Institute notes in each chaos variant), all `m_startAsleep=true`.

### Unpublished physics preparation cancellation (2026-11-14)

- Owner: `app/physics_scene/preparation.rs`, borrowing the canonical scene, component registry, managed identities and query world.

### Host preparation failure identity (2026-11-14)

The existing Initialize/Start host boundary reports the actual component handle and authored entity name before canonical rollback retires them.

### Modal movie retirement on level teardown (2026-11-14)

`PauseMenu::begin_level` now sends the existing modal-worker `Clear` with the new world epoch, in addition to clearing the main-thread modal session.

### Uncached spatial convex mass (2026-11-14)

Prediction before integration: admitted spatial ConvexPolytope/Box resources without serialized0xf100 properties now complete the same original mass path instead of rejecting Initialize.

### Supported sound-post cookie and playing-ID ownership (2026-11-14)

Source: `1400c4550` reserves a cookie before posting and stores the actual `1410c95f0` playing ID; `1400c6030` exhausts at sixteen retained cookies per sound object; `1400c47a0` dispatches End before returning its cookie.

### Demanded attachment joint frames (2026-11-14)

The installed readable-body census finds three tag-bound variants, all on the same MD6 PhysicsSystem parent class.

### Live detached-body motion restoration (2026-11-14)

`WorldStorage::dynamic_single_body` extends the existing singleton mode cursor with c86800(type2).

### Playback backend capability at acquisition (2026-11-14)

Source4fe3d1dd compiled both targets and passed scene scope/cancellation/history observations.

### Usable pose acquisition for bound dependencies (2026-11-14)

The completed47ed71f6 run compiled both targets, passed independent source scopes, and actually loaded/retired Edge of the World.

### Batched component Stop acknowledgements (2026-11-14)

- Owner: `gameplay/component_state/lifecycle.rs`, existing canonical component registry.

### Header admission gate reconciliation (2026-11-14)

The200df5cf paired observation exposes a prediction mismatch: midnightScene sharing reduces projection decodes from65 to39, but every physhape report has zero registered headers and no common source hits.

### Hidden readable physical-resource descriptors (2026-11-14)

Original `140808ea0` requires the entity's actual RenderModel descriptor (`entity+0xf0`) and reads its model name and entity scale for `14008c840` shape acquisition.

### Combined resource-owner acceptance, source371c6435 (2026-11-14)

Completed report: `artifacts/coherent-resource-owners-20261114-20261114T193621Z-eaa6af67/result.json`.

### Managed parent reference admission (2026-11-14)

Reflection1417f3bf0 declares bindParent as idManagedClassPtr<idEntity>.

### All36 owner retirement, source5302eabf (2026-11-14)

Publication report: artifacts/coherent-all-level-lifetimes-20261114-20261114T201835Z-eff86fdf/result.json.

### Cloth-split MD6 selection and header ownership (2026-11-14)

Source0c5a99b6 restores the prerequisite native088c10->087820/087a20 before 1c8cf0 loads an MD6 mesh.

### Final combined lifecycle acceptance, source021c7586 (2026-11-15)

Exact owner source021c75862f188ad87f187daca7584e09fec24655.

### Reopened active lifecycle work (2026-11-15; runtime evidence pending)

The initial021c all36 publication/removal acceptance is retained with its original scope.

### Character-dependent startup object selection (2026-11-15)

Host: assets::entities::character_selection folds deterministic authored LoadingEnd/declaration/TestBool/Destroy paths before placements and component acquisition.

## Music playback and gameplay owner (2026-11-15)

`assets::wwise::PlaybackBanks` resolves music through its existing global actor namespace.

### Loading audio admission and paused music retirement (2026-11-15)

Correction to the preceding live observation: exiting directly from running play did not cover exiting the real pause menu.

### Audiograph recording playback and declaration ownership (2026-11-15)

Expected costs before implementation: idle playback performs no acquisition, decoding or per-frame allocation; selecting a recording acquires only its localized speechBarks and referenced speechCharacter/speechVoice metadata.

### Executable mission objective ownership (2026-11-15)

Expected costs before implementation: the selected worldspawn gameflow manager acquires its reachable tree definitions once behind loading.

### Inventory-demanded first-person equipment model lifetime (2026-11-15)

Owners: `app/player_arms.rs` remains the sole first-person surface/material, probe-query, depth-hack and GPU skinning owner.

### Shared player system acquisition and casting integration (2026-11-15)

Prediction before implementation: damage declarations use the existing catalog marker registry, and player power/mark fields reuse the resolved player bundle before its generic source is released.

### Player ranged state admission and action lifetime (2026-11-15)

- Owner: `gameplay/player/combat.rs` and the existing player state machine.

### Player slash rule-handler source and instance owner (2026-11-15)

Prediction before implementation: demand acquisition retains one immutable typed rule handler through the Catalog class registry and one sequence cursor per rule on each actual player state machine.

### Player system composition and managed lifetime (2026-11-15)

Prediction before implementation: source preparation runs behind the loading screen and retains the canonical declaration/rig/model/clip/sound owners.

### Equipment switch state and owned animation lifetime (2026-11-15)

Prediction: source equipment requests retain each actual still-owned animation entity once and swap the selected tree only at admitted state callbacks.

### Melee player-action animation and equipment lifetime (2026-11-15)

- Owners: `gameplay/player/combat.rs`, existing state machine, and canonical `assets/slash_rules.rs` / `gameplay/player/slash_rules.rs`.

### Projectile declaration and flight boundary (2026-11-15)

`assets::projectiles::Sources` projects the inherited concrete `arkProjectile` and `cpntprojectile` declarations through the existing entity/component resolver.

### Windblast rigid receivers and shape query ownership (2026-11-15)

`app::windblast` retains each resolved entity descriptor and cpntWindblast projection once through actual instance/query/effect retirement.

### Blink runtime and movable FX placement (2026-11-15)

`app::blink` retains the selected typed Blink, Blinking-state and BlinkToMantle declarations.

### Player weapon admission and retained source frames (2026-11-15)

- Owners: existing `gameplay/player/{mod,weapons,midnight}.rs` and the canonical equipment rig/pose owner.

### Actual equipment audio casting (2026-11-15)

- Owners: existing player Midnight, equipment tree/entity binding and sound component owners.

### Midnight local conditions and named graph loops (2026-11-15)

- Owners: canonical `assets/entities/midnight.rs` projection and `assets/midnight_scene.rs` declaration lease; the existing player Midnight manager owns only per-instance bool values and loop counters.

### Power-owned FX dependency reservations (2026-11-15)

`host`: the canonical `app::usable_effects` owner now admits reserve-only dependency requests alongside playing owners.

### Prepared host entity reservation lifetime (2026-11-15)

Prediction before implementation: only canceled, unpublished Bevy entity IDs return to their actual world's allocator.

### Blink exit and retained Falling damage debt (2026-11-15)

`ported`: `140858760` snapshots the actual active Falling instance before Blink activation.

### Player physics authored impulses (2026-11-15)

`ported`: `PlayerPhysics::add_impulse(direction,strength,duration)` follows `1407fcb80` and `1401b30f0`: only positive authored strength/duration are admitted, direction remains unchanged, elapsed starts at zero.

### Far Reach state27 motion (2026-11-15)

Prediction before implementation: parse the installed state declaration once and retain only typed values; state motion performs vector arithmetic without allocating world entities, physics bodies, resources, or a second query world.

### Selected weapon Think and upgrade animation dispatch (2026-11-15)

- Owners: existing player weapon component runtime and canonical upgrade child animation owner.

### Equipment entity instances and admitted attachment changes (2026-11-15)

- Owners: existing equipment declaration/tree owner, equipment state callback owner and shared first-person renderer.

### FarReach body/hand leaves and traveling beam (2026-11-15)

- Owners: canonical Rig/Clips demand acquisition; existing body/arm pose owners; `gameplay/player/body/grapple.rs` owns compact input/beam state.

### Player-wide hard and code body-part requests (2026-11-15)

- Owner: `gameplay/player/body_parts.rs`, stored once in `Player` and borrowed through `Frame` by both main and swimming state machines.

### Far Reach static-world cast, held ledges and beam boundary (2026-11-15)

Object callback ownership correction (2026-11-17; combined validation pending): `Sensor27+1c4` query cancellation (`3b4420`) and the power's retained cast target `+dc` (`4439f0/43f7c0/441220`) are separate lifetimes.

### Integrated damage publication and normal entity-message host (2026-11-15)

Static integration review: the actual player-frame producer runs before `power_execution::after_frame`, which flushes damage notifications after returning its live PlayerState/Clock/EntityEvents resources.

### Pickable carrying state and declaration ownership (2026-11-16)

Prediction before implementation: this feature adds one compact optional hold-and-throw projection to each eligible Pickable_Simple declaration, shared by actual component instances.

| Lifecycle | Owner and original functions | Status |
| --- | --- | --- |
| Declaration construction/eligibility | `assets::entities::carrying::definition`, canonical `PickableDefinition`; `14076e0e0`, reflection `141737fa0/141738440` | ported: exact optional `m_holdAndThrowProps`, pickup interaction default state47, actual sound lease. Readables/runtime entity prototypes share this decoder; no separate Holdable class or component pool. |
| Grab/hold/release state admission | `gameplay::player::carrying`, `states`, `decls`; `14083f360/14083f590`, `140841500`, `14083c2e0/14083d770`, `1408451e0` | ported state/data protocol: authored Grab48, Hold49/50, Release51, source mode rules and real equipment requests; original installed grab/release declarations contain no replacement hand animation. Host actual body/tag placement and interaction admission are being connected in this feature batch. |
| State cancellation and level stop | `app::carrying`, `gameplay::player::carrying`; `14083ce70`, `14083cfb0`, `14083fe70` | host transaction journal retains each unacknowledged operation on errors; source pending/held Arc and actual EntityId survive until the canonical body owner acknowledges detach. PhysicsScene must drain this owner before retiring entities/bodies. No inventory collection, disappearing bottle or arbitrary timeout substitutes for release. |
### Awake rigid world simulation and moving broadphase entries (2026-11-16)

Owner: `gameplay/physics_world/storage/simulation.rs`, owned by the existing `WorldStorage`.

### Convex feature-pair distance (2026-11-16)

`ported`, not runtime-verified: `gameplay::convex_support::pair_distance` owns 141212780's separate query/target feature packets, packed five-byte warm cache, support improvement/duplicate selection, signed 4x1 tetrahedron scoring, all 1x1/1x2/2x1/2x2/1x3/3x1/2x3/3x2/1x4/4x1 feature reductions and query witness publication.

### Projectile actor and canonical runtime source followup (2026-11-16)

- Owner: assets/projectiles.rs typed component projection; assets/runtime_entity.rs owns the resolved entity/component/model dependency lease; app/projectiles.rs uses that SAME factory request/readiness/spawn pipeline.

### Level physics body batches and compressed query tables (2026-11-16)

- Owner: `assets/physworld/source.rs` owns the existing map `physworld` read; `assets/physworld/compressed_mesh.rs` borrows its compressed tables; `app/physics_scene/level_bodies.rs` owns the real `arkCpntPhysicsWorld` component's body IDs and material-table lease in the canonical world.

### Carryable Pickable and placed rigid-family admission (2026-11-16)

`ported`, not runtime-verified: Interactions admits authored hold-and-throw bindings from the canonical Pickable_Simple projection (76e0e0/76e750).

### Convex vector-shape ray (2026-11-16)

`ported`, not runtime-verified: `convex_support::ray` owns the actual 1412151a0/141215320/141215de0 generic convex ray.

### Dynamic entity audio reservations (2026-11-16)

Prediction before this ownership integration: prepared projectile, breakable and carry prototypes share the existing event decode worker and bank/source graph; one decoded graph serves all prototype/FX/watched consumers of an engine event ID in the same bank generation.

### Breakable notification and deferred entity functions (2026-11-16)

- Owner: `gameplay/effects/{graph,instances,variables}.rs` and existing `WorldParticleState`.

### Runtime entity source preparation and retirement (2026-11-16)

Prediction before implementation: accepted projectile births and Breakable chunks should allocate one actual managed actor and the authored ordered component set, using shared canonical physhape/material/item/audio/model owners.

### Projectile, carried-object and debris integration receipts (2026-11-16)

- Source identity ownership: `LiveEntities` retains idEntity `+ac` as a generation-checked owner reference separately from attachment parent, PhysicsBase instigator and Throwable launcher.

### Explosion and projectile impact FX ownership (2026-11-16)

Prediction before this adapter: no media/image/model decoder or sound object is added.

### Fluid force integration kernel (2026-11-16)

Owner `gameplay/water_forces.rs` ports `4d5d50`: clips generated key-1 geometry against the actual local water plane, integrates signed submerged volume/centroid, uses the existing `07a460` principal-mass velocity-change kernel, applies the source surface-rise clamp and density-weighted drag.

### FX gameplay entity/explosion families and dependency scopes (2026-11-16)

- Owner: `assets/fx/{entity_def,explosion}.rs`, `rendering/particles/world_sources.rs`, `rendering/bevy_backend/world_gameplay_effects.rs`, `app/fx_gameplay.rs`.

### Contact-solver trigger validation scratch (2026-11-16)

- Owner: `gameplay/physics_world/contact_modes/validation.rs`; its reference belongs to the canonical manifold and borrows the existing solver rows, step parameters and actual motions.

### Rigid wind and trigger contact ownership (2026-11-16)

- `physics_scene/trigger_events.rs` ports collision-data virtual10 acceptance (808e60/779f90, Trigger/PhysicsWorld11d080),779d30/779e00 ordered native touch then d2/d3, independent77ff90 d4 Wind notification and4d69d0 Water receiver.

### Generated physics surface property and fluid contact simulation

- Owner: `TriggerShapeAsset::physics_property_ref` and its shape lease; the existing `PhysicsScene.contacts` owns body/water membership.

### Typed component declaration reuse for projectile attachments (2026-11-16)

- Owner: `assets/runtime_entity/component.rs`, shared by `Definition::acquire` and `Component::acquire_decl`.

### Projectile delivery and target resource references (2026-11-16)

- Owner: `app/projectiles.rs` and `app/physics_scene/projectiles.rs`.

### Retired ordinary contact cache and Jacobian lifecycle (2026-11-16)

- Owner: `gameplay/physics_world/contacts.rs`, with numerical header/query code in `constraint_solver/contact/reconstruction.rs`.

### Runtime Pickable interaction query bridge (2026-11-16)

- Owner: `app/physics_scene/interaction_queries.rs`; the actual `LevelPointQueries` remains the sole body/shape/material owner.

### Authored critical-quality rigid Start (2026-11-16)

- Owner: the existing `app/rigid_body.rs` Start cursor, `physics_scene/document_rigid.rs` publication host and `physics_scene/preparation.rs` cancellation host.

### Contact FX sound notification and game-sound descriptor lifetime (2026-11-16)

- Owners: `assets/wwise/game_properties.rs`, `assets/wwise/event_resources.rs`, canonical `WorldSounds` accepted cookies, `app/audio/stimulus.rs`, and the existing `EntityEvents` queue.

### Water first-submersion SurfaceImpact ownership (2026-11-16)

- Owners: `app/water_impacts.rs`, `app/physics_scene/water_impacts.rs`, existing `physics_scene/explosion_effects.rs` canonical ContactFX owner; actual accepted packet and splash bit remain in `water_simulation.rs`.

### Runtime Loot membership for recoverable projectiles (2026-11-16)

The placed health potion uses `arkPickup`.

### Runtime model projection, clock and replacement ownership (2026-11-16)

`ported`: model contexts follow233a30/234ab0/235680/1c0a10: sixteen staging rows, global slot/owner identity, native rotating surface mask, ordinary global-projector matrix recomputation and inherited state1 local matrices.

### Entity component lookup policy correction

- Source877720's actual table141c70e88 supplies mode0 `{0,0}`, mode1 `{0x20,0}`, mode2 `{0x28,0}`.

### Placed carrying sound and Hold-state FX demand (2026-11-16)

- `app/physics_scene/carrying_resources.rs` closes two production demand gaps: placed Pickable76e750 begin-pickup sounds and actual Hold49/50 m_throwFx (83f590/841500/83d770/8451e0/83ce70 state chain).

### Placed Breakable actor preparation (7ed430 / 8ae9b0)

- Ported: the scene worker retains typed authored Breakable bindings and the canonical child entity definitions.

### Fired-object LootObject state and accepted callback (2026-11-16)

- Owner: `gameplay/player/world_pickup.rs` and the existing player state/decl/action owners.

### HealthDoor on already admitted placed actors

- Installed-source reachability audit (`analysis/placed-breakable-health-admission.json`): all36 installed entity documents contain19,722 Breakable owners,19,352 base Health bindings and370 HealthDoor bindings.

### SoundVolumeControl component admission (7387d0 / 738810 / 738bf0)

- Ported: canonical component decoding now retains the actual three-field immutable definition and constructs the real typed SoundVolumeControl pool payload.

### Shared Loot47/Grab48 physical pull and resource acknowledgements (2026-11-16)

- Loot47 inventory-family completion now borrows the existing `PlayerPickupEffects` and session inventory owner instead of an ammo-only frontend.

### Named pickup completion and SoundVolumeControl playback ownership (2026-11-16)

- Ported: held/player-owned grenade490840 now retains a dedicated named `playerEquipmentExploded` receipt between setting EXPLODED and pausing/hiding the actor.

### Compressed mesh carry and blast consumers (2026-11-16)

- `carrying_host` moving-shape casts and `powers::blast::CapsuleQuery` now consume the retained compressed mesh source through the existing `CompressedMeshQuery` (1276490/126c750), `support_leaves` and `support_input` (127f590) owners.

### Missing authored physics shapes (80979d / 8097bc / 807f80)

- Ported: canonical standalone-shape absence is a typed optional preparation result, distinct from malformed/unsupported-resource errors.

### Placed-body loading and attachment admission repair (2026-11-16)

- `ported`: `app::physics_scene::document_hierarchy` prepares the parent-first binding closure for the actual admitted rigid/Throwable, audio, trigger and interaction actor families.

### Retained support-vertex convex shapes (2026-11-16)

- `ported`: the canonical HKX query owner decodes `hknpConvexShape` as authored support vertices plus convexRadius using inherited tagfile schema.

### DamageZone declarations, runtime components and sensor lifetime (2026-11-16)

- Owner: `gameplay::damage_zone::Definition`/`Component`, canonical runtime entity declaration registry, typed Scene factory/pool and `app::physics_scene::damage_zone`.

### Windowless verification of the shipped executable

`DH2_DEBUG_RUNTIME_LIFECYCLE` opts the normal game executable into the existing windowless diagnostic driver.

### Default physics declaration and empty inheritance (2026-11-16)

- `ported`: `1400932d0` assigns the code resource returned by `14008b6d0` to material-library preset0's declaration identity after construction.

### Shared component-list inheritance projection (2026-11-16)

The existing processed-declaration owner now exposes one Fields-based ComponentList projection for runtime/player admission and compact removal metadata.

### Physics declaration preparation/runtime handoff (2026-11-16)

ScenePreparation intentionally moves PreparedPhysicsTexts into AudioPreparation/ContactSounds, where listed source strings are transferred into the canonical contact table.

### Concrete dynamic entity admission (2026-11-16)

`app::runtime_entities::actor_class` owns the actual `idDynamicEntity` constructor state (881d90: hide=false, last activation=-1, activation byte=0).

### Component declaration type-name resolution (2026-11-16)

Runtime source preparation previously treated a component filename extension as its registered declaration type.

### Interaction declaration schema consumption (2026-11-16)

The shared `InteractionDef::from_fields` follows the complete current reflected schema1415b5030 and constructor77c2d0.

### DamageZone initialization admission correction (2026-11-16)

Actual runtime loading reached a successfully constructed sensor whose component owner still had constructor-phase flags.

### Equipment reference-frame admission and retirement (2026-11-16)

The first playing-frame7545a0 traversal exposed managed weapon/ammunition children with no shared reference actor.

### Breakable retirement dispatcher admission (2026-11-16)

`host:` original7ed9a0/7ecc90 requires the retiring Breakable owner's accepted step journal to finish before destruction.

### Actual loading and first-gameplay verification (2026-11-16)

The repaired source was exercised through the existing production application with image presentation and no window.

### Interaction consumer repair (2026-11-16)

`app::interactions` now consumes the actual Player controller's enabled press bit from7f9ea0/7f8040 on an advanced simulation frame, rather than reconstructing a rising edge from the final held set.

### Equipment input arbitration and concrete grenade actor lifetime (2026-11-16)

`ported`: controller7f8270 excludes mappings with nonnegative availability priority; the missing second pass7f8040 now selects the highest available pressed mapping per action, preserving source ordering and ties.

### AIWorld construction, source scopes and accepted birth retirement (2026-11-16)

`ported:` GameLocal8aa288 creates the actual world declaration's default arkAIWorld before its component Initialize callbacks; section worlds follow8aa45f only when actual main-world navigation instances equal ordered WorldSectionVolume plus arkMover counts plus one.

### Pure material-contact demand and startup admission (2026-11-17)

`ported:` source635c90 builds60a480's packet from the actual hit's two material declarations and dispatches60a8b0;651020 likewise consumes the selected contact.

### WeaponThrowable cooking, throwing and source admission (2026-11-16)

`ported`: AIStatistics431670 and TimersManager778680 have distinct typed pools and common ordered lifecycle.

### Rounded polytope projectile point queries and actor exit receipts (2026-11-16)

The normal user build panicked in Projectile update with `specialized nonfinite/radius polytope point query is not implemented` (session1794855269546-16656).

### Breakable retirement identity/Scene borrowing (2026-11-16)

`host:` app::breakables::entity_retired retains the exact7ed9a0/7ecc90 chunk-retirement check and actual generation acknowledgements.

### Cached quick-access wheel owner (2026-11-16)

`ported:` 2026-11-17 shortcut binding repair: installed `WheelGameData` constructs `shortcutPCData` and `shortcutDPadData` as plain AS3 Arrays of ten and four entries; only `equipmentData` is a `WheelGameDataProvider`.

### Grenade component fuse, FX transfer and retirement (2026-11-16)

`ported`: `assets::grenades` reads the installed `arkDeclCpntGrenade` fields/defaults from490470/1416f4710; `gameplay::grenade` owns the actual490430 low-seven-bit state and490600/4907a0/491550/4915a0/491640 fuse operations.

### AIWorld startup managers and navigation leases (2026-11-16)

`ported:` `assets::ai_world::startup_managers` decodes the actual six declarations into immutable typed payloads.

### Mutable entity shadow-cast state (2026-11-16)

`ported`: `model_motion::set_entity_shadow_casting` follows87b6b0→873340→87e040→87e0a0: retain the actual generation's local wrapper bit, refresh only when it changes, resolve the immediate live parent and traverse its ordered real children.

### Collected readable targeting, mana sound and stopped-time audio (2026-11-17)

`ported/source-reviewed`: ReadNote844bf0 still admits inventory before76e2b0/76ec20(true), hides only authored portable items after successful admission, and retains immutable journal presentation/resources separately.

### Contact-sound stimulus admission for external actors (2026-11-17)

Metadata lifetime: Player publishes this immutable certificate only when its actual external Scene header is first admitted, not during subsequent frame publication.

### Admitted numeric-listener dispatch sweep (2026-11-17)

`ported`: Throwable4c7fc0's actual125 subscription now reaches the existing `throwable_binding_changed` receiver (4c9980→4c7570) after shared component owner/generation/target checks.

### AIStatistics registered callback delivery (2026-11-17)

`ported`: AIStatistics431df0 registers117/A5/3B/2B and431ee0 unregisters those same actual generation-bound subscriptions.

### Audio object return for initialized inactive components (2026-11-17)

`host:` Audio708620 returns the component's actual joint/default objects;709020 invokes it from Stop, but the actual base lifecycle also destroys initialized components which never Started (notably hidden cue pools).

### Reflected entity functions under borrowed lifecycle owners (2026-11-17)

`host:` Cues458b30 and Crew577f60 teardown retain their actual child generations through reflected Remove883f60 and the canonical ordinary-removal FIFO.

### Cues child component startup and pooled lifetime (2026-11-16)

`ported`: actual `arkAICue` constructor3db480 extends idEntity874c50 with category+360, deadline+368, managed instigator+370, source instigator-kind word+374 and full-perception bit+378; its D4 bit4 and genuine no-op Spawn/activation remain distinct from generic dynamic actors.

### Traversal powers: canonical query handoff and Blink Breakable lifetime (2026-11-16)

`ported:` Blink and Far Reach aiming reuse `app::player::collision::Collision`, the same retained navigation-plus-canonical-rigid query adapter as player movement.

### Shared gameplay-stage and level-retirement integration (2026-11-17)

`ported:` source8af8a0 executes Timers phase1 and its normal message pump, Cues/Grenade/Danger phase2 and its pump, entity Think879ba0, then Decision phase3 and its pump.

### Combat crash, movie masks and retirement follow-up (2026-11-16)

The reported plank-shot session failed in the specialized rounded-polytope point query, rather than in a resource allocation.

### Named SoundEvent defaults and finalization (2026-11-17)

Coordinated production acceptance (`b9b5faf4`, 2026-11-17): the dev game build and shared-library feature check passed.

### Cue Investigate/SearchDynamic startup closure (2026-11-17)

Far Reach/HUD currency source integration (2026-11-17):43f9b0's linked-object read now borrows actual arkMovable+360 state, independently of Live.parent and idEntity owner+ac.

### Host GPU-mesh upload / material-specialization retry (2026-11-17)

`host: bevy_backend:` `vendor/bevy_pbr-0.19.1/src/material.rs::specialize_material_meshes` now retains its existing specialization request in `PendingMeshMaterialQueues` when the real GPU mesh has not uploaded yet.

### Far Reach object catching and accepted pickup lifetimes (2026-11-17)

`ported` for the admitted movable/pickup class: state84 declaration6910b0/reflection141782a40, Activate691110, target/filter ownership691550, Update691970 and range/cone6912c0/6917c0.

### HUD pickup admission and canceled Far Reach aim (2026-11-17)

`host:` the existing PauseMenu notification mailbox now accepts pickup6734b0/currency6733c0 requests before the movie starts, retaining the actual immutable item lease until the existing HUD-ready drain submits it.

### Accepted ranged callback retirement and melee collector identity (2026-11-17)

Attached FX frame correction (2026-11-17): the accepted source paths already retain actual managed projectile/equipment identities through FX completion, but WorldEffectFrames previously published only Windblast temporary names.

### Grenade birth dependency reservation reuse (2026-11-17)

`host:`632f70 must complete490f70's actual armed ticket/fuse/flags transfer before C8 returns and target4911b0 Start.

### Authored usable AnimBasic sound callbacks and component-joint lifetime (2026-11-17)

`ported:` existing AnimSet ae_postSoundEvent metadata now feeds generic usable AnimBasic commands.

## Placed FX startup admission (2026-11-17)

Placed FX actor admission — host async gameplay-resource prerequisite Owner: rendering/bevy_backend/world_particle_state.rs, canonical app/fx_gameplay.rs preparation; existing RuntimeEntities/Explosion/UsableEffects resource owners are unchanged.

## CPU Voronoi query index and runtime tetra planes —2026-11-17

`ported`: map ProbeLightingSet owns381cd0/381730's eight-byte preorder spatial nodes, prepared using385a10's actual coordinate/tie ordering; query3856c0 visits/prunes without allocation.

## Combat, view FX and animated interactions — 2026-11-18

Global caster query ownership is unchanged by the immutable plane-index validation optimization: retained per-job scratch, Tome/source leases and exact camera/depth cache keys remain with the existing owner.

### Graph-created actor lifetime integration (2026-11-18)

Owner: `app/script_spawner` accepted journal, canonical runtime-entity definition/prototype/actor owners and the existing graph instance generations.

### Runtime model screen-area admission (2026-11-18)

`ported` source correction, runtime validation pending:31ad30/31c710 use the integer render-width/height product converted to float for the25-pixel minimum model area.

### Retained rigid-contact Jacobian retirement (2026-11-18)

`ported`: the canonical physics Contacts manifold owns its actual ordinary ContactRows through dormant frames and destroyed callbacks.

### Power equipment-switch scene admission (2026-11-18)

`ported` source selection: `140836f60` obtains the outgoing equipment and calls `1408362c0`, which selects its actual normal/fast/sneak unequip pointer at declaration +a0/+a8/+b0/+b8 before `140836ad0` starts that scene.

### Combat action and shader admission evidence — 2026-11-18,8169c98e

The coherent dev game build and independent core feature check passed.

### General environment FX consumer (isolated patch, pending integration validation)

- `ported`: `222f80/21a080/21a240/21a310/21a090`, `21d720`, `21a190/21a3c0` — shared immutable Catalog environment resources, real World/SubFX lifecycle and the same64-entry family allocator shared by pause/focused attack.

### Actual model prepass admission

`host: bevy_backend` model admission now waits for the actual uploaded mesh/prepared material's enabled prepass as well as its main pass.

### Material contact FX / player landing, sliding and footsteps

- **Owner:** actual Body/ground material declarations feed `audio::contacts` metadata admission, `physics_scene::explosion_effects::Owner`, the existing EffectRequests/FxSimulation and WorldSounds/audio owners.

### Landing damage and contact ownership

`ported`, pending combined runtime validation:8658c0 now invokes the same borrowed Player/Health damage recipient before reading actual death and selecting dead_landing_material versus CatFall/navigation.8657c0's amount and the authored damage declaration/FALL/INSTANTKILL/attacker/UP parameters are retained.

### Stuck projectile detachment from Loot-bearing supports

`ported`, pending combined runtime validation:125/4c7570 now completes7443f0 through the canonical checked Pickable/Loot owners: match the actual managed member, set D4bit2, clear its checked Loot reference, restore ordinary interaction, and remove that one member preserving order.

### Already-admitted placed material program preparation (2026-11-18)

`host: measured admission; forthcoming CPU-skin interface follow-up below` — `world_models` enrolls the existing SceneRenderQueue Probe/Decal mesh/material pairs in its existing pipeline admission owner.

### CPU-skin program interface lifetime correction (2026-11-18, staged)

`host: pending validation` — actual540 preparation covered104 Alpha program IDs with no Alpha cache queue after gameplay, and observed late program count fell27→1.

## FX camera-shake and screen-fade owners (imported be40f28e)

`ported; integrated verification pending:` immutable camera-shake descriptors belong to `assets/fx.rs::CameraShakeAsset` and screen-fade descriptors to `assets/fx/screen_fade.rs` (`22a170`), acquired/released through the same canonical FX declaration generation.

### Runtime model shadow program/stream routing (2026-11-18)

`blocked: actual original animated-door draw/stream capture needed; candidate withdrawn` — material gather2996f0 and caster draw31ad30/329120 use the actual selected slot10 vertex program.

### Runtime MD6 shadow inputs, November 18

A ten-second Edge of the World capture correlated 2,662 original draw calls to their MD6 geometry records.

### Runtime shadow release and breakable selection, November 19

The release built from 9c339553 (SHA256 CF2314CA1C817F8C977D74183797A356709C58E2392A859DCCF76505E9F1E904) completed the strict Blink camera draw, grenade and full combat input checks.

### Animated joint collision, November 19

The Black Market door capture (collision-1795063493159) records Opened with the opening clip settled and its keyframed rigid body 0x10001c7 still at the closed transform.

### Character proxy moving surfaces, November 19

The player proxy reads contact-point velocity from the physics world's existing body and motion records.

### Animated rigid-body binding, November 19

`ported` — Rigid motion publisher 80b9e0 calls virtual 190 (8086a0).

### Captured wall thrust evidence, November 19

The first completed captured-wall action result (`combat-repair-nov19-world-wall-poke.exit=1`) stopped in diagnostic fixture matching before physical thrust release.

### Local model shadow cache source withdrawal — 2026-11-19

`app/local_shadow_updates.rs` now validates the existing retained static caster source before reusing its atlas allocation.

### Carry release world-center publication (2026-11-19)

`ported` — HoldObject release safety query83c860 obtains878230's current render-model world-bounds center.

### Particle contact collection during gunfire

The cached static collision pass at `140fc1370` submits mesh leaf contacts to `140fe31e0`.

### Usable Kiscule notifications and component actions

`ported` for the Edge of the World window and latch routes.

### Gameplay use, world audio and translucent world movies

- UsableStatic now has a component owner for declaration acquisition, start, notification 96, cooldown, stop and release (0x1404cd160 through 0x1404cda40).

### Grenade detonation completion versus particle-tail retirement

`ported` — `app::physics_scene::grenades` keeps the actual exploded grenade identity until its one-shot FX completes.

### Passive constraints on canonical bodies — 2026-11-19

`ported` within the admitted subset: `assets/constraints.rs` owns the typed 712640 declaration projection; `gameplay/constraint.rs` and `app/physics_scene/constraint.rs` own actual7125d0 component generations, 714560/712da0 endpoint lookup,714cd0 Start, base7811f0 Stop and7149b0 Deinit.

### Player Midnight cast ownership during Blink aim and sword input, November 19

`ported`: native7d6040→7ce370→7ce7e0 resolves supplied casting by iterating the scene's actual group-info names, then7d4da0/7d50b0 admits those bound entities and7e2ad0 writes their own animation trees.

### Placed inventory admissions and special pickup balances

Level admission shares the existing Pickable declaration, item source, component pool and teardown for ordinary inventory pickups.

### Shortcut dock, grenade magazine and first world-movie frame (2026-11-19)

- **Ported.** The shortcut controller (4dfb70, 4de920, 4de150) previews the selected slot on input, resolves the equipment/ammunition pair on release, and applies the wheel delay from the installed cvar.

### Managed model shader-clock lookup (2026-11-19)

- **Host / ported clock semantics.** `model_shader_data::keys` resolves the existing WorldModels or PlayerArms owner before searching immutable placed names.

### Deferred breakable removal (2026-11-20)

- **Ported.** `876ff0` uses `877720` in mode 2 and queues Remove only when its AITampering lookup is empty.

### Ignition and trigger-driven interactions (2026-11-20)

- **Ported.** The placed Flammable owner registers the `A2` and `1A6` listeners from `1404af7d0` and withdraws them at `1404af8f0`.

### Rigid-body contact history (2026-11-20)

- **Ported.** `140c583a0` predicts fixed-body contact separation from the completed linear and angular integration velocities at motion `+60/+70`.
