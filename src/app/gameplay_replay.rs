//! Deterministic gameplay input capture, replay and state checkpoints.
//!
//! The recorder sits at the same boundary as the native player: it captures
//! bound `ActionEvent`s when a simulated game tick consumes them, not raw OS
//! messages or rendered frames. Replay therefore bypasses window timing and
//! mouse smoothing while still exercising the ordinary player/gameplay owners.
use std::{
    collections::BTreeMap,
    fs::File,
    io::{BufRead, BufReader, BufWriter, Write},
    path::PathBuf,
};

use bevy::prelude::*;

use crate::gameplay::{
    game_clock_runtime::ClockRuntime,
    player::{controller::ActionEvent, Player},
};

#[derive(Resource, Default)]
pub(super) struct GameplayReplay {
    mode: Option<Mode>,
    tick: u64,
    checkpointed_tick: u64,
    expected: BTreeMap<u64, [u8; 32]>,
    mismatch: Option<String>,
    initialized: bool,
    reported: bool,
    save_slot: Option<i32>,
    load_requested: bool,
    load_completed: bool,
    last_event_tick: u64,
    checked_expected: usize,
}

enum Mode {
    Record {
        writer: BufWriter<File>,
        armed: bool,
    },
    Replay {
        events: BTreeMap<u64, Vec<ActionEvent>>,
    },
}

impl GameplayReplay {
    pub(super) fn initialize(&mut self) {
        if self.initialized {
            return;
        }
        self.initialized = true;
        let record = std::env::var_os("DH2_GAMEPLAY_RECORD");
        let replay = std::env::var_os("DH2_GAMEPLAY_REPLAY");
        if record.is_some() && replay.is_some() {
            self.mismatch = Some("record and replay cannot both be enabled".into());
            return;
        }
        if let Some(path) = record {
            match Self::record(PathBuf::from(path)) {
                Ok(writer) => {
                    let armed = std::env::var_os("DH2_GAMEPLAY_RECORD_AUTOSTART").is_some();
                    self.mode = Some(Mode::Record { writer, armed });
                    if armed {
                        if let Some(Mode::Record { writer, .. }) = self.mode.as_mut() {
                            let _ = writeln!(writer, "S 0");
                            let _ = writer.flush();
                        }
                        eprintln!("GAMEPLAY_REPLAY_START auto=true");
                    }
                }
                Err(error) => self.mismatch = Some(error),
            }
        } else if let Some(path) = replay {
            match Self::replay(PathBuf::from(path)) {
                Ok((events, expected, save_slot)) => {
                    self.expected = expected;
                    self.save_slot = save_slot;
                    if self.save_slot.is_none() {
                        self.mismatch = Some(
                            "legacy replay has no native save_slot; full golden replay unsupported"
                                .into(),
                        );
                    }
                    self.mode = Some(Mode::Replay { events });
                }
                Err(error) => self.mismatch = Some(error),
            }
        }
    }

    fn record(path: PathBuf) -> Result<BufWriter<File>, String> {
        let file = File::create(&path)
            .map_err(|error| format!("gameplay record create {}: {error}", path.display()))?;
        let mut writer = BufWriter::new(file);
        writeln!(writer, "DH2_GAMEPLAY_REPLAY 1")
            .and_then(|_| writeln!(writer, "fixed_step_bits={:08x}", (1.0f32 / 120.0).to_bits()))
            .and_then(|_| {
                if let Ok(slot) = std::env::var("DH2_GAMEPLAY_SAVE_SLOT") {
                    writeln!(writer, "save_slot={slot}")
                } else {
                    Ok(())
                }
            })
            .and_then(|_| writer.flush())
            .map_err(|error| format!("gameplay record header {}: {error}", path.display()))?;
        eprintln!("GAMEPLAY_REPLAY_RECORD path={}", path.display());
        Ok(writer)
    }

