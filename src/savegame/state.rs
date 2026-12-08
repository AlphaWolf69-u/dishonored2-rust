#[derive(Clone, Debug, PartialEq)]
pub struct PersistentEntityState {
    pub id: u64,
    pub name: String,
    pub position: [f32; 3],
    pub basis: [[f32; 3]; 3],
    pub velocities: [[f32; 3]; 2],
}
