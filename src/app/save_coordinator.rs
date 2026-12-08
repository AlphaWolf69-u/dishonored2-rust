//! Application save/load request coordinator.
//!
//! This resource owns operation status only. Native bytes belong to
//! `crate::savegame::format`; gameplay owners will provide state bridges.
use bevy::prelude::*;

// Native processor phases are declared together so later serializer evidence
// can fill the state machine without another UI/API redesign.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Idle,
    Requested,
    NativeAdmission,
    Serialize,
    Commit,
    Validate,
    Restore,
    Complete,
    Failed,
}

#[derive(Resource, Debug)]
pub(super) struct SaveCoordinator {
    pub(super) phase: Phase,
    pub(super) command: Option<crate::gameplay::pause_state::SaveCommand>,
    pub(super) player: Option<crate::savegame::state::PlayerState>,
    pub(super) inventory: Option<crate::savegame::state::InventoryState>,
    pub(super) profile: Option<crate::savegame::state::ProfileState>,
    pub(super) clock: Option<crate::savegame::state::ClockState>,
    pub(super) error: Option<String>,
}

impl Default for SaveCoordinator {
    fn default() -> Self {
        Self {
            phase: Phase::Idle,
            command: None,
            player: None,
            inventory: None,
            profile: None,
            clock: None,
            error: None,
        }
    }
}

impl SaveCoordinator {
    pub(super) fn request(&mut self, command: crate::gameplay::pause_state::SaveCommand) {
        self.command = Some(command);
        self.error = None;
        self.phase = Phase::Requested;
    }

    #[allow(dead_code)]
    pub(super) fn capture(&mut self, world: &World) -> Result<(), String> {
        if self.phase != Phase::Requested {
            return Ok(());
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
        self.phase = Phase::NativeAdmission;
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
        if let Err(error) = coordinator.capture(world) {
            coordinator.fail(error);
        }
    });
}
