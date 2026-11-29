//! 310670's viewport-derived shader constants, called by 2bc610.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewportParameters {
    pub position_to_view_texture: [f32; 4],
    pub viewport: [f32; 4],
}

pub fn parameters(
    origin: [i32; 2],
    coordinate_extent: [i32; 2],
    viewport_extent: [i32; 2],
) -> ViewportParameters {
    let [x, y] = origin.map(|v| v as f32);
    let [width, height] = coordinate_extent.map(|v| v as f32);
    ViewportParameters {
        position_to_view_texture: [x / width, y / height, 1.0 / width, 1.0 / height],
        viewport: [x, y, viewport_extent[0] as f32, viewport_extent[1] as f32],
    }
}

