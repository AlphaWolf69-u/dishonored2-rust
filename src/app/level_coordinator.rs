//! Level transition request and phase ownership.
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};

use bevy::prelude::*;

static EXTERNAL_REQUESTS: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static EXTERNAL_PENDING: AtomicBool = AtomicBool::new(false);

pub(super) fn enqueue_external(request: impl Into<String>) {
    EXTERNAL_REQUESTS.lock().unwrap().push_back(request.into());
    EXTERNAL_PENDING.store(true, Ordering::Release);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Playing,
    Retiring,
    Preparing,
    Publishing,
}

#[derive(Resource, Debug)]
pub(super) struct LevelCoordinator {
    pub(super) pending: VecDeque<String>,
    pub(super) phase: Phase,
    pub(super) resident_map: Option<String>,
    pub(super) resource_generation: u64,
}

impl Default for LevelCoordinator {
    fn default() -> Self {
        Self {
            pending: VecDeque::new(),
            phase: Phase::Playing,
            resident_map: None,
            resource_generation: 0,
        }
    }
}

impl LevelCoordinator {
    pub(super) fn absorb_external(&mut self) {
        if !EXTERNAL_PENDING.swap(false, Ordering::AcqRel) {
            return;
        }
        let mut requests = EXTERNAL_REQUESTS.lock().unwrap();
        self.pending.extend(requests.drain(..));
    }

    pub(super) fn begin_retirement(&mut self) {
        self.phase = Phase::Retiring;
    }

    pub(super) fn begin_level(&mut self, map: &str) -> bool {
        let reuse = self.resident_map.as_deref() == Some(map);
        if !reuse {
            self.resource_generation = self.resource_generation.wrapping_add(1);
        }
        self.resident_map = Some(map.to_owned());
        self.phase = Phase::Retiring;
        reuse
    }

    pub(super) fn close_map_preparation(&mut self, world: &mut World) {
        self.begin_retirement();
        super::level_lifetime::close_map_preparation(world);
    }

    pub(super) fn begin_preparation(&mut self) {
        self.phase = Phase::Preparing;
    }
    pub(super) fn begin_publication(&mut self) {
        self.phase = Phase::Publishing;
    }
    pub(super) fn finish(&mut self) {
        self.phase = Phase::Playing;
    }
}
