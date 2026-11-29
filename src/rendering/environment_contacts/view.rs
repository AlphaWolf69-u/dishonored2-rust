//! Render-view query and retained selection share one lifetime. Physics owns
//! the world and geometry; this view never allocates a second collision world.
use super::{ContactEntity, EnvironmentContactSelection, EnvironmentViewQuery};
use crate::gameplay::{
    collision_queries::CollisionQueries,
    component_state::{entity::ComponentHandle, ComponentOwner},
    physics_world::storage::WorldStorage,
    shape_point_query::ShapePointContact,
    world_point_query::{WorldPointQuery, WorldPointRequest, WorldQueryShape},
};
use std::sync::Arc;

pub struct EnvironmentViewContacts {
    pub query: EnvironmentViewQuery,
    pub selection: EnvironmentContactSelection,
    /// Started water components at the camera/head query, independently of
    /// render environment volumes. 707c50 selects the highest water plane.
    pub head_water_surface: Option<f32>,
    pub head_water_is_ocean: bool,
    pub head_water_current: Option<[f32; 3]>,
}
impl EnvironmentViewContacts {
    pub fn new(retained_water_height: f32) -> Self {
        Self {
            query: EnvironmentViewQuery::default(),
            selection: EnvironmentContactSelection::new(retained_water_height),
            head_water_surface: None,
            head_water_is_ocean: false,
            head_water_current: None,
        }
    }

    /// Execute queued geometry work against the canonical world, then88d060
    /// consumes only this view's completed request through its live owners.
    pub(crate) fn resolve<'a, 'component>(
        &mut self,
        world: &WorldStorage,
        executor: &mut WorldPointQuery,
        queries: &mut CollisionQueries<WorldPointRequest, ShapePointContact>,
        geometry: impl FnMut(usize) -> Result<WorldQueryShape<'a>, String>,
        component: impl FnMut(ComponentHandle) -> Option<&'component ComponentOwner>,
        entity: impl FnMut(usize) -> Result<ContactEntity, String>,
    ) -> Result<bool, String> {
        world.resolve_point_queries(executor, queries, geometry)?;
        self.selection.consume_query(
            queries,
            &mut self.query.id,
            component,
            &world.bodies,
            &world.quantization.packed,
            entity,
        )
    }
}

///88e220's water publication occurs after ordinary environment tracks. A
/// selected volume only enables its surface when it supplies a real material.
#[derive(Clone, Debug)]
pub struct WaterViewPublication {
    pub surface_material: Option<Arc<str>>,
    pub surface_height: Option<f32>,
    pub update_ocean_height: bool,
}
impl EnvironmentContactSelection {
    pub fn water_publication(
        &self,
        mut material: impl FnMut(usize) -> Result<Option<Arc<str>>, String>,
    ) -> Result<WaterViewPublication, String> {
        let surface_material = self.water.map(&mut material).transpose()?.flatten();
        Ok(WaterViewPublication {
            surface_height: surface_material.as_ref().map(|_| self.water_level),
            surface_material,
            update_ocean_height: self.update_ocean_height(),
        })
    }
}
impl WaterViewPublication {
    /// Numeric publication is independent of the material's pass bindings.
    /// The latter retain the same material identity for the surface draw owner.
    pub fn apply(&self, settings: &mut crate::rendering::ocean::OceanViewInput) {
        settings.water_volume = self.surface_material.is_some();
        if let Some(height) = self.surface_height {
            settings.surface_water_level = height;
        }
    }
}

