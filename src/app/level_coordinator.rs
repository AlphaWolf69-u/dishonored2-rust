//! Level transition request and phase ownership.
use std::collections::VecDeque;

use bevy::prelude::*;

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
}

impl Default for LevelCoordinator {
    fn default() -> Self {
        Self {
            pending: VecDeque::new(),
            phase: Phase::Playing,
        }
    }
}

impl LevelCoordinator {
    pub(super) fn enqueue(&mut self, request: String) {
        self.pending.push_back(request);
    }
    pub(super) fn begin_retirement(&mut self) {
        self.phase = Phase::Retiring;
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
