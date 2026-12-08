//! Pause save-menu presentation state.
use super::save_controller::Command;

#[derive(Clone, Debug, Default)]
pub(super) struct SaveViewModel {
    pub can_save: bool,
    pub can_load: bool,
    pub quick_save_available: bool,
    pub selected_slot: Option<i32>,
    pub pending: Option<Command>,
    pub error: Option<String>,
}

impl SaveViewModel {
    pub(super) fn clear_error(&mut self) {
        self.error = None;
    }

    pub(super) fn begin(&mut self, command: Command) {
        self.pending = Some(command);
        self.clear_error();
    }

    pub(super) fn summary(&self) -> String {
        format!(
            "can_save={} can_load={} quick_save={} slot={:?} pending={:?} error={:?}",
            self.can_save,
            self.can_load,
            self.quick_save_available,
            self.selected_slot,
            self.pending,
            self.error
        )
    }
}
