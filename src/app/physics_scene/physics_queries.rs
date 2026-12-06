//! Canonical physics query state owned by the scene.
use super::*;

/// The one level collision/query owner shared by gameplay and scene components.
pub(super) struct PhysicsQueries {
    pub world: Arc<RwLock<LevelPointQueries>>,
    pub queries: CollisionQueries<WorldPointRequest, ShapePointContact>,
    pub sensor_queries: Option<occluded_sensor::SensorQueries>,
    pub executor: WorldPointQuery,
}
