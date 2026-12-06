//! Component registry, deferred publication and retirement state owned by the scene.
use super::*;

/// Lifecycle coordination state shared by component admission and retirement.
pub(super) struct ComponentLifecycle {
    pub registry: Option<ComponentRegistry>,
    pub deferred: DeferredPhysicsState,
    pub signals: PublicationSignals<usize, usize>,
    pub retirement: Option<lifetime::Retirement>,
    pub gameplay_component_drain: Option<lifetime::Retirement>,
}
