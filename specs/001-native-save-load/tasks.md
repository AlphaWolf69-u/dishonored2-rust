# Tasks: Native-Compatible Save and Load

**Input**: Design documents from `/specs/001-native-save-load/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md

**Tests**: No new automated test suite is planned. Verification tasks use Ghidra evidence, private original-save fixtures, the production debug client, the original game and the existing ledger check.

## Phase 1: Setup and Evidence Baseline

**Purpose**: Freeze the native evidence and define the target architecture before changing gameplay owners.

- [x] T001 Create the native-save evidence index in `specs/001-native-save-load/research.md` from Ghidra references, installed save directories and private before/after original-save captures.
- [x] T002 [P] Record native save version, build-flag, checksum, profile, `game.details`, slot and map-chunk observations in `specs/001-native-save-load/contracts/native-save-layout.md`.
- [x] T003 [P] Trace native save processor states, notifications, replacement/cancellation and failure outcomes from `idSaveGameProcessorSaveFiles`, `LoadFiles`, `SaveProfile`, `LoadProfile` and `Sys_ExecuteSavegameCommandAsync` in `specs/001-native-save-load/research.md`.
- [x] T004 [P] Establish private original-save fixture capture rules under ignored `artifacts/` and document the no-assets/no-saves commit boundary in `specs/001-native-save-load/quickstart.md`.
- [x] T005 Write the target package map and ownership invariants into `specs/001-native-save-load/plan.md`, replacing the legacy “one app owner” description with the `src/savegame/` architecture.

## Phase 2: Foundational Architecture Refactor (Blocks Save/Load)

**Purpose**: Remove the current god-object and UI/lifecycle coupling before implementing persistence.

**⚠️ CRITICAL**: Native save/load work MUST NOT begin until these ownership boundaries compile and the production client still loads a level.

### Physics and entity ownership

- [x] T006 Split `src/app/physics_scene.rs` into explicit `EntityRegistry`, `ComponentLifecycle`, `PhysicsWorld`, `InteractionWorld`, `PersistentWorldState` and `RetirementCoordinator` owners without changing behavior or creating a second entity registry.
- [x] T007 [P] Move persistent authored entity/component state APIs from `src/app/physics_scene/{breakable,damage,document_rigid,openable,rigid_actor}.rs` behind `PersistentWorldState`, preserving stable entity identity and generation validation.
- [x] T008 [P] Move query submission and body/constraint publication from `src/app/physics_scene/{simulation,publication,constraint,constraint_removal,level_bodies}.rs` behind `PhysicsWorld`, preserving the existing canonical world tree.
- [x] T009 Move lifecycle admission, stop/deinitialize, callback retry and retirement ordering from `src/app/physics_scene/{lifetime,entity_removal,preparation,runtime_entities}.rs` behind `ComponentLifecycle` and `RetirementCoordinator`.
- [x] T010 Verify the refactored physics ownership with a production EotW load, breakable speaker/turnbuckle interaction, machinery motion and level retirement; compare entity/body/joint counts and error logs.

### Level lifecycle and resource reuse

- [x] T011 Create `src/app/level_coordinator.rs` as the single phase machine for request, retire, prepare, publish, restore-barrier and play-entry transitions, using existing `loading_screen`, `level_prepare` and `level_lifetime` steps.
- [ ] T012 [P] Remove transition-specific ownership from `src/app/loading_screen.rs`, leaving movie/progress presentation and forwarding requests to `LevelCoordinator`.
- [ ] T013 [P] Remove direct teardown/restore decisions from `src/app/level_lifetime.rs`, leaving resource retirement acknowledgements and lifecycle callbacks owned by the coordinator.
- [ ] T014 Add a shared resource-generation/reuse boundary in `src/app/level_coordinator.rs` and existing catalog/image/model/physics owners; loading a same-level state MUST reuse valid resident generations instead of creating save-specific caches. Cite `data-model.md` Shared Resource Reuse.
- [ ] T015 Verify normal level transitions and same-level reloads at 1366x768 with no duplicate catalog/resource owners, unchanged resource readiness gates and no load-time regression beyond SC-007.

### Pause UI and action ownership

- [x] T016 Create `src/app/pause_menu/save_controller.rs` and `src/app/pause_menu/save_view_model.rs` as typed adapters for Save/Load/Quick/Restart/Delete commands and progress/lock/error/completion state; keep Flash/Iggy presentation code unaware of files.
- [x] T017 [P] Move pause movie callback translation out of `src/gameplay/pause_state.rs` into the typed pause controller while preserving the existing movie field names and native callback ordering from `contracts/pause-menu-save.md`.
- [ ] T018 [P] Reduce `src/app/pause_menu.rs` to movie threading, focus, message boxes and dispatching typed pause events; remove direct save parsing and direct gameplay-owner mutation.
- [x] T019 Split `src/app/player_actions.rs` into equipment selection/admission, power selection, ammunition, callbacks and retirement modules, preserving existing owner identities and async admission lifetimes.
- [ ] T020 Verify pause menu open/resume/options/message-box behavior and equipment/power selection after the refactor before adding save commands.

### Diagnostics and composition cleanup

- [ ] T021 Move `src/app/gameplay_action_diagnostics.rs` and its scenario modules behind an explicit diagnostics plugin/feature boundary so production composition does not own the smoke state machine.
- [ ] T022 [P] Split acquisition/runtime callback composition from `src/app/audio.rs`, `src/app/audio/graph.rs` and `src/app/runtime_entities.rs` into owner-focused modules without changing resource ownership.
- [ ] T023 [P] Reduce `src/app/setup.rs` to composition and delegate subsystem preparation to focused owner constructors; preserve existing startup ordering and gates.
- [ ] T024 Verify diagnostics can still run through the production client and that ordinary startup has no new diagnostic resources, tasks or callbacks.

**Checkpoint**: Architecture refactor complete; all normal level/player/physics/UI flows load and retire correctly, and no save codec has been added yet.

## Phase 3: User Story 1 - Load an Original Save (Priority: P1) 🎯 MVP

**Goal**: Load original Dishonored 2 saves through the refactored lifecycle and restore all supported state without authored-default fallback.

**Independent Test**: Load 10 private original saves spanning levels, characters, difficulties, inventory and world changes; compare state reports and visible play with the original.

### Native read/document layer

- [x] T025 [P] [US1] Create `src/savegame/format/profile.rs` and extend `src/gameplay/save_list.rs` with exact native `profile.bin` pair parsing, encoding, checksum and corruption behavior.
- [x] T026 [P] [US1] Create `src/savegame/format/details.rs` and extend `src/gameplay/save_list.rs` with exact `game.details` fields, checksum, timestamps, version/build flags and slot validation from native evidence.
- [x] T027 [P] [US1] Create `src/savegame/format/chunks.rs` for exact native map-chunk discovery, compression, lengths, checksums and opaque-section retention; cite `NativeMapSaveChunk` fields in `data-model.md`.
- [x] T028 [US1] Create `src/savegame/document/mod.rs` to validate native profile/slot/chunk compatibility, preserve opaque optional sections and reject unknown required sections with section-specific errors.
- [x] T029 [US1] Add original-save import validation to the existing `platform::home::import_saves` path without changing the rewrite save root or adding launcher Export saves.

### Restore state bridges

- [x] T030 [P] [US1] Add PlayerSaveState capture/restore bridges in `src/gameplay/player/mod.rs`, `src/gameplay/player/physics/mod.rs`, `src/gameplay/player/controller.rs` and `src/app/player.rs`; cite each constrained PlayerSaveState field from `data-model.md`.
- [x] T031 [P] [US1] Add InventorySaveState capture/restore bridges in `src/app/interaction_focus/mod.rs`, `src/app/interaction_focus/inventory/mod.rs`, `src/app/powers.rs` and `src/app/player_actions.rs`; cite quantities, equipped slots, charms, shortcuts and dependencies from `data-model.md`.
- [x] T032 [P] [US1] Add profile/statistics restore bridges in `src/app/player_statistics.rs`, `src/gameplay/player_statistics.rs` and `src/gameplay/save_list.rs`.
- [ ] T033 [P] [US1] Add PersistentWorldState restore bridges in `src/app/physics_scene/`, `src/app/runtime_entities.rs`, `src/gameplay/entity_lifetime/`, machinery and GameLogic owners; key records by native stable identity and cite `data-model.md` PersistentWorldState.
- [x] T034 [US1] Add clock/time-space restore bridges in `src/gameplay/game_clock_runtime.rs` and entity-clock owners, preserving native group identity and avoiding Bevy elapsed-time substitution.

### Load coordinator and verification

- [x] T035 [US1] Create `src/savegame/state/mod.rs` with typed native restore records and section ownership; keep it separate from live runtime objects.
- [x] T036 [US1] Create `src/savegame/coordinator/mod.rs` with Validate → RetireOutgoing → PrepareLevel → ReuseResidentResources → RestoreOwners → Publish → Complete phases and explicit failure section/entity reporting.
- [ ] T037 [US1] Integrate the coordinator with `src/app/loading_screen.rs`, `src/app/level_coordinator.rs`, `src/app/level_prepare.rs` and `src/app/level_lifetime.rs` so load resumes only after restored publication/readiness gates.
- [ ] T038 [US1] Wire original-save Load callbacks from `src/app/pause_menu/save_controller.rs` through the coordinator and existing `gameplay/save_list.rs` entries.
- [ ] T039 [US1] Run the original-save matrix from `specs/001-native-save-load/quickstart.md`; retain private state reports and record every blocked owner instead of silently resetting it.

**Checkpoint**: Original saves load through the final architecture; ordinary rewrite saves still remain disabled until native write coverage is complete.

## Phase 4: User Story 2 - Save from the Rewrite and Continue in Either Game (Priority: P1)

**Goal**: Write native-compatible saves under the rewrite home and manually validate them in the original game.

- [x] T040 [US2] Trace the native `idSaveGameProcessorSaveFiles`/`SaveProfile` writer vtables and exact replacement/cancellation/failure semantics; update `specs/001-native-save-load/research.md` before implementing writes.
- [ ] T041 [US2] Implement exact native profile/details/chunk writers in `src/savegame/format/` using native-derived field order, versions, checksums and opaque-section handling; cite the affected entities in `data-model.md`.
- [ ] T042 [US2] Add SaveCoordinator NativeAdmission/Serialize/Commit phases and reproduce native save-idle, transition and notification rules; do not add a generic atomic policy unsupported by native evidence.
- [ ] T043 [US2] Connect pause Save/Quick Save callbacks to the coordinator and rewrite-home `saves/` directory; preserve existing slots and native metadata semantics.
- [ ] T044 [US2] Validate rewrite-produced native slots by manually copying them to a private original-game save directory and loading them through Steam AppID 403640.
- [ ] T045 [US2] Round-trip a rewrite-produced slot back into the rewrite and compare all supported `data-model.md` state sections, identities, resources and callbacks.

## Phase 5: User Story 3 - Complete Pause Menu Save Controls (Priority: P1)

**Goal**: Expose the native save manager's complete Save/Load/Quick/Restart/Delete behavior through the pause UI without putting file logic in the movie.

- [ ] T046 [US3] Implement typed pause Save/Load/Quick Save/Quick Load/Restart/Delete commands and status transitions in `src/app/pause_menu/save_controller.rs`; cite `contracts/pause-menu-save.md`.
- [ ] T047 [P] [US3] Implement pause view-model fields, lock states, confirmation prompts and error/completion projection in `src/app/pause_menu/save_view_model.rs` and Flash/Iggy adapters.
- [ ] T048 [US3] Replace unhandled save callbacks in `src/gameplay/pause_state.rs` with typed controller requests while preserving unrelated options/message-box/focus behavior.
- [ ] T049 [US3] Add slot deletion/replacement and list refresh behavior through `src/gameplay/save_list.rs` and the coordinator, matching native notification ordering.
- [ ] T050 [US3] Exercise every pause action and failure/transition state from `specs/001-native-save-load/quickstart.md` at 1366x768.

## Phase 6: User Story 4 - General Deterministic Replay from Saves (Priority: P2)

**Goal**: Keep replay independent from save implementation while allowing it to start through the ordinary Load request.

- [ ] T051 [US4] Change `src/app/gameplay_replay.rs` to store an ordinary save request/reference and remove replay-specific save/restore or player-teleport semantics; preserve legacy files only as explicitly unsupported legacy anchors.
- [ ] T052 [P] [US4] Expand deterministic checkpoint state in `src/app/gameplay_replay.rs` to include map identity, inventory/equipment, powers, clocks, RNG, persistent world and relevant physics/entity state from `data-model.md`.
- [ ] T053 [US4] Start replay by issuing the same Load request as the pause controller through `src/savegame/coordinator/`, then inject events only after restore completion.
- [ ] T054 [US4] Record and replay speaker/breakable, sword geometry, projectile, inventory and machinery scenarios; require two consecutive `GAMEPLAY_REPLAY_PASS` runs with matching checkpoints.

## Phase 7: Polish and Cross-Cutting Verification

- [ ] T055 [P] Update `docs/resource-parity.md` and `docs/architecture.md` with native-save owners, restore order, shared-resource reuse and blocked sections.
- [ ] T056 [P] Update `README.md`, `docs/flash.md` and `docs/rewrite-folder.md` with rewrite-home save location, existing import command, manual original-game copy workflow and pause controls.
- [ ] T057 Run `cargo fmt --check`, `cargo check --locked --all-targets --features game` and clippy with and without `game`.
- [ ] T058 Run the resource-parity ledger check against all installed map lists.
- [ ] T059 Run the full quickstart original-save, rewrite-save, pause-menu and replay matrix and record measured outcomes in private artifacts.

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1**: Native evidence baseline; no implementation dependency.
- **Phase 2**: Architecture refactor; blocks all save/load implementation.
- **Phase 3 / US1**: Requires Phase 2 and native read/document evidence; provides the first usable save/load increment.
- **Phase 4 / US2**: Requires US1 restore and the native writer vtable research.
- **Phase 5 / US3**: Requires coordinator and read/write operations from US1/US2.
- **Phase 6 / US4**: Requires the ordinary load request from US1/US2; replay remains a separate consumer.
- **Phase 7**: Requires all desired stories.

### User Story Dependencies

- **US1**: Starts after Phase 2; MVP is architecture plus loading original saves.
- **US2**: Depends on US1's native document/restore boundary.
- **US3**: Depends on US1/US2 request and status contracts.
- **US4**: Depends on the ordinary load lifecycle; it must not create save-specific behavior.

### Parallel Opportunities

- Phase 1 evidence tasks T002–T004 can run in parallel after the initial native function map.
- Phase 2 domain refactors T007–T009 and pause/diagnostic refactors T016–T023 can proceed in separate file groups, but integration T011/T014 must land before save work.
- US1 state bridges T030–T034 can proceed in parallel after the native state schema is frozen.
- US2 writer sections T040–T041 and owner capture audits can proceed in parallel, but coordinator T042 depends on both.
- US3 view-model work T047 can proceed in parallel with controller implementation T046 only if the contract is fixed first.

## Implementation Strategy

1. Finish architecture refactoring and prove the ordinary client still loads/plays.
2. Implement native read/document/load first; validate original saves before any writer.
3. Implement native write and manual original-game compatibility validation.
4. Add pause-menu operations after the coordinator is stable.
5. Rewire replay to normal Load only after save/load is real.
6. Finish with cross-cutting state coverage, resource reuse, docs and the full quickstart matrix.
