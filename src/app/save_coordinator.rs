//! Application save/load request coordinator.
//!
//! This resource owns operation status only. Native bytes belong to
//! `crate::savegame::format`; gameplay owners will provide state bridges.
use bevy::prelude::*;

// Native processor phases are declared together so later serializer evidence
// can fill the state machine without another UI/API redesign.
pub(super) use crate::savegame::coordinator::Phase;

#[derive(Resource, Debug)]
pub(super) struct SaveCoordinator {
    pub(super) phase: Phase,
    pub(super) command: Option<crate::gameplay::pause_state::SaveCommand>,
    pub(super) slot: Option<i32>,
    pub(super) player: Option<crate::savegame::state::PlayerState>,
    pub(super) inventory: Option<crate::savegame::state::InventoryState>,
    pub(super) profile: Option<crate::savegame::state::ProfileState>,
    pub(super) clock: Option<crate::savegame::state::ClockState>,
    pub(super) persistent_entities: Option<Vec<crate::savegame::state::PersistentEntityState>>,
    pub(super) pending_load: Option<crate::savegame::document::Slot>,
    pub(super) decoded_checkpoint: Option<Vec<u8>>,
    pub(super) error: Option<String>,
}

impl Default for SaveCoordinator {
    fn default() -> Self {
        Self {
            phase: Phase::Idle,
            command: None,
            slot: None,
            player: None,
            inventory: None,
            profile: None,
            clock: None,
            persistent_entities: None,
            pending_load: None,
            decoded_checkpoint: None,
            error: None,
        }
    }
}

impl SaveCoordinator {
    pub(super) fn request(
        &mut self,
        command: crate::gameplay::pause_state::SaveCommand,
        slot: Option<i32>,
    ) {
        self.command = Some(command);
        self.slot = slot;
        self.error = None;
        self.phase = Phase::Requested;
    }

    #[allow(dead_code)]
    pub(super) fn capture(&mut self, world: &World) -> Result<(), String> {
        if self.phase == Phase::RetireOutgoing || self.phase == Phase::PrepareLevel {
            if world
                .resource::<super::loading_screen::Acquisition>()
                .finished
            {
                self.phase = if self.phase == Phase::RetireOutgoing {
                    Phase::PrepareLevel
                } else {
                    Phase::ReuseResidentResources
                };
            }
            return Ok(());
        }
        if self.phase == Phase::ReuseResidentResources {
            if let Some(decoded) = &self.decoded_checkpoint {
                crate::savegame::format::checkpoint_stream::Stream::parse_opaque(decoded).map_err(
                    |error| format!("native ARKS owner restore framing failed: {error}"),
                )?;
                self.phase = Phase::RestoreOwners;
                return Ok(());
            }
            self.phase = Phase::RestoreOwners;
            return Err(
                "native checkpoint restore is not yet decoded; keeping gameplay paused".into(),
            );
        }
        if self.phase == Phase::RestoreOwners {
            self.phase = Phase::Complete;
            return Ok(());
        }
        if self.phase != Phase::Requested {
            return Ok(());
        }
        let command = self
            .command
            .ok_or("save coordinator request missing command")?;
        if matches!(
            command,
            crate::gameplay::pause_state::SaveCommand::Load
                | crate::gameplay::pause_state::SaveCommand::QuickLoad
        ) {
            return self.begin_load();
        }
        if command == crate::gameplay::pause_state::SaveCommand::Delete {
            return self.delete_slot();
        }
        if command == crate::gameplay::pause_state::SaveCommand::Restart {
            self.phase = Phase::Validate;
            return Err("native restart requires a recovered memory-checkpoint request".into());
        }
        let acquisition = world
            .get_resource::<super::loading_screen::Acquisition>()
            .ok_or("save requested without loading owner")?;
        if !acquisition.finished {
            return Err("native save admission rejected: loading is in progress".into());
        }
        if world
            .get_resource::<super::player_actions::PlayerActions>()
            .is_some_and(|actions| actions.startup_pending())
        {
            return Err(
                "native save admission rejected: player action admission is pending".into(),
            );
        }
        let player = world
            .get_resource::<super::player::PlayerState>()
            .and_then(|state| state.player.as_ref())
            .ok_or("save requested without a live player")?;
        let clock = world
            .get_resource::<crate::gameplay::game_clock_runtime::ClockRuntime>()
            .ok_or("save requested without the game clock")?
            .save_state()?;
        let inventory = world
            .get_resource::<super::interaction_focus::DiscoveredDocuments>()
            .map(super::inventory_save_projection)
            .ok_or("save requested without inventory")?;
        let profile = world
            .get_resource::<super::player_statistics::PlayerStatistics>()
            .map(|stats| crate::savegame::state::ProfileState {
                values: stats.profile_dictionary().clone(),
            })
            .ok_or("save requested without profile statistics")?;
        self.player = Some(crate::savegame::state::PlayerState::capture(player));
        self.inventory = Some(inventory);
        self.profile = Some(profile);
        self.clock = Some(clock);
        self.persistent_entities = world
            .get_resource::<super::physics_scene::PhysicsScene>()
            .map(|scene| scene.persistent_save_projection());
        self.phase = Phase::NativeAdmission;
        if matches!(
            command,
            crate::gameplay::pause_state::SaveCommand::Save
                | crate::gameplay::pause_state::SaveCommand::QuickSave
        ) {
            self.commit_loaded_slot_clone()?;
        }
        Ok(())
    }

