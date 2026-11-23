//! Render-view806c30 query ownership; completion is consumed by88d060.
use crate::gameplay::{
    collision_queries::{CollisionQueries, QueryError, QueryId},
    shape_point_query::ShapePointContact,
    world_point_query::WorldPointRequest,
};

pub struct EnvironmentViewQuery {
    pub id: QueryId,
}
impl Default for EnvironmentViewQuery {
    fn default() -> Self {
        Self {
            id: QueryId::INVALID,
        }
    }
}
impl EnvironmentViewQuery {
    /// Always cancel an unconsumed request first, including when this view
    /// stops being active. A missing world remains an invalid query, not a
    /// completed empty contact list.
    pub fn submit(
        &mut self,
        queries: &mut CollisionQueries<WorldPointRequest, ShapePointContact>,
        active: bool,
        world_available: bool,
        camera_position: [f32; 3],
    ) -> Result<(), QueryError> {
        if self.id.is_valid() {
            queries.cancel(&mut self.id)?;
        }
        if active {
            self.id = queries.submit(
                WorldPointRequest::environment(camera_position),
                world_available,
            )?;
        }
        Ok(())
    }
}

