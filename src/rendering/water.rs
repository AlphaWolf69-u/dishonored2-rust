//! Water/alpha depth dispatch from 2fe850 and its 2fd8f0 water draw wrapper.
//! Resource readiness, shader ABI, rectangles and actual draws remain with the
//! GPU owner. This iterator does not manufacture completed depth or ocean data.

pub mod parameters;
pub mod program;
pub mod rays;
mod settings;
pub use settings::{
    CausticSettings, WaterReflectionSettings, WaterSettings, WaterWaveSettings,
    FLOAT_PARAMETER_NAMES, IMAGE_PARAMETER_NAMES,
};

/// 3045a0's per-view water/wsRefractedLightDir update. Inputs are the actual
/// parallel-light direction. Preserve the source's separate rounded constants
/// and its zero products, including propagation from nonfinite input lanes.
pub fn refracted_light_direction(light: [f32; 3]) -> [f32; 3] {
    let incident = light.map(|v| f32::from_bits(v.to_bits() ^ 0x8000_0000));
    let dot = (incident[0] * 0.0 + incident[1] * 0.0) + incident[2] * 1.0;
    let cosine = f32::from_bits(dot.to_bits() ^ 0x8000_0000);
    let eta = f32::from_bits(0x3f40_0c4b);
    let squared_eta = f32::from_bits(0x3f10_1271);
    let k = 1.0 - (1.0 - cosine * cosine) * squared_eta;
    // With the source's fixed up normal and eta<1, k is nonnegative or NaN.
    // The native COMISS/JA also takes the square-root path for unordered k.
    let t = cosine * eta - k.sqrt();
    [
        incident[0] * eta + t * 0.0,
        incident[1] * eta + t * 0.0,
        incident[2] * eta + t * 1.0,
    ]
}

#[derive(Clone, Copy, Debug)]
pub struct WaterDepthInputs {
    /// View+3a36 bit4 selects the alternate copy/alpha/coarse-only branch.
    pub alternate_path: bool,
    /// Result of 302d20, supplied by the actual ocean owner.
    pub ocean_active: bool,
    /// The current view environment's water/IsWaterVolume value.
    pub water_volume: bool,
    pub world_water: bool,
    pub model_water: bool,
    pub world_boats: bool,
    pub model_boats: bool,
    /// Native task+68. A nonempty world list alone does not imply its owner.
    pub world_renderer_present: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum WaterDepthStep {
    ClearWaterStencil,
    CopyOpaqueDepth,
    BoatDepth,
    BoatStencilWater,
    OceanDepth,
    PrepareWaterParameters,
    WorldWaterDepth,
    ModelWaterDepth,
    RestoreBoatDepth,
    PrepareAlphaDepth,
    BoatStencilReduced,
    BoatStencilMain,
    UnderwaterMask,
    PrepareCoarseDepth,
}

/// After any required source-depth decompression, preserve native dispatch
/// order without allocating a per-frame command vector. A step denotes a pass
/// invocation; it does not imply that a pass with empty geometry changes state.
pub fn water_depth_steps(input: WaterDepthInputs) -> impl Iterator<Item = WaterDepthStep> {
    use WaterDepthStep::*;
    let normal = !input.alternate_path;
    let water = input.world_water || input.model_water;
    let draw_water = normal && (input.ocean_active || water);
    let boats = input.world_boats || input.model_boats;
    [
        normal.then_some(ClearWaterStencil),
        Some(CopyOpaqueDepth),
        (draw_water && boats).then_some(BoatDepth),
        (draw_water && boats).then_some(BoatStencilWater),
        (draw_water && input.ocean_active).then_some(OceanDepth),
        (draw_water && water).then_some(PrepareWaterParameters),
        (draw_water && input.world_renderer_present && input.world_water)
            .then_some(WorldWaterDepth),
        (draw_water && input.model_water).then_some(ModelWaterDepth),
        (draw_water && boats).then_some(RestoreBoatDepth),
        Some(PrepareAlphaDepth),
        (normal && boats).then_some(BoatStencilReduced),
        (normal && boats).then_some(BoatStencilMain),
        (normal && (input.ocean_active || input.water_volume)).then_some(UnderwaterMask),
        Some(PrepareCoarseDepth),
    ]
    .into_iter()
    .flatten()
}

/// 303ae0's colour/foam admission. An enabled ocean with no visible patches
/// still prepares targets and invokes its colour draw; it does not draw foam.
#[derive(Clone, Copy, Debug)]
pub struct WaterColorInputs {
    /// Actual302d20 result, including global disable, owner and enable state.
    pub ocean_active: bool,
    pub ocean_patches: bool,
    pub world_water: bool,
    pub model_water: bool,
    pub world_renderer_present: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaterColorPlan {
    pub prepare_targets: bool,
    pub draw_foam: bool,
    pub draw_ocean: bool,
    pub draw_world: bool,
    pub draw_models: bool,
}

pub fn water_color_plan(input: WaterColorInputs) -> WaterColorPlan {
    WaterColorPlan {
        prepare_targets: input.ocean_active || input.world_water || input.model_water,
        draw_foam: (input.ocean_active && input.ocean_patches)
            || input.world_water
            || input.model_water,
        draw_ocean: input.ocean_active,
        draw_world: input.world_renderer_present && input.world_water,
        draw_models: input.model_water,
    }
}
