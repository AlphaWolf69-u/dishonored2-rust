//! Stable entity/component identity tables owned by the physics scene.
use super::*;

/// Canonical authored/runtime identity tables. Physics, interaction and
/// persistence owners borrow this rather than each maintaining an entity map.
pub(super) struct EntityRegistry {
    pub types: Arc<ComponentTypes>,
    pub factories: [u32; 64],
    pub classes: [i32; 64],
    pub entities: Vec<PhysicsEntity>,
    pub free_entities: Vec<usize>,
    pub shared_indices: HashMap<crate::gameplay::entity_lifetime::EntityId, usize>,
    pub declarations: HashMap<u64, ComponentDeclaration>,
}
