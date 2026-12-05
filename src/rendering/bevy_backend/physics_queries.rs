//! Frame-stamped, read-only query inputs from the canonical gameplay physics
//! world. Renderer FX use the same query implementation and shared geometry.
use std::sync::{Arc, RwLock};

use bevy::prelude::*;

pub(crate) struct PhysicsQueryPublication {
    pub camera: Entity,
    pub frame: u32,
    pub world: Arc<RwLock<crate::gameplay::world_point_query::level::LevelPointQueries>>,
    /// The level collision map and its active owners, for the Havok
    /// particle collisions. The original reads the hknp world's compressed
    /// meshes directly; the rewrite now refreshes the machinery-owned view in
    /// `simulate_effects` rather than publishing a second moving-body owner.
    pub collision: Option<(Arc<crate::gameplay::navigation::CollisionMap>, Arc<[bool]>)>,
}
#[derive(Resource, Default)]
pub(crate) struct PhysicsQueryFrame(pub Option<PhysicsQueryPublication>);
