# Native Save/Load Research

## Decision: Native file contract, rewrite-owned location

Normal rewrite saves are stored under the rewrite home `saves/` directory. They
use the native Dishonored 2 file layout and payload contract, so a user can
manually copy validated files to the original game's save directory for
compatibility verification. The rewrite never writes into the original
directory during ordinary play and does not add a launcher Export saves button.

**Rationale**: Compatibility is about bytes, versions, checksums, processor
semantics and restore behavior, not about sharing a directory. Keeping the
normal location separate prevents accidental replacement of the user's original
saves while preserving bidirectional compatibility through explicit import or manual copying for external verification.

**Alternatives rejected**:

- A rewrite-only snapshot format: cannot satisfy original-game loading.
- Writing directly into the original save directory by default: unsafe and
  violates the user's save-location requirement.
- Adding an Export saves launcher button: manual file copying is sufficient and
  keeps the launcher focused on game setup/mod management.
- Reusing only `game.details` and `profile.bin`: those are metadata/profile
  surfaces; gameplay payloads and map chunks remain necessary.

## Decision: Native save processors are the compatibility boundary

The installed executable contains a save processor pipeline, not a single flat
file writer. Ghidra string and call evidence identifies:

- `idSaveGameProcessorLoadFiles`
- `idSaveGameProcessorSaveFiles`
- `idSaveGameProcessorSaveProfile`
- `idSaveGameProcessorLoadProfile`
- `idSaveGameProcessorDelete`
- `idSaveGameProcessorEnumerateGames`
- `Sys_ExecuteSavegameCommandAsync`
- `arkSavegameSerializer`
- `arkSavegameVersion`
- `arkSavegameDetails`
- `idFile_SaveGame`

The native save manager reports explicit errors for cancellation, insufficient
room, corruption, invalid filenames, missing folders/files, profile size,
checksum and version/build-flag mismatches. The implementation must preserve
these gates and error classes rather than treating a save as an arbitrary blob.

## Native header/details evidence

`FUN_1400e5150` enumerates the save directory's `game.details` entries through
the native resource/file manager. It reads each entry, validates it with
`FUN_1400d64e0`, records the file timestamp, and optionally loads the referenced
screenshot. The rewrite's current `gameplay/save_list.rs` already confirms the
observable details contract: key/value lines, `fileChecksum`/`checksum` CRC-32,
slot name/time, corruption flag and profile dictionary.

`FUN_1404f3300` writes the pause movie's `savesData.loadData` projection from
native slot records. It reads mission name/index, chaos, character, date, slot
type/number, difficulty, playtime, location, corruption, mission-plus and
screenshot fields. This is UI metadata, not the gameplay payload.

`FUN_1404657c0` builds one slot entry from the native slot record and resolves
its mission/chapter, location, screenshot, save type, slot number, playtime,
character, difficulty and trial/version flags. `FUN_1404f32c0` calls the save
and load list writers and then refreshes the pause movie.

## Native save/load request evidence

`FUN_1404f48f0` is the pause save/load completion/update path. It drains native
save notifications, distinguishes notification types, refreshes the save list,
updates the pause state, and dispatches load/save completion transitions.

`FUN_1404f2740` calls the load/save list refresh functions around pause entry.
`FUN_1404f45a0` serializes the pause object to the native message/data path when
pause state changes.

`FUN_14065acb0` issues the native `LoadGame` command with campaign and slot
arguments. `FUN_140660210` selects a campaign/slot and refreshes the native save
list. `FUN_14065da30` issues `RestartFromCheckpoint`. These calls confirm that
slot selection and map loading are delegated to the native save manager rather
than implemented as a UI-only state change.

`FUN_1400d5c60` is the physical save executor entry. It rejects disabled saves,
registers the savegame operation with the native async processor and uses the
`Savegame` operation tag. The native strings identify the processor and file
errors that must be surfaced by the rewrite.

## Native version/build compatibility evidence

The executable contains explicit save version messages:

- save version too old/new
- save version older than current
- save build flags differ from current
- multiple maps found in a savegame
- invalid savegame data
- unable to extract `gameSpawnInfo`

The implementation must read the current native version/build values from the
installed executable/decls and apply the same acceptance range. It must not
silently upgrade or downgrade a payload that the original would reject.

## Decision: current owners are adapters, not the final save architecture

