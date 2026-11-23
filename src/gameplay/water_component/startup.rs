//! Water component4d6850 startup; declaration and world resources stay owned
//! by the level. Every runtime boundary is required, including contact updates.
use super::WaterComponent;
use crate::gameplay::component_state::entity::ComponentHandle;
pub(crate) mod physics;

pub struct WaterDeclaration {
    pub materials: [Option<usize>; 2],
    pub is_ocean: bool,
    pub density: f32,
    pub current: [f32; 3],
}

pub trait WaterStartupWorld {
    fn water(&self, reference: ComponentHandle) -> Result<&WaterComponent, String>;
    fn water_mut(&mut self, reference: ComponentHandle) -> Result<&mut WaterComponent, String>;
    fn admit(&mut self, reference: ComponentHandle) -> Result<(), String>;
    ///877720 resolves the component once; its movement body can change during
    /// bounds/material callbacks and must be read again before registration.
    fn trigger(&mut self, entity: usize) -> Result<ComponentHandle, String>;
    fn trigger_body(&self, trigger: ComponentHandle) -> Result<u32, String>;
    /// Main shape calcAabb on the body's live transform, not its packed bounds.
    fn shape_bounds(&mut self, body: u32) -> Result<[[f32; 4]; 2], String>;
    fn material_flags(&self, material: usize) -> Result<u8, String>;
    fn resolve_material(&mut self, material: usize) -> Result<u16, String>;
    fn set_material(&mut self, body: u32, material: u16) -> Result<(), String>;
    ///651d30/650bf0 visits existing water-contact bodies after publication.
    fn notify_contacts(&mut self, reference: ComponentHandle) -> Result<(), String>;
}

/// Publish through the canonical pool so material/contact callbacks can resolve
/// this same component without taking it out of its owner or copying its state.
pub fn start_water(
    reference: ComponentHandle,
    declaration: &WaterDeclaration,
    world: &mut impl WaterStartupWorld,
) -> Result<(), String> {
    world.admit(reference)?;
    let trigger = world.trigger(
        world
            .water(reference)?
            .owner
            .entity
            .ok_or("water component has no entity")?,
    )?;
    let body = world.trigger_body(trigger)?;
    let bounds = world.shape_bounds(body)?;
    world.water_mut(reference)?.plane =
        Some([0., 0., 1., crate::float::subtract(0., bounds[1][2])]);
    let selected = usize::from(declaration.is_ocean);
    if let Some(material) = declaration.materials[selected] {
        if world.material_flags(material)? & 0x20 == 0 {
            return Err("water requires a trigger physics material".into());
        }
        let body = world.trigger_body(trigger)?;
        let material = world.resolve_material(material)?;
        world.set_material(body, material)?;
    }
    world.water_mut(reference)?.flow_and_density = Some([
        declaration.current[0],
        declaration.current[1],
        declaration.current[2],
        declaration.density,
    ]);
    world.notify_contacts(reference)
}