    fn commit_loaded_slot_clone(&mut self) -> Result<(), String> {
        let source = self
            .pending_load
            .as_ref()
            .ok_or("native save writer has no loaded checkpoint source")?;
        let saves =
            crate::gameplay::save_list::Saves::locate().ok_or("save directory unavailable")?;
        let headers = crate::gameplay::save_list::system_list(
            crate::gameplay::save_list::read_headers(&saves.folder),
            saves.campaign,
        );
        let slot = self.slot.unwrap_or_else(|| {
            if self.command == Some(crate::gameplay::pause_state::SaveCommand::QuickSave) {
                saves.campaign * 30 + 3
            } else {
                crate::gameplay::save_list::next_free_slot(
                    &headers,
                    saves.campaign,
                    saves.save_type,
                )
            }
        });
        if slot < 0 {
            return Err("native save writer has no free slot".into());
        }
        let destination = saves.folder.join(format!("SLOT{slot:02}"));
        if destination.exists() {
            return Err(format!(
                "native save replacement semantics are not yet recovered for {}",
                destination.display()
            ));
        }
        let slot_type =
            if self.command == Some(crate::gameplay::pause_state::SaveCommand::QuickSave) {
                1
            } else {
                2
            };
        crate::savegame::format::slot::clone_slot(&source.root, &destination, slot_type)?;
        if let Some(profile) = &self.profile {
            if let Err(error) =
                crate::savegame::format::profile::write(&saves.folder, &profile.values)
            {
                let _ = std::fs::remove_dir_all(&destination);
                return Err(error);
            }
        }
        self.phase = Phase::Commit;
        Ok(())
    }

    fn delete_slot(&mut self) -> Result<(), String> {
        let saves =
            crate::gameplay::save_list::Saves::locate().ok_or("save directory unavailable")?;
        let slot = self.slot.ok_or("delete requires a selected native slot")?;
        let path = saves.folder.join(format!("SLOT{slot:02}"));
        if !path.is_dir() {
            return Err(format!(
                "native save slot does not exist: {}",
                path.display()
            ));
        }
        crate::gameplay::save_list::delete_slot(&saves.folder, slot)?;
        self.phase = Phase::Complete;
        Ok(())
    }

    fn begin_load(&mut self) -> Result<(), String> {
        if let Some(path) = std::env::var_os("DH2_GAMEPLAY_REPLAY_CHECKPOINT") {
            let bytes = std::fs::read(&path).map_err(|error| {
                format!("{}: {error}", std::path::PathBuf::from(&path).display())
            })?;
            crate::savegame::format::checkpoint_stream::Stream::parse_opaque(&bytes)
                .map_err(|error| format!("replay native checkpoint fixture: {error}"))?;
            if let Some(map) = std::env::var_os("DH2_GAMEPLAY_REPLAY_MAP") {
                super::request_level(map.to_string_lossy().into_owned());
            }
            self.decoded_checkpoint = Some(bytes);
            self.phase = Phase::Complete;
            return Ok(());
        }
        let saves =
            crate::gameplay::save_list::Saves::locate().ok_or("save directory unavailable")?;
        let headers = crate::gameplay::save_list::system_list(
            crate::gameplay::save_list::read_headers(&saves.folder),
            saves.campaign,
        );
        let slot = self
            .slot
            .or_else(|| headers.first().map(|header| header.slot()))
            .ok_or("no native save slot selected")?;
        let root = saves.folder.join(format!("SLOT{slot:02}"));
        let document = crate::savegame::document::Slot::read(&root)?;
        self.decoded_checkpoint = Some(
            document
                .checkpoint
                .decode_native()
                .map_err(|error| format!("native checkpoint physical decode failed: {error}"))?,
        );
        let map = document
            .header
            .values
            .get("mapName")
            .cloned()
            .ok_or("native save has no mapName")?;
        super::request_level(map);
        self.pending_load = Some(document);
        self.phase = Phase::RetireOutgoing;
        Ok(())
    }

    #[allow(dead_code)]
    pub(super) fn fail(&mut self, error: impl Into<String>) {
        self.error = Some(error.into());
        self.phase = Phase::Failed;
    }
}

pub(super) fn capture(world: &mut World) {
    world.resource_scope(|world, mut coordinator: Mut<SaveCoordinator>| {
        if coordinator.phase == Phase::Commit {
            coordinator.phase = Phase::Complete;
            return;
        }
        if let Err(error) = coordinator.capture(world) {
            coordinator.fail(error);
        }
    });
}
