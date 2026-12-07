//! Equipment admission and retirement lifecycle owner.
use super::*;

impl PlayerActions {
    pub fn close_acquisitions(&self) {
        self.cancelled.store(true, Ordering::Release);
        for pending in self.loading.values() {
            pending.cancelled.store(true, Ordering::Release);
        }
        for pending in self.power_loading.values() {
            pending.cancelled.store(true, Ordering::Release);
        }
        for pending in self.metadata_loading.values() {
            pending.cancelled.store(true, Ordering::Release);
        }
        for pending in self.owned_loading.values() {
            pending.cancelled.store(true, Ordering::Release);
        }
    }

    pub fn debug_startup_pending(&self) -> String {
        format!("rehydrated={} loading={:?} power_loading={} metadata_loading={:?} ready={} power_ready={} selections={} owned_loading={:?} prepared_owned={} prepared_metadata={} owned_targets={} ready_items={:?}",
            self.rehydrated, self.loading.keys().collect::<Vec<_>>(), self.power_loading.len(),
            self.metadata_loading.keys().collect::<Vec<_>>(), self.ready.len(), self.power_ready.len(),
            self.selection_requests.len(), self.owned_loading.keys().collect::<Vec<_>>(),
            self.prepared_owned_equipment.len(), self.prepared_owned_metadata.len(), self.owned_targets.len(),
            self.ready.iter().map(|ready|ready.item.path.as_ref()).collect::<Vec<_>>())
    }

    pub fn startup_pending(&self) -> bool {
        !self.rehydrated
            || !self.fx.ready
            || self
                .motion_blur
                .as_ref()
                .is_some_and(|fx| !fx.ready && !fx.closed)
            || !self.loading.is_empty()
            || !self.power_loading.is_empty()
            || !self.metadata_loading.is_empty()
            || !self.ready.is_empty()
            || !self.power_ready.is_empty()
            || !self.selection_requests.is_empty()
            || !self.owned_loading.is_empty()
            || !self.prepared_owned_equipment.is_empty()
            || !self.prepared_owned_metadata.is_empty()
            || !self.owned_targets.is_empty()
    }

    pub(in crate::app) fn equipment_admission_pending(&self) -> bool {
        !self.loading.is_empty()
            || !self.power_loading.is_empty()
            || !self.metadata_loading.is_empty()
            || !self.owned_loading.is_empty()
            || !self.prepared_owned_equipment.is_empty()
            || !self.prepared_owned_metadata.is_empty()
            || !self.owned_targets.is_empty()
            || !self.ready.is_empty()
            || !self.power_ready.is_empty()
            || !self.selection_requests.is_empty()
            || !self.selected_ammunition.is_empty()
            || !self.removed_equipment.is_empty()
            || !self.power_targets.is_empty()
            || !self.potion_results.is_empty()
            || !self.metadata_order.is_empty()
            || !self.shortcut_items.is_empty()
    }

    pub fn retire_acquisitions(&mut self) -> bool {
        self.close_acquisitions();
        // This path can run before gameplay Stop during failed loading. Keep
        // accepted event leases in the same admission owner until its Audio
        // retirement, rather than losing a reservation key with a Ready task.
        for ready in &mut self.ready {
            self.animation_audio.transfer(ready.audio_scope.take());
        }
        for ready in &mut self.power_ready {
            self.animation_audio.transfer(ready.audio_scope.take());
        }
        self.ready.clear();
        self.power_ready.clear();
        self.prepared_owned_equipment.clear();
        self.prepared_owned_metadata.clear();
        let running = |pending: &mut Pending| {
            let task = pending
                .task
                .get_mut()
                .unwrap_or_else(|error| error.into_inner());
            block_on(poll_once(task)).is_none()
        };
        self.loading.retain(|_, pending| running(pending));
        self.power_loading.retain(|_, pending| {
            let task = pending
                .task
                .get_mut()
                .unwrap_or_else(|error| error.into_inner());
            block_on(poll_once(task)).is_none()
        });
        self.metadata_loading.retain(|_, pending| {
            if pending.complete.is_some() {
                return false;
            }
            let task = pending
                .task
                .get_mut()
                .unwrap_or_else(|error| error.into_inner());
            block_on(poll_once(task)).is_none()
        });
        self.owned_loading.retain(|_, pending| {
            let task = pending
                .task
                .get_mut()
                .unwrap_or_else(|error| error.into_inner());
            block_on(poll_once(task)).is_none()
        });
        self.loading.is_empty()
            && self.power_loading.is_empty()
            && self.metadata_loading.is_empty()
            && self.owned_loading.is_empty()
    }
}