    fn replay(
        path: PathBuf,
    ) -> Result<
        (
            BTreeMap<u64, Vec<ActionEvent>>,
            BTreeMap<u64, [u8; 32]>,
            Option<i32>,
        ),
        String,
    > {
        let file = File::open(&path)
            .map_err(|error| format!("gameplay replay open {}: {error}", path.display()))?;
        let mut events = BTreeMap::<u64, Vec<ActionEvent>>::new();
        let mut expected = BTreeMap::<u64, [u8; 32]>::new();
        let mut save_slot = None;
        for (line_number, line) in BufReader::new(file).lines().enumerate() {
            let line = line.map_err(|error| {
                format!("gameplay replay read line {}: {error}", line_number + 1)
            })?;
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.is_empty() || fields[0].starts_with('#') || fields[0].starts_with("DH2_") {
                continue;
            }
            if let Some(value) = fields[0].strip_prefix("save_slot=") {
                save_slot = Some(value.parse::<i32>().map_err(|_| {
                    format!(
                        "gameplay replay invalid save_slot at line {}",
                        line_number + 1
                    )
                })?);
                continue;
            }
            if fields[0].contains('=') {
                continue;
            }
            match fields[0] {
                "E" if fields.len() == 7 => {
                    let tick = parse_u64(fields[1], line_number)?;
                    let event = ActionEvent {
                        action: parse_i32(fields[2], line_number)?,
                        key: parse_u32(fields[3], line_number)?,
                        flags: parse_u32(fields[4], line_number)?,
                        value: [
                            f32::from_bits(parse_hex_u32(fields[5], line_number)?),
                            f32::from_bits(parse_hex_u32(fields[6], line_number)?),
                        ],
                    };
                    events.entry(tick).or_default().push(event);
                }
                "C" if fields.len() == 3 => {
                    let tick = parse_u64(fields[1], line_number)?;
                    expected.insert(tick, parse_hash(fields[2], line_number)?);
                }
                "S" | "X" => {}
                _ => {
                    return Err(format!(
                        "gameplay replay malformed line {}",
                        line_number + 1
                    ));
                }
            }
        }
        eprintln!(
            "GAMEPLAY_REPLAY_PLAY path={} ticks={} checkpoints={}",
            path.display(),
            events.keys().max().copied().unwrap_or(0),
            expected.len()
        );
        Ok((events, expected, save_slot))
    }

    pub(super) fn toggle_record(&mut self, arm: bool) {
        self.initialize();
        let Some(Mode::Record { writer, armed }) = self.mode.as_mut() else {
            return;
        };
        if *armed == arm {
            return;
        }
        *armed = arm;
        self.tick = 0;
        self.checkpointed_tick = 0;
        self.mismatch = None;
        self.reported = false;
        self.last_event_tick = 0;
        self.checked_expected = 0;
        let marker = if arm { "S" } else { "X" };
        let _ = writeln!(writer, "{marker} 0");
        let _ = writer.flush();
        eprintln!("GAMEPLAY_REPLAY_{}", if arm { "START" } else { "STOP" });
    }

    pub(super) fn completed(&self) -> bool {
        match self.mode.as_ref() {
            Some(Mode::Replay { .. }) => self.reported || self.mismatch.is_some(),
            _ => true,
        }
    }

    pub(super) fn diagnostic_finish(&mut self) -> bool {
        let events_empty = self
            .mode
            .as_ref()
            .is_some_and(|mode| matches!(mode, Mode::Replay { events } if events.is_empty()));
        eprintln!(
            "GAMEPLAY_REPLAY_DIAGNOSTIC_FINAL checked={} expected={} events_empty={} mismatch={}",
            self.checked_expected,
            self.expected.len(),
            events_empty,
            self.mismatch.is_some()
        );
        if matches!(self.mode.as_ref(), Some(Mode::Replay { .. }))
            && self.mismatch.is_none()
            && events_empty
            && self.checked_expected == self.expected.len()
        {
            self.reported = true;
            eprintln!("GAMEPLAY_REPLAY_PASS checkpoints={}", self.expected.len());
            return true;
        }
        self.completed()
    }

