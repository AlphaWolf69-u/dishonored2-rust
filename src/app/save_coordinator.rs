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
    pub(super) error: Option<String>,
}

impl Default for SaveCoordinator {
    fn default() -> Self {
        Self {
            phase: Phase::Idle,
            command: None,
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
    pub(super) fn fail(&mut self, error: impl Into<String>) {
        self.error = Some(error.into());
        self.phase = Phase::Failed;
    }
}
