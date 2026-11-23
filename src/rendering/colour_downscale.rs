//! Colour-buffer downscaling selected by 34f840, separate from luminance and
//! gathered depth reduction. Discriminants are PostFX_Downscale's TYPE values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum DownscaleMode {
    AverageArgb = 0,
    MinimumArgb = 1,
    MaximumArgb = 2,
    MinimumRg = 3,
    AverageRgb = 4,
    AverageClear = 5,
    AverageRgbClamp = 6,
}
impl DownscaleMode {
    pub fn from_selector(selector: u8, paired_minimum: bool) -> Option<Self> {
        if paired_minimum {
            return Some(Self::MinimumRg);
        }
        Some(match selector {
            0 => Self::MinimumArgb,
            1 => Self::MaximumArgb,
            2 => Self::AverageArgb,
            3 => Self::AverageRgb,
            4 => Self::AverageClear,
            5 => Self::AverageRgbClamp,
            _ => return None,
        })
    }
}
#[derive(Clone, Copy, Debug)]
pub struct DownscaleInputs {
    pub texel_size: [f32; 4],
    pub colour: [f32; 4],
}
impl DownscaleInputs {
    /// DAT1422fd9f0 supplies (1,1), rather than a half-texel offset.
    pub fn new(source_extent: [u32; 2], colour: [f32; 3]) -> Result<Self, String> {
        if source_extent.contains(&0) {
            return Err("colour downscale requires a nonempty source".into());
        }
        Ok(Self {
            texel_size: [
                1.0 / source_extent[0] as f32,
                1.0 / source_extent[1] as f32,
                0.0,
                0.0,
            ],
            colour: [
                colour[0],
                colour[1],
                colour[2],
                colour[0] * colour[0] + colour[1] * colour[1] + colour[2] * colour[2],
            ],
        })
    }
}
