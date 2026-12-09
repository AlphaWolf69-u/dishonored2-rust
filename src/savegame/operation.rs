//! Native save/load operation phases and validated requests.

use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Requested,
    NativeAdmission,
    Serialize,
    Commit,
    Validate,
    RetireOutgoing,
    PrepareLevel,
    ReuseResidentResources,
    RestoreOwners,
    Publish,
    Complete,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadRequest {
    pub slot: PathBuf,
    pub expected_map: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveRequest {
    pub slot: PathBuf,
    pub quick: bool,
}
