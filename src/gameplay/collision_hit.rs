//! Collision metadata shared by query producers and their consumers.

#[derive(Clone, Copy, Debug)]
pub struct ShapeHitInfo {
    pub body_id: Option<u32>,
    pub material_id: u16,
    pub shape_key: u32,
    pub filter_info: u32,
    pub user_data: u64,
}
