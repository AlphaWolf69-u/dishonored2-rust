//! Rig acquisition diagnostics. Actual sharing belongs to live BasicRig/scene
//! owners and the common Edge skeleton owner, without another global cache.
use std::sync::Arc;

use super::Rig;
use crate::archive::Catalog;

#[derive(Default)]
pub(super) struct Audit {
    identity: usize,
    logical_bytes: usize,
}
impl Drop for Audit {
    fn drop(&mut self) {
        if self.identity != 0 {
            let owner_heap = crate::platform::allocation_tags::live_bytes("animset-owner");
            let owner_reserved =
                crate::platform::allocation_tags::live_reserved_bytes("animset-owner");
            eprintln!("RIG_RELEASE identity={:#x} rig_owned_bytes={} animset_owner_heap_bytes={owner_heap:?} animset_owner_reserved_bytes={owner_reserved:?} tick={:?}", self.identity, self.logical_bytes,
                crate::platform::performance_counter::counter().ok());
        }
    }
}
fn common_owned_bytes(rig: &Rig) -> usize {
    rig.path.capacity()
        + rig.property_groups.capacity() * std::mem::size_of::<super::PropertyGroup>()
        + rig
            .property_groups
            .iter()
            .map(|group| group.tags.capacity() * std::mem::size_of::<super::PropertyTag>())
            .sum::<usize>()
}
fn owned_bytes(rig: &Rig) -> usize {
    std::mem::size_of::<Rig>()
        + 2 * std::mem::size_of::<usize>()
        + common_owned_bytes(rig)
        + rig.animsets.capacity() * std::mem::size_of::<Arc<super::animset::AnimSet>>()
        + rig.declarations.capacity() * std::mem::size_of::<Arc<super::declaration::Declaration>>()
}
fn wrap(rig: Rig) -> Arc<Rig> {
    let mut rig = Arc::new(rig);
    if rig.audit.is_some() {
        let identity = Arc::as_ptr(&rig) as usize;
        let bytes = owned_bytes(&rig);
        if let Some(audit) = Arc::get_mut(&mut rig).and_then(|rig| rig.audit.as_mut()) {
            audit.identity = identity;
            audit.logical_bytes = bytes;
        }
    }
    rig
}

pub(super) fn acquire(catalog: &Catalog, model: &str) -> Result<Arc<Rig>, String> {
    let normalized = model.replace('\\', "/").to_ascii_lowercase();
    Ok(wrap(super::load_rig(catalog, &normalized)?))
}
