//! Resolve ordered world hits through their actual collision component ownership.
use super::{EnvironmentContact, EnvironmentContactSelection, EnvironmentVolumeContact};
use crate::gameplay::{
    body_storage::BodyStorage,
    broadphase::PackedQuantization,
    collision_queries::{CollisionQueries, QueryId},
    collision_user_data::CollisionUserData,
    component_state::{entity::ComponentHandle, ComponentOwner},
    shape_point_query::ShapePointContact,
};

/// Facts supplied by the entity/component owner. The trigger class gate and
/// area-volume class gate in88d060 are independent; a water component alone
/// does not make an arbitrary entity eligible for the trigger test.
pub struct ContactEntity {
    pub trigger_derived: bool,
    pub water_component_flags: Option<u32>,
    pub environment: Option<(usize, bool)>,
}

impl EnvironmentContactSelection {
    /// Complete88d060 contact consumption: clear this view first, consume only
    /// a completed query, then resolve its ordered hits through live components.
    /// Pending/invalid queries keep the retained height but no selected volume.
    pub fn consume_query<'a, Request>(
        &mut self,
        queries: &mut CollisionQueries<Request, ShapePointContact>,
        id: &mut QueryId,
        component: impl FnMut(ComponentHandle) -> Option<&'a ComponentOwner>,
        bodies: &BodyStorage,
        packing: &PackedQuantization,
        entity: impl FnMut(usize) -> Result<ContactEntity, String>,
    ) -> Result<bool, String> {
        self.update(None);
        if !id.is_valid() {
            return Ok(false);
        }
        let mut hits = Vec::new();
        if !queries
            .take_completed(id, &mut hits)
            .map_err(|e| e.to_string())?
        {
            return Ok(false);
        }
        let mut contacts = Vec::with_capacity(hits.len());
        resolve_contacts(&hits, component, bodies, packing, entity, &mut contacts)?;
        self.update(Some(&contacts));
        Ok(true)
    }
}

/// Preserve query order and duplicates. Bounds come from the hit body through
/// c85490's packed getter, never from the entity model or its current wrapper.
pub fn resolve_contacts<'a>(
    hits: &[ShapePointContact],
    mut component: impl FnMut(ComponentHandle) -> Option<&'a ComponentOwner>,
    bodies: &BodyStorage,
    packing: &PackedQuantization,
    mut entity: impl FnMut(usize) -> Result<ContactEntity, String>,
    output: &mut Vec<EnvironmentContact>,
) -> Result<(), String> {
    let start = output.len();
    let result = (|| {
        for hit in hits {
            let owner = CollisionUserData::decode(hit.target.user_data)?.entity(&mut component)?;
            let entity = entity(owner)?;
            let environment = if let Some((index, is_water_volume)) = entity.environment {
                let body = hit.target.body_id.ok_or("environment hit has no body ID")?;
                let body = bodies
                    .get_by_index(body & 0xffffff)
                    .ok_or("environment hit body is missing")?;
                let bounds = packing.unpack_bounds(body.bounds);
                Some(EnvironmentVolumeContact {
                    index,
                    is_water_volume,
                    bounds: bounds.map(|v| [v[0], v[1], v[2]]),
                })
            } else {
                None
            };
            output.push(EnvironmentContact {
                water_component_flags: entity
                    .trigger_derived
                    .then_some(entity.water_component_flags)
                    .flatten(),
                environment,
            });
        }
        Ok(())
    })();
    if result.is_err() {
        output.truncate(start);
    }
    result
}