    pub(super) fn frame_events(
        &mut self,
        sampled: Vec<ActionEvent>,
        save: Option<&super::save_coordinator::SaveCoordinator>,
    ) -> Vec<ActionEvent> {
        self.initialize();
        if self.save_slot.is_some() && !self.load_completed {
            let Some(save) = save else {
                return Vec::new();
            };
            if save.phase == crate::savegame::coordinator::Phase::Complete {
                self.load_completed = true;
            } else if save.phase == crate::savegame::coordinator::Phase::Failed {
                self.mismatch = Some(
                    save.error
                        .clone()
                        .unwrap_or_else(|| "native replay load failed".into()),
                );
                return Vec::new();
            } else {
                return Vec::new();
            }
        }
        match self.mode.as_mut() {
            Some(Mode::Record { armed: false, .. }) => sampled,
            Some(Mode::Record {
                writer,
                armed: true,
            }) => {
                self.tick = self.tick.wrapping_add(1);
                if !sampled.is_empty() {
                    self.last_event_tick = self.tick;
                }
                for event in &sampled {
                    if let Err(error) = writeln!(
                        writer,
                        "E {} {} {} {} {:08x} {:08x}",
                        self.tick,
                        event.action,
                        event.key,
                        event.flags,
                        event.value[0].to_bits(),
                        event.value[1].to_bits(),
                    ) {
                        self.mismatch
                            .get_or_insert_with(|| format!("gameplay record write: {error}"));
                    }
                }
                let _ = writer.flush();
                sampled
            }
            Some(Mode::Replay { events }) => {
                self.tick = self.tick.wrapping_add(1);
                let output = events.remove(&self.tick).unwrap_or_default();
                if !self.reported
                    && self.mismatch.is_none()
                    && events.is_empty()
                    && self.checked_expected == self.expected.len()
                    && self
                        .expected
                        .keys()
                        .next_back()
                        .is_some_and(|last| self.tick >= *last)
                {
                    self.reported = true;
                    eprintln!("GAMEPLAY_REPLAY_PASS checkpoints={}", self.expected.len());
                }
                output
            }
            None => sampled,
        }
    }

    pub(super) fn checkpoint(
        &mut self,
        player: &Player,
        melee: Option<&super::melee::Melee>,
        save: Option<&super::save_coordinator::SaveCoordinator>,
    ) {
        if matches!(self.mode.as_ref(), Some(Mode::Record { armed: false, .. })) {
            return;
        }
        if self.tick == 0 || self.tick == self.checkpointed_tick {
            return;
        }
        self.checkpointed_tick = self.tick;
        let hash = state_hash(self.tick, player, melee, save);
        match self.mode.as_mut() {
            Some(Mode::Record {
                writer,
                armed: true,
            }) => {
                if self.last_event_tick == 0 || self.tick <= self.last_event_tick {
                    if let Err(error) = writeln!(writer, "C {} {}", self.tick, hex_hash(&hash)) {
                        self.mismatch
                            .get_or_insert_with(|| format!("gameplay checkpoint write: {error}"));
                    }
                }
                let _ = writer.flush();
            }
            Some(Mode::Record { armed: false, .. }) => {}
            Some(Mode::Replay { .. }) => {
                if let Some(expected) = self.expected.get(&self.tick) {
                    if expected == &hash {
                        self.checked_expected += 1;
                    } else {
                        let message = format!(
                            "gameplay replay mismatch tick={} expected={} actual={}",
                            self.tick,
                            hex_hash(expected),
                            hex_hash(&hash)
                        );
                        if self.mismatch.is_none() {
                            eprintln!("GAMEPLAY_REPLAY_MISMATCH {message}");
                            self.mismatch = Some(message);
                        }
                    }
                }
            }
            None => {}
        }
        if self
            .mode
            .as_ref()
            .is_some_and(|mode| matches!(mode, Mode::Replay { .. }))
            && self.mismatch.is_none()
            && !self.reported
            && self
                .expected
                .keys()
                .next_back()
                .is_some_and(|last| self.tick >= *last)
        {
            let events_done = self
                .mode
                .as_ref()
                .is_some_and(|mode| matches!(mode, Mode::Replay { events } if events.is_empty()));
            if events_done {
                self.reported = true;
                eprintln!("GAMEPLAY_REPLAY_PASS checkpoints={}", self.expected.len());
            }
        }
    }
}

pub(super) fn initialize(
    mut replay: ResMut<GameplayReplay>,
    mut save: ResMut<super::save_coordinator::SaveCoordinator>,
) {
    replay.initialize();
    if let Some(slot) = replay.save_slot {
        if !replay.load_requested {
            save.request(crate::gameplay::pause_state::SaveCommand::Load, Some(slot));
            replay.load_requested = true;
        }
    }
}

pub(super) fn checkpoint(
    clock: Res<ClockRuntime>,
    mut replay: ResMut<GameplayReplay>,
    player: Option<Res<super::player::PlayerState>>,
    melee: Option<Res<super::melee::Melee>>,
    save: Option<Res<super::save_coordinator::SaveCoordinator>>,
) {
    if !clock.advanced() {
        return;
    }
    let Some(state) = player else {
        return;
    };
    let Some(player) = state.player.as_ref() else {
        return;
    };
    replay.checkpoint(player, melee.as_deref(), save.as_deref());
}

