#[derive(Clone, Debug, PartialEq)]
pub struct InventoryState {
    pub quantities: std::collections::BTreeMap<String, u32>,
    pub equipped: Vec<(u8, String)>,
}

impl InventoryState {
    pub fn capture(inventory: &crate::app::interaction_focus::DiscoveredDocuments) -> Self {
        let mut quantities = inventory
            .quantity_snapshot()
            .into_iter()
            .collect::<std::collections::BTreeMap<_, _>>();
        let equipped = inventory.equipped_snapshot();
        quantities.retain(|_, value| *value != 0);
        Self {
            quantities,
            equipped,
        }
    }
}