The current pause/UI and gameplay structure is not being treated as a model for
new save code. `pause_state` is only the existing Flash data projection;
`loading_screen` is only the existing transition presentation; and the many
runtime owners remain authorities for their own live state. The final save
architecture adds a narrow `savegame` format/document/coordinator boundary and
adapts those owners to it. It does not add another monolithic resource that
reaches through private fields, and it does not force the pause UI to know file
formats or level teardown details.

## Persistent owner evidence

The existing rewrite separates campaign-global and map-scoped state:

- `PlayerStatistics` loads profile state once and exposes `saved_counts` and
  `restore`, but no profile writer exists yet.
- `DiscoveredDocuments` persists inventory quantities, equipped slots, coins,
  crafting stock, charms, shortcuts and journal records across map retirement.
- `Player`, `PlayerActions`, `Powers`, `GameLogic`, `PhysicsScene` and map-scoped
  runtime owners are rebuilt per level.
- `LevelLifetime` retires the outgoing map before `PreparedLevel` publishes the
  next one; `LevelPrepare` builds new authored resources and default player state.
- Existing diagnostic/state accessors expose player health/mana/position/velocity,
  active states, inventory snapshots and player statistics, but exact restore
  APIs are not yet complete.

This split determines the restore order: validate/load the native slot, resolve
its map, retire the current map, rebuild authored resources, restore campaign
profile/inventory before equipment admission, restore map/persistent component
state, then restore player/clock/game-logic state before unpausing.

## Native save request and low-level write sequence

`FUN_140660ba0` is the native persistence save path. It captures the current
native memory checkpoint, refreshes the checkpoint file object, records the
slot/campaign identity and calls the low-level save processor. The native
processor serializes the payload and metadata together; auto-save restrictions,
save enablement and low-level failure route through the manager's completion
handler.

`FUN_1406605e0` is the save manager tick. It evaluates save eligibility and
risk/complexity conditions, can delay or cancel quick saves, performs the
in-memory checkpoint step, then invokes persistence save. Native logs explicitly
say when gameplay delays/cancels a risky save and when a low-level save fails.

`FUN_14065eeb0` finalizes the save payload: it flushes the checkpoint file,
serializes the `game.details` record through `FUN_1406583f0`, and completes the
screenshot file. `FUN_14065b2b0` then reports success/failure, refreshes the
slot list and advances pending save requests. This is the native ordering the
coordinator must reproduce.


`FUN_140658100` constructs the native save file objects: `checkpoint.dat` uses
save-file type `6` and an 11 MiB working buffer, `game.details` uses type `1`
and an 0x800-byte buffer, and `screenshot.png` uses type `0x28` and its own
buffer. `FUN_1406583f0` writes the SLOT directory and the recovered metadata
fields in native order: difficulty, mapDesc, chaosLevel, character, mission,
chapter, slotType, mapName, gameVersion, savegameVersion `54`, profile playtime,
mtime/date, screenshot and fileChecksum. This makes the metadata writer
contract concrete, but does not make `checkpoint.dat` writable without its
serializer stream.

`FUN_14065b2b0` receives native save completion: it refreshes the save list,
updates screenshot state, clears save flags and selects the next pending request.
On persistent-save failure it routes to `RestartFromMemoryCheckpoint` rather
than pretending the save succeeded.

## Native save admission evidence

`FUN_140656f50` is the native save-admission gate. It rejects or reports saves
when saveGame is disabled, initial frames are incomplete, the game is inactive,
the player is null/dead, loading is in progress, an entity is being removed or
its context is changing. It also checks native action holders.

`FUN_1406571d0` reports active save blockers held by entities. `FUN_140657290`
reports actions considered too complex to save, and `FUN_1406588d0` identifies
risk classes. `FUN_1406605e0` uses these gates to delay, cancel or continue a
save. The rewrite coordinator must call/reproduce this admission result from
its actual owners; it must not invent a generic “quiescent” rule or silently
force a save through a native blocker.

## Native checkpoint physical compressor evidence

