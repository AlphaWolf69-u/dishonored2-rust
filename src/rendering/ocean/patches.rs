use super::OceanPatch;

/// Inputs to 140301ca0. Positions are in game coordinates; projection scales
/// are view+7390/+73a4 and pixel area is the fourth (XMM3) argument.
#[derive(Clone, Copy, Debug)]
pub struct OceanPatchView {
    pub eye: [f32; 3],
    pub surface_height: f32,
    pub grid_size: i32,
    pub projection_scale: [f32; 2],
    pub pixel_area: f32,
}

/// Shared bounds in 140301320/1403013e0. The horizontal displacement extent
/// is global 1432ef64c; both visibility paths use a quarter of that value.
pub fn ocean_patch_bounds(
    patch: OceanPatch,
    surface_height: f32,
    height_extent: f32,
    displacement_extent: f32,
) -> [[f32; 3]; 2] {
    let padding = displacement_extent * 0.25;
    [
        [
            patch.origin[0] - padding,
            patch.origin[1] - padding,
            (surface_height - height_extent) - 0.0,
        ],
        [
            (patch.size + patch.origin[0]) + padding,
            (patch.size + patch.origin[1]) + padding,
            (height_extent + surface_height) + 0.0,
        ],
    ]
}

/// Frustum branch of 140301320 through the existing 109df0/10a0d0 clip test.
/// Supply the game's clip matrix for game-space bounds, without axis conversion.
pub fn ocean_patch_visible(
    bounds: [[f32; 3]; 2],
    camera_clip: &crate::render_shadow::ShadowMatrix,
) -> bool {
    let mut clip = [0.; 16];
    clip.copy_from_slice(camera_clip.as_flattened());
    !crate::render_model::transformed_aabb_clip_cull(&clip, bounds[0], bounds[1]).culled
}

/// 302d50's two patch visibility paths. ARK_RENDERPASS_CULL_OCEAN's second
/// flag byte (renderer+5fa360, set by 351780 when the scene has a Tome world
/// at +0x2050 and umbra_skipOcclusion is 0) selects 1403007e0, whose
/// 1403013e0 tests only the ordinary query descriptor (DAT_1432fc640[1])
/// through FUN_140a764c0 flag0; otherwise 140300af0 tests the view frustum.
pub enum OceanPatchCulling<'a> {
    Frustum(&'a crate::render_shadow::ShadowMatrix),
    /// An invalid descriptor (+0x598 == 0) accepts every box.
    Query(Option<&'a crate::tome::RenderAabbQuery<'a>>),
}

impl OceanPatchCulling<'_> {
    pub fn visible(&self, bounds: [[f32; 3]; 2]) -> Result<bool, String> {
        match self {
            Self::Frustum(clip) => Ok(ocean_patch_visible(bounds, clip)),
            Self::Query(None) => Ok(true),
            Self::Query(Some(query)) => query.visible(bounds),
        }
    }
}

pub fn ocean_projected_cell_area(patch: OceanPatch, view: OceanPatchView) -> f32 {
    let samples = [
        [0, 0],
        [0, 0x3f800000],
        [0x3f800000, 0],
        [0x3f800000, 0x3f800000],
        [0x3f000000, 0x3eaa7efa],
        [0x3e800000, 0x3f2ac083],
        [0x3f400000, 0x3de353f8],
        [0x3e000000, 0x3ee353f8],
        [0x3f200000, 0x3f472b02],
        [0x3ec00000, 0x3e6353f8],
        [0x3f600000, 0x3f0e5604],
        [0x3d800000, 0x3f639581],
        [0x3f100000, 0x3d178d50],
        [0x3ea00000, 0x3ebd70a4],
        [0x3f500000, 0x3f343958],
        [0x3e400000, 0x3e178d50],
    ];
    let height = view.surface_height - view.eye[2];
    let height_squared = height * height;
    let cell = patch.size / view.grid_size as f32;
    let numerator = cell * cell * view.projection_scale[0] * view.projection_scale[1];
    let mut maximum = 0.0_f32;
    for [x, y] in samples {
        let dy = (patch.size * f32::from_bits(y) + patch.origin[1]) - view.eye[1];
        let dx = (patch.size * f32::from_bits(x) + patch.origin[0]) - view.eye[0];
        // Preserve SQRTSS followed by squaring: cancelling them changes rounding.
        let distance = (dy * dy + dx * dx + height_squared).sqrt();
        let area = numerator / (distance * distance);
        if area > maximum {
            maximum = area;
        }
    }
    maximum * view.pixel_area * 0.25
}

/// Shared recursion in 140300af0/1403007e0. The caller supplies the actual
/// frustum/visibility-query predicate, including its environment disable flag.
/// Nodes are appended after their children; an entirely culled branch emits none.
pub fn build_ocean_patches(
    output: &mut Vec<OceanPatch>,
    root: OceanPatch,
    minimum_size: f32,
    split_area: f32,
    mut visible: impl FnMut(OceanPatch) -> bool,
    mut projected_area: impl FnMut(OceanPatch) -> f32,
) -> Result<Option<usize>, String> {
    if !root.size.is_finite()
        || root.size <= 0.0
        || !minimum_size.is_finite()
        || minimum_size <= 0.0
    {
        return Err("ocean quadtree requires finite positive patch sizes".into());
    }
    fn append(
        output: &mut Vec<OceanPatch>,
        mut patch: OceanPatch,
        minimum: f32,
        threshold: f32,
        visible: &mut impl FnMut(OceanPatch) -> bool,
        area: &mut impl FnMut(OceanPatch) -> f32,
    ) -> Result<Option<usize>, String> {
        if !visible(patch) {
            return Ok(None);
        }
        if area(patch) > threshold && patch.size > minimum {
            let half = patch.size * 0.5;
            let [x, y] = patch.origin;
            for (index, origin) in [
                [x, y],
                [half + x, y + 0.0],
                [half + x, half + y],
                [x + 0.0, half + y],
            ]
            .into_iter()
            .enumerate()
            {
                let child = OceanPatch {
                    origin,
                    size: half,
                    lod: 0,
                    children: [-1; 4],
                };
                patch.children[index] =
                    match append(output, child, minimum, threshold, visible, area)? {
                        Some(index) => {
                            i32::try_from(index).map_err(|_| "ocean patch index overflow")?
                        }
                        None => -1,
                    };
            }
            if patch.children == [-1; 4] {
                return Ok(None);
            }
        }
        // The source computes a candidate LOD in a dead loop, but never stores
        // it into the emitted record. Preserve the input LOD; children start at 0.
        let index = output.len();
        output.push(patch);
        Ok(Some(index))
    }
    append(
        output,
        root,
        minimum_size,
        split_area,
        &mut visible,
        &mut projected_area,
    )
}
