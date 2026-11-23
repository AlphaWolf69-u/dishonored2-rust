//! Entity component insertion order (878a50 and its 87b5d0 search).
use crate::storage::PointerList;

/// A cached class list and an uncached component walk deliberately differ on
/// equal IDs. The entity owner decides whether a class cache exists. Class
/// metadata is required for each actual component in the uncached path.
pub fn insertion_slot(
    components: &PointerList,
    class_id: i32,
    cached_classes: Option<&mut Vec<u16>>,
    mut class_of: impl FnMut(u64) -> Result<i32, String>,
) -> Result<usize, String> {
    if let Some(classes) = cached_classes {
        let key = class_id as u16;
        let slot = if classes
            .last()
            .is_none_or(|&last| i32::from(last) <= class_id)
        {
            classes.len()
        } else {
            // 87b5d0 is a lower-bound search over unsigned 16-bit IDs.
            classes.partition_point(|&value| value < key)
        };
        // 59bc90/8788d0's ordered logical insertion is Vec::insert. Engine
        // allocator ownership is supplied by the Rust container.
        classes.insert(slot, key);
        Ok(slot)
    } else {
        for (index, &component) in components.values().iter().enumerate() {
            if class_id <= class_of(component)? {
                return Ok(index);
            }
        }
        Ok(components.values().len())
    }
}