fn state_hash(
    tick: u64,
    player: &Player,
    melee: Option<&super::melee::Melee>,
    save: Option<&super::save_coordinator::SaveCoordinator>,
) -> [u8; 32] {
    let mut hash = blake3::Hasher::new();
    hash.update(&tick.to_le_bytes());
    for value in player
        .feet()
        .to_array()
        .into_iter()
        .chain(player.velocity().to_array())
    {
        hash.update(&value.to_bits().to_le_bytes());
    }
    for state in player.active_player_states() {
        hash.update(&state.0.to_le_bytes());
    }
    hash.update(&player.health().to_bits().to_le_bytes());
    hash.update(&player.mana().to_bits().to_le_bytes());
    if let Some(save) = save {
        if let Some(state) = &save.player {
            for value in state.feet.into_iter().chain(state.velocity) {
                hash.update(&value.to_bits().to_le_bytes());
            }
            hash.update(&state.yaw.to_bits().to_le_bytes());
            hash.update(&state.health.to_bits().to_le_bytes());
            hash.update(&state.mana.to_bits().to_le_bytes());
        }
        if let Some(inventory) = &save.inventory {
            for (path, quantity) in &inventory.quantities {
                hash.update(path.as_bytes());
                hash.update(&quantity.to_le_bytes());
            }
            for (slot, path) in &inventory.equipped {
                hash.update(&[*slot]);
                hash.update(path.as_bytes());
            }
        }
        if let Some(clock) = save.clock {
            hash.update(&clock.player_timespace.to_le_bytes());
            hash.update(&clock.player_time.to_le_bytes());
            hash.update(&clock.player_delta.to_bits().to_le_bytes());
        }
        if let Some(entities) = &save.persistent_entities {
            for entity in entities {
                hash.update(&entity.id.to_le_bytes());
                hash.update(entity.name.as_bytes());
                for value in entity
                    .position
                    .into_iter()
                    .chain(entity.velocities.into_iter().flatten())
                {
                    hash.update(&value.to_bits().to_le_bytes());
                }
            }
        }
    }
    if let Some((entity, hit)) = melee.and_then(|owner| owner.diagnostic_last_contact()) {
        hash.update(&[1]);
        hash.update(&entity.map(|id| id.raw()).unwrap_or(u64::MAX).to_le_bytes());
        hash.update(&hit.body_id.unwrap_or(u32::MAX).to_le_bytes());
        hash.update(&hit.material_id.to_le_bytes());
        hash.update(&hit.shape_key.to_le_bytes());
        hash.update(&hit.filter_info.to_le_bytes());
        hash.update(&hit.user_data.to_le_bytes());
    } else {
        hash.update(&[0]);
    }
    *hash.finalize().as_bytes()
}

fn hex_hash(hash: &[u8; 32]) -> String {
    let mut output = String::with_capacity(64);
    for byte in hash {
        use std::fmt::Write;
        let _ = write!(output, "{byte:02x}");
    }
    output
}

fn parse_u64(value: &str, line: usize) -> Result<u64, String> {
    value
        .parse()
        .map_err(|_| format!("gameplay replay invalid integer at line {}", line + 1))
}
fn parse_i32(value: &str, line: usize) -> Result<i32, String> {
    value
        .parse()
        .map_err(|_| format!("gameplay replay invalid action at line {}", line + 1))
}
fn parse_u32(value: &str, line: usize) -> Result<u32, String> {
    value
        .parse()
        .map_err(|_| format!("gameplay replay invalid key/flags at line {}", line + 1))
}
fn parse_hex_u32(value: &str, line: usize) -> Result<u32, String> {
    u32::from_str_radix(value, 16)
        .map_err(|_| format!("gameplay replay invalid float bits at line {}", line + 1))
}
fn parse_hash(value: &str, line: usize) -> Result<[u8; 32], String> {
    if value.len() != 64 {
        return Err(format!(
            "gameplay replay invalid checkpoint hash at line {}",
            line + 1
        ));
    }
    let mut hash = [0; 32];
    for (index, byte) in hash.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&value[index * 2..index * 2 + 2], 16).map_err(|_| {
            format!(
                "gameplay replay invalid checkpoint hash at line {}",
                line + 1
            )
        })?;
    }
    Ok(hash)
}
