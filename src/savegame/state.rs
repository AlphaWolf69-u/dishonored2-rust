#[derive(Clone, Debug, PartialEq)]
pub struct InventoryState {
    pub quantities: std::collections::BTreeMap<String, u32>,
    pub equipped: Vec<(u8, String)>,
}