The save-thread compressor entry `FUN_1400d6140` constructs
`idSaveGameThread_CompressBlockTask`/`DecompressTask` jobs over 0x10000-byte
input blocks. The observed SLOT31/SLOT33 checkpoint files begin with a native
MD5_BlockChecksum over all remaining bytes (the first u32 equals the checksum
of `checkpoint.dat[4..]`). The remaining outer record still contains additional
length/processor framing before the Arithmetic→LZSS stream; direct ARKS output
is not at the disk prefix. The public idTech save pipeline uses 256 KiB uncompressed input
units and 128 KiB compressed output frames with raw DEFLATE and optional
MD5_BlockChecksum trailers; those constants are now explicit in the physical
codec while DH2's task selection remains checked against executable evidence. `FUN_1400d6140` selects `idCompressor_Arithmetic` as its outer bitstream and
`idCompressor_LZSS_ByteAligned` as the inner block codec (the vtable factories
are `FUN_140158920` and `FUN_140158960`). Arithmetic uses a 16-bit adaptive
256-symbol model, resets every 16384 bytes, and packs LSB-first bits; LZSS uses
0x20000-byte blocks, 16-bit offsets, 8-bit lengths and a four-word minimum
match; these DH2-specific values come from `FUN_140159580`, not the public
idTech defaults. The save-thread wrapper supplies physical block lengths/ordering around
this Arithmetic→LZSS chain, so codec and outer checkpoint records remain
separate owners. `FUN_1400d6140` is invoked by `FUN_1400d5a50` for each
serialized file record, not as a standalone whole-file codec. LZW is registered
elsewhere as a benchmark/alternate codec, not the observed save-thread
selection. The first four disk bytes equal `MD5_BlockChecksum(checkpoint.dat[4..])`;
the remaining outer record contains per-record length/processor framing before
the Arithmetic→LZSS payload. The exact disk record table (remaining type/length
words and boundaries) is not yet proven; `outer.rs` is a diagnostic probe, not
a general native-load decoder. Replay remains blocked until those records are
split and restored.

## Native checkpoint stream framing evidence

`FUN_14065ef30` writes the native memory checkpoint stream header before calling
`FUN_140660e30`. The first 0x4c bytes include:

- magic `0x534b5241` (`ARKS` in little-endian)
- savegame version `0x36` (54)
- current game version
- native build/unknown version fields
- serializer flags derived from the save request

It then serializes map history, persistent state and registered checkpoint
sections into the save-game file object. `FUN_14065f7d0` gathers component
serializers, invokes each eligible component's save callback with version 54,
and writes serializer lists/identity metadata. `FUN_140660e30` writes exactly
two u32 values, three length-prefixed byte blocks, a u32 section count, and
length-prefixed indexed section records. `FUN_14000b690` confirms the native
length-prefixed blob helper. At completion it writes a final stream
header/section marker and logs the exact memory-file byte count. A private
SLOT31 inspection confirms the disk `checkpoint.dat` does not begin with raw
ARKS (its first word is `0xd1b3d084`), so the physical save processor applies an
additional transform after the in-memory serializer stream.

`FUN_14064f740` starts the physical save processor with the map/slot name,
metadata payload and save type. It chooses the native save path and handles
checkpoint timing; `FUN_14064eee0` gates saves on the native save manager and
saveGame_enable state. `FUN_14064f000` is the corresponding physical load entry:
it stores the selected SLOT metadata and delegates file extraction to the native
filesystem/save processor vtable, returning failure when the native processor
rejects the payload. This confirms that the checkpoint format is a native save
stream with an explicit header and processor-owned transform, not a generic
standalone archive.

## Native payload evidence: checkpoint.dat is a serializer stream

Private original slots contain `checkpoint.dat` alongside `game.details` and
`screenshot.png`. The payload is not a plain text or obvious standalone archive;
its first bytes differ between slots and no readable field names occur in the
sampled payloads.

Ghidra evidence for `FUN_1407bcb60` shows the native component serializer reading
and writing a stream with explicit binary fields, type/version checks and
component-specific dispatch. It validates a `0x4b484353` stream marker in the
load branch, reads indexed component state, dispatches serializer callbacks by
component identity and rejects/restores missing nodes with save-specific errors.
`FUN_140588580` shows a component's `Savegame_SerializePostSpawn` path resolving
its asset/tree state before delegating to the serializer. This confirms that
`checkpoint.dat` cannot be recreated from player/inventory names or a guessed
JSON/bincode snapshot; the serializer registry and stream framing must be
recovered.

## Decision: exact native codec before replay integration

The replay file remains a deterministic input/checkpoint diagnostic, but a full
golden replay must carry a native save identity/checksum and invoke the same
load lifecycle. The current player-anchor-only start is explicitly legacy and
cannot establish a complete golden baseline.

The next research task before writing the codec is to follow the native save
processor vtable/serializer implementations behind `idSaveGameProcessorSaveFiles`
and `arkSavegameSerializer`, then capture original save directories before and
after controlled actions. No payload field order or chunk format is guessed from
rewrite state names.
