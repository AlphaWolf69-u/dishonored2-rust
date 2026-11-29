//! 374e40's per-view matrix history. Rendering supplies its actual frame marker;
//! repeated publications in that frame must not retire the preceding frame.
use super::render_shadow::{light_view, multiply_rows, ShadowMatrix};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewMatrices {
    pub position: [f32; 3],
    pub projection: ShadowMatrix,
    pub view: ShadowMatrix,
    pub view_projection: ShadowMatrix,
}
impl Default for ViewMatrices {
    fn default() -> Self {
        let identity = bevy_math::Mat4::IDENTITY.to_cols_array_2d();
        Self {
            position: [0.0; 3],
            projection: identity,
            view: identity,
            view_projection: identity,
        }
    }
}
impl ViewMatrices {
    /// Basis is the game's forward/left/up, not the host camera's XYZ axes.
    pub fn from_camera(position: [f32; 3], basis: [[f32; 3]; 3], projection: ShadowMatrix) -> Self {
        let view = light_view(position, basis);
        Self {
            position,
            projection,
            view,
            view_projection: multiply_rows(projection, view),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewMatrixFrame {
    pub frame: u32,
    pub current: ViewMatrices,
    pub previous: ViewMatrices,
}

pub struct ViewMatrixHistory {
    current: ViewMatrices,
    previous: ViewMatrices,
    last_frame: u32,
    reset: bool,
}
impl Default for ViewMatrixHistory {
    fn default() -> Self {
        Self {
            current: ViewMatrices::default(),
            previous: ViewMatrices::default(),
            last_frame: u32::MAX,
            reset: true,
        }
    }
}
impl ViewMatrixHistory {
    /// Original view+bcfc flag. Reset is consumed by the next update, including
    /// an update that repeats the current frame marker.
    pub fn request_reset(&mut self) {
        self.reset = true;
    }
    pub fn update(&mut self, frame: u32, current: ViewMatrices) -> ViewMatrixFrame {
        if self.last_frame != frame {
            self.previous = self.current;
            self.last_frame = frame;
        }
        self.current = current;
        if self.reset {
            self.previous = self.current;
            self.reset = false;
        }
        ViewMatrixFrame {
            frame,
            current: self.current,
            previous: self.previous,
        }
    }
}

