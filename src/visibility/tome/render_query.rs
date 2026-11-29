//! Camera render-query state and object visibility.
//!
//! This module owns the descriptor assembled once per render job and the
//! repeated AABB predicates that consume it. The low-level Tome decoding and
//! cell traversal remain in the parent module.

use super::*;

/// Query progress survives an error, unlike its deliberately discarded output.
/// This is diagnostic state only; it never changes traversal or acceptance.
#[derive(Debug, Default, Clone)]
pub struct OrdinaryQueryDiagnostics {
    /// Optional CPU timings: setup, global seed, record setup, objects, cell depth.
    pub cost_ns: [u128; 5],
    pub stage: &'static str,
    pub root_accepted: bool,
    pub global_nodes_visited: usize,
    pub link_target_records: usize,
    pub seeded_cells: Vec<[usize; 2]>,
    pub spatial_records_activated: usize,
    pub cells_processed: usize,
    pub object_passes: usize,
    pub accepted_objects: usize,
    pub accepted_cells: usize,
    pub distance_rejected_objects: usize,
    pub current_spatial_record: Option<usize>,
    pub current_object_cell: Option<usize>,
    pub active_planes: Vec<usize>,
    pub portal_rect: Option<[u8; 4]>,
}

/// Assemble the ordinary camera-point query for a direct single Tome. This
/// follows the global seed, selected spatial records, active local cells,
/// portal links, and deferred per-cell object pass. Collection/boundary links
/// and unsupported current-chain states return an error rather than yielding
/// an incomplete visibility result.
#[derive(Clone, Copy)]
pub struct OrdinaryDirectQueryInput<'a> {
    pub camera_point: [f32; 3],
    pub render_rows: [[f32; 4]; 4],
    pub cropped_rows: [[f32; 4]; 4],
    pub initial_tile_rect: [u8; 4],
    pub camera_imprecision: [f32; 3],
    pub object_imprecision: f32,
    pub minimum_area_metric: f32,
    /// Original `umbra_accurateOcclusionThreshold` value passed to the
    /// global point-tree walk. The installed game's default is 70.0.
    pub global_distance_threshold: f32,
    /// FUN_140351780's FOV/LOD scale, passed through the ordinary query's
    /// distance descriptor. Separate from the accurate-occlusion threshold.
    pub object_distance_scale: f32,
    pub winding_flip: bool,
    pub gate_states: Option<&'a [u32]>,
    pub output_capacity: usize,
}

///a81500 floors the configured accurate-occlusion threshold against the
///Tome's +0xc distance divided by min(radius,1). The local shadow query
///supplies MIN_POSITIVE radius, so this can overflow to infinity; retaining
///the ordinary camera's raw CVar changes its spatial-node traversal.
pub fn render_query_global_distance_threshold(
    bytes: &[u8],
    configured: f32,
    radius: f32,
) -> Result<f32, String> {
    let radius = if radius <= 0.0 { 1.0 } else { radius };
    let denominator = if !(radius <= 1.0) { 1.0 } else { radius };
    let floor = float(bytes, 0xc)? / denominator;
    Ok(if floor <= configured {
        configured
    } else {
        floor
    })
}

impl<'a> OrdinaryDirectQueryInput<'a> {
    /// FUN_140a77560/FUN_140a77c00: each worker retains the full projection
    /// for object metrics and portal rasterization, but crops its side planes
    /// and initial coverage to the assigned viewport tile.
    pub fn for_render_job(&self, job: u32, count: u32) -> Result<Self, String> {
        let tile = render_query_job_tile(job, count)?;
        Ok(Self {
            cropped_rows: crop_query_rows(self.render_rows, tile)?,
            initial_tile_rect: query_viewport_tile_bounds(tile),
            ..*self
        })
    }
}

#[derive(Debug, Clone)]
pub struct RenderQueryJobDiagnostics {
    pub job_index: u32,
    pub viewport: Option<[i32; 4]>,
    pub elapsed_ns: u128,
    pub progress: OrdinaryQueryDiagnostics,
    pub error: Option<String>,
}

/// Typed direct-Tome output descriptor. Derived planes/masks remain derived
/// from the copied rows rather than retaining the native object's padding.
/// `None` at the call site represents native `+0x598 == 0` (invalid state).
#[derive(Debug, Clone, PartialEq)]
pub struct RenderQueryState {
    pub render_rows: [[f32; 4]; 4],
    pub cropped_rows: [[f32; 4]; 4],
    pub camera_point: [f32; 3],
    pub camera_imprecision: [f32; 3],
    pub winding_flip: bool,
    pub viewport: [i32; 4],
    pub maximum_depth: f32,
    /// Native +0x5a0: 16x16 blocks of 4x4 floats, not row-major pixels.
    pub depth_grid: Option<Box<[f32; 4096]>>,
}

impl RenderQueryState {
    /// FUN_140a788c0 copies the requested descriptor and installs its inline
    /// grid at+0x590. FUN_140a82630 zeroes4096 floats before any traversal.
    /// This is output only: current cell-object tests still have no input grid.
    pub fn from_input(input: &OrdinaryDirectQueryInput<'_>, viewport: [i32; 4]) -> Self {
        Self {
            render_rows: input.render_rows,
            cropped_rows: input.cropped_rows,
            camera_point: input.camera_point,
            camera_imprecision: input.camera_imprecision,
            winding_flip: input.winding_flip,
            viewport,
            maximum_depth: 0.0,
            depth_grid: Some(Box::new([0.0; 4096])),
        }
    }
}

/// The spatial-instance caller does not consume the area; the descriptor
/// determines whether the native no-grid or depth-grid predicate is used.
pub fn render_query_aabb_visible_without_depth(
    state: Option<&RenderQueryState>,
    bounds: [[f32; 3]; 2],
) -> Result<bool, String> {
    render_query_aabb_without_depth(state, bounds, false).map(|(visible, _)| visible)
}

/// FUN_140a764c0 flag0 / FUN_140a79460. An invalid descriptor accepts
/// without touching the caller's area (None). A requested descriptor uses
/// its generated depth grid; descriptors without one keep the no-grid path.
pub fn render_query_aabb_visibility_without_depth(
    state: Option<&RenderQueryState>,
    bounds: [[f32; 3]; 2],
) -> Result<(bool, Option<f32>), String> {
    render_query_aabb_without_depth(state, bounds, true)
}

/// The original descriptor prepares bounds, planes and projection once before
/// its repeated FUN_140a764c0 calls. Immutable within one merged query/frame.
pub struct RenderAabbQuery<'a> {
    camera_imprecision: [f32; 3],
    planes: [[f32; 4]; 6],
    query_bounds: [[f32; 4]; 2],
    projection_columns: [[f32; 4]; 4],
    viewport: [i32; 4],
    depth_grid: Option<&'a [f32; 4096]>,
}

/// Compatibility name for existing no-grid callers. The descriptor, not
/// the name, determines which original FUN_140a79460 branch is used.
pub type NoDepthAabbQuery<'a> = RenderAabbQuery<'a>;

impl<'a> RenderAabbQuery<'a> {
    pub fn from_state(state: &'a RenderQueryState) -> Result<Self, String> {
        let (planes, query_bounds) = query_plane_geometry_from_rows(
            state.render_rows,
            state.cropped_rows,
            state.camera_imprecision,
        )?;
        Ok(Self {
            camera_imprecision: state.camera_imprecision,
            query_bounds,
            planes,
            // Native +0x40 is the transpose of full-view +0x00; job cropping
            // changes side planes, not this projection matrix.
            projection_columns: std::array::from_fn(|column| {
                std::array::from_fn(|row| state.render_rows[row][column])
            }),
            viewport: state.viewport,
            depth_grid: state.depth_grid.as_deref(),
        })
    }

    // Cell generation consumes only immutable descriptor math. Do not borrow
    // the output grid that the same worker is still building or clone16KiB.
    fn for_cell_depth(state: &RenderQueryState) -> Result<RenderAabbQuery<'static>, String> {
        let query = RenderAabbQuery::from_state(state)?;
        Ok(RenderAabbQuery {
            camera_imprecision: query.camera_imprecision,
            planes: query.planes,
            query_bounds: query.query_bounds,
            projection_columns: query.projection_columns,
            viewport: query.viewport,
            depth_grid: None,
        })
    }

    fn expanded_bounds(&self, bounds: [[f32; 3]; 2]) -> Result<[[f32; 4]; 2], String> {
        let expanded: [[f32; 4]; 2] = std::array::from_fn(|side| {
            std::array::from_fn(|axis| {
                if axis == 3 {
                    1.0
                } else if side == 0 {
                    bounds[side][axis] - self.camera_imprecision[axis]
                } else {
                    bounds[side][axis] + self.camera_imprecision[axis]
                }
            })
        });
        if expanded.iter().flatten().any(|value| !value.is_finite()) {
            return Err("nonfinite Tome spatial-query box or plane".into());
        }
        Ok(expanded)
    }

    pub fn visible(&self, bounds: [[f32; 3]; 2]) -> Result<bool, String> {
        if self.depth_grid.is_some() {
            return self.visibility_and_area(bounds).map(|(visible, _)| visible);
        }
        // No-grid descriptors keep the original fast predicate: unused area
        // cannot affect visibility, so no projection is needed here.
        self.bounds_in_frustum(bounds)
    }

    /// Read-only component of the same descriptor predicate, for opt-in
    /// diagnostics which distinguish frustum rejection from depth rejection.
    pub fn bounds_in_frustum(&self, bounds: [[f32; 3]; 2]) -> Result<bool, String> {
        query_bounds_accepts_aabb(
            self.query_bounds,
            self.expanded_bounds(bounds)?,
            &self.planes,
            &[0, 1, 2, 3, 4, 5],
        )
    }

    /// FUN_140a82710's cell-output branch, ending at 0x140a83f72.
    /// This is farthest Z/W, unlike the nearest-depth object predicate.
    /// Record-level planes are reduced against the padded cell before clipping.
    pub fn cell_depth_value(
        &self,
        bounds: [[f32; 4]; 2],
        record_active_planes: &[usize],
    ) -> Result<f32, String> {
        if bounds.iter().flatten().any(|value| !value.is_finite())
            || record_active_planes
                .iter()
                .any(|&index| index >= self.planes.len())
        {
            return Err("invalid Tome cell-depth query".into());
        }
        let active = active_query_plane_positions(&self.planes, bounds, record_active_planes)?;
        let clipped = if active.is_empty() {
            bounds
        } else {
            clip_box_to_active_query_planes(self.query_bounds, bounds, &self.planes, &active)?
        };
        let depth_row = self.projection_columns.map(|row| row[2]);
        let w_row = self.projection_columns.map(|row| row[3]);
        let corner: [f32; 4] = std::array::from_fn(|axis| {
            if depth_row[axis] > 0.0 {
                clipped[1][axis]
            } else {
                clipped[0][axis]
            }
        });
        let dot = |row: [f32; 4]| {
            ((row[1] * corner[1] + row[0] * corner[0]) + row[2] * corner[2]) + row[3] * corner[3]
        };
        let z = dot(depth_row);
        let mut depth = if z > 0.0 { z / dot(w_row) } else { 0.0 };
        if depth > 1.0 {
            depth = 1.0;
        }
        Ok(depth)
    }

    pub fn visibility_and_area(&self, bounds: [[f32; 3]; 2]) -> Result<(bool, f32), String> {
        let expanded = self.expanded_bounds(bounds)?;
        if let Some(grid) = self.depth_grid {
            query_aabb_visibility_with_depth(
                self.query_bounds,
                &self.planes,
                expanded,
                self.projection_columns,
                self.viewport,
                grid,
            )
        } else {
            query_aabb_visibility_without_depth(
                self.query_bounds,
                &self.planes,
                expanded,
                self.projection_columns,
            )
        }
    }
}

fn render_query_aabb_without_depth(
    state: Option<&RenderQueryState>,
    bounds: [[f32; 3]; 2],
    area_requested: bool,
) -> Result<(bool, Option<f32>), String> {
    let Some(state) = state else {
        return Ok((true, None));
    };
    let query = NoDepthAabbQuery::from_state(state)?;
    if area_requested {
        query
            .visibility_and_area(bounds)
            .map(|(visible, area)| (visible, Some(area)))
    } else {
        query.visible(bounds).map(|visible| (visible, None))
    }
}

/// Clip the expanded box exactly once for either FUN_140a79460 branch.
#[cfg(target_arch = "x86_64")]
fn clipped_query_aabb(
    query_bounds: [[f32; 4]; 2],
    planes: &[[f32; 4]],
    expanded: [[f32; 4]; 2],
    rows: [[f32; 4]; 4],
) -> Result<Option<[[f32; 4]; 2]>, String> {
    if query_bounds
        .iter()
        .flatten()
        .chain(expanded.iter().flatten())
        .chain(planes.iter().flatten())
        .chain(rows.iter().flatten())
        .any(|value| !value.is_finite())
    {
        return Err("invalid Tome projected query box input".into());
    }
    // An empty owner box (1c3890's 1e30/-1e30 sentinel: no authored bounds
    // and no live particles yet) fails the query-bounds overlap test of
    // FUN_140a71b90 like any box outside the query, so it is not visible.
    let all_planes = (0..planes.len()).collect::<Vec<_>>();
    if !query_bounds_accepts_aabb(query_bounds, expanded, planes, &all_planes)? {
        return Ok(None);
    }
    if (0..4).any(|axis| expanded[0][axis] > expanded[1][axis]) {
        return Err("inverted Tome projected query box overlaps the query bounds".into());
    }
    let active = active_query_planes(planes, expanded);
    let clipped = if active.is_empty() {
        expanded
    } else {
        clip_box_to_active_query_planes(query_bounds, expanded, planes, &active)?
    };
    Ok(Some(clipped))
}

/// Preserve native SSE reciprocal and extent-addition order. The no-grid
/// branch has W-crossing masks; the depth branch deliberately does not.
#[cfg(target_arch = "x86_64")]
pub(crate) fn project_clipped_query_aabb(
    clipped: [[f32; 4]; 2],
    rows: [[f32; 4]; 4],
    handle_w_crossing: bool,
) -> [f32; 4] {
    use std::arch::x86_64::*;
    // Keep the native operation order: z*row2 + row3, then y*row1,
    // then x*row0; the other corners add the three extent vectors.
    let corners = unsafe {
        let matrix = rows.map(|row| _mm_loadu_ps(row.as_ptr()));
        let extent: [f32; 3] = std::array::from_fn(|axis| clipped[1][axis] - clipped[0][axis]);
        let dx = _mm_mul_ps(_mm_set1_ps(extent[0]), matrix[0]);
        let dy = _mm_mul_ps(_mm_set1_ps(extent[1]), matrix[1]);
        let dz = _mm_mul_ps(_mm_set1_ps(extent[2]), matrix[2]);
        let base = _mm_add_ps(
            _mm_add_ps(
                _mm_add_ps(_mm_mul_ps(_mm_set1_ps(clipped[0][2]), matrix[2]), matrix[3]),
                _mm_mul_ps(_mm_set1_ps(clipped[0][1]), matrix[1]),
            ),
            _mm_mul_ps(_mm_set1_ps(clipped[0][0]), matrix[0]),
        );
        let x = _mm_add_ps(dx, base);
        let y = _mm_add_ps(base, dy);
        let xy = _mm_add_ps(x, dy);
        [
            base,
            x,
            xy,
            y,
            _mm_add_ps(dz, base),
            _mm_add_ps(dz, x),
            _mm_add_ps(dz, xy),
            _mm_add_ps(dz, y),
        ]
        .map(|corner| {
            let mut values = [0.0; 4];
            _mm_storeu_ps(values.as_mut_ptr(), corner);
            values
        })
    };
    let crossing = handle_w_crossing && corners.iter().any(|corner| corner[3] < 0.0);
    projected_corner_bounds(corners, crossing)
}

#[cfg(target_arch = "x86_64")]
pub(crate) fn projected_corner_bounds(corners: [[f32; 4]; 8], crossing: bool) -> [f32; 4] {
    use std::arch::x86_64::*;
    let minps = |a: f32, b: f32| if a < b { a } else { b };
    let maxps = |a: f32, b: f32| if a > b { a } else { b };
    let mut low = [f32::INFINITY; 2];
    let mut high = [f32::NEG_INFINITY; 2];
    for corner in corners {
        let w = corner[3];
        let denominator = if w == 0.0 { 1.0 } else { w };
        let reciprocal = unsafe { _mm_cvtss_f32(_mm_rcp_ps(_mm_set1_ps(denominator))) };
        for axis in 0..2 {
            let coordinate = corner[axis];
            let projected = coordinate * reciprocal;
            let (minimum, maximum) = if !crossing {
                (projected, projected)
            } else {
                // A corner behind W=0 can span [-1,1]. This is the
                // executable's mask branch, not generic edge clipping.
                let inside_low = -w < coordinate;
                let inside_high = coordinate < w;
                (
                    if inside_low {
                        if inside_high {
                            projected
                        } else {
                            1.0
                        }
                    } else {
                        -1.0
                    },
                    if inside_high {
                        if inside_low {
                            projected
                        } else {
                            -1.0
                        }
                    } else {
                        1.0
                    },
                )
            };
            low[axis] = minps(low[axis], minimum);
            high[axis] = maxps(high[axis], maximum);
        }
    }
    [low[0], low[1], high[0], high[1]]
}

/// FUN_140a79460's no-grid branch, including caller-visible projected area.
#[cfg(target_arch = "x86_64")]
pub fn query_aabb_visibility_without_depth(
    query_bounds: [[f32; 4]; 2],
    planes: &[[f32; 4]],
    expanded: [[f32; 4]; 2],
    rows: [[f32; 4]; 4],
) -> Result<(bool, f32), String> {
    let Some(clipped) = clipped_query_aabb(query_bounds, planes, expanded, rows)? else {
        return Ok((false, 0.0));
    };
    let rectangle = project_clipped_query_aabb(clipped, rows, true);
    Ok((true, projected_object_area_metric(rectangle)))
}

/// FUN_140a79460 +0x590 != 0: nearest-Z corner, near-plane acceptance,
/// native reciprocal projection and biased pixel rectangle, then 784c0.
/// This consumes Umbra query depth, not a substituted GPU Z-buffer.
#[cfg(target_arch = "x86_64")]
pub fn query_aabb_visibility_with_depth(
    query_bounds: [[f32; 4]; 2],
    planes: &[[f32; 4]],
    expanded: [[f32; 4]; 2],
    rows: [[f32; 4]; 4],
    viewport: [i32; 4],
    depths: &[f32; 4096],
) -> Result<(bool, f32), String> {
    let Some(clipped) = clipped_query_aabb(query_bounds, planes, expanded, rows)? else {
        return Ok((false, 0.0));
    };
    // Descriptor +0x340 marks strictly positive depth coefficients. Zero
    // (including -0) selects the upper bound, too: although it contributes
    // nothing to Z, that same corner's X/Y still contribute to clip W.
    let nearest: [f32; 4] =
        std::array::from_fn(|axis| clipped[usize::from(!(rows[axis][2] > 0.0))][axis]);
    let dot = |component: usize| {
        ((nearest[1] * rows[1][component] + nearest[0] * rows[0][component])
            + nearest[2] * rows[2][component])
            + nearest[3] * rows[3][component]
    };
    let z = dot(2);
    let threshold = if z > 0.0 { z / dot(3) } else { 0.0 };
    if threshold == 0.0 {
        return Ok((true, 1.0));
    }
    let rectangle = project_clipped_query_aabb(clipped, rows, false);
    let area = projected_object_area_metric(rectangle);
    // 141e68090/141e680a0: raw projection is converted before viewport
    // intersection; only the area, not these inputs, clamps to [-1,1].
    // CVTTPS2DQ at 140a79c57 returns INT_MIN for overflow/NaN;
    // Rust's saturating `as i32` is not equivalent at a W crossing.
    let pixel = unsafe {
        use std::arch::x86_64::*;
        let bias = [
            32.0,
            32.0,
            f32::from_bits(0x4203_ffff),
            f32::from_bits(0x4203_ffff),
        ];
        let scaled = _mm_add_ps(
            _mm_mul_ps(_mm_loadu_ps(rectangle.as_ptr()), _mm_set1_ps(32.0)),
            _mm_loadu_ps(bias.as_ptr()),
        );
        let mut pixel = [0; 4];
        _mm_storeu_si128(pixel.as_mut_ptr().cast(), _mm_cvttps_epi32(scaled));
        pixel
    };
    let visible = depth_grid_intersects_pixels(
        depths,
        [pixel[0].max(viewport[0]), pixel[1].max(viewport[1])],
        [pixel[2].min(viewport[2]), pixel[3].min(viewport[3])],
        threshold,
    )?;
    Ok((visible, area))
}

#[cfg(not(target_arch = "x86_64"))]
pub fn query_aabb_visibility_without_depth(
    _: [[f32; 4]; 2],
    _: &[[f32; 4]],
    _: [[f32; 4]; 2],
    _: [[f32; 4]; 4],
) -> Result<(bool, f32), String> {
    Err("original Tome projected box query requires x86_64 SSE".into())
}

#[cfg(not(target_arch = "x86_64"))]
pub fn query_aabb_visibility_with_depth(
    _: [[f32; 4]; 2],
    _: &[[f32; 4]],
    _: [[f32; 4]; 2],
    _: [[f32; 4]; 4],
    _: [i32; 4],
    _: &[f32; 4096],
) -> Result<(bool, f32), String> {
    Err("original Tome projected box query requires x86_64 SSE".into())
}

/// FUN_140377440 scales an inclusive renderer rectangle; FUN_140374b60
/// derives +0x7848/+0x784c from its resulting extents. Finite, positive
/// scale only; CRT exceptional-input handling remains unsupported.
pub fn scaled_render_viewport(rect: [i32; 4], scale: [f32; 2]) -> Result<[i32; 4], String> {
    let width = rect[2].checked_sub(rect[0]).and_then(|v| v.checked_add(1));
    let height = rect[3].checked_sub(rect[1]).and_then(|v| v.checked_add(1));
    let (Some(width), Some(height)) = (width, height) else {
        return Err("original render viewport extent overflow".into());
    };
    if width <= 0 || height <= 0 || scale.iter().any(|v| !v.is_finite() || *v <= 0.0) {
        return Err("invalid original render viewport or scale".into());
    }
    let rounded = |v: i32, scale: f32| -> Result<i32, String> {
        let value = (v as f32 * scale + 0.5).floor();
        if !value.is_finite() || value < i32::MIN as f32 || value >= 2147483648.0 {
            return Err("original scaled render viewport coordinate overflow".into());
        }
        Ok(value as i32)
    };
    let left = rounded(rect[0], scale[0])?;
    let top = rounded(rect[1], scale[1])?;
    let width = rounded(width, scale[0])?;
    let height = rounded(height, scale[1])?;
    let right = width.checked_sub(1).and_then(|v| left.checked_add(v));
    let bottom = height.checked_sub(1).and_then(|v| top.checked_add(v));
    match (right, bottom) {
        (Some(right), Some(bottom)) => Ok([left, top, right, bottom]),
        _ => Err("original scaled render viewport extent overflow".into()),
    }
}

pub fn render_viewport_dimensions(rect: [i32; 4]) -> Result<[i32; 2], String> {
    let width = rect[2].checked_sub(rect[0]).and_then(|v| v.checked_add(1));
    let height = rect[3].checked_sub(rect[1]).and_then(|v| v.checked_add(1));
    match (width, height) {
        (Some(width), Some(height)) if width > 0 && height > 0 => Ok([width, height]),
        _ => Err("invalid original render viewport dimensions".into()),
    }
}

/// FUN_14031bcc0 loads DAT_141ac8fec (64.0), then divides by the
/// caller's +0x7848/+0x784c viewport product before comparing the area.
/// These are caller-supplied dimensions, not an assumed physical-pixel scale.
pub fn minimum_light_projected_area_metric(width: i32, height: i32) -> Result<f32, String> {
    if width <= 0 || height <= 0 {
        return Err("invalid Tome light query viewport dimensions".into());
    }
    let pixels = width
        .checked_mul(height)
        .ok_or("Tome light query viewport product overflow")?;
    Ok(64.0 / pixels as f32)
}

/// FUN_140a71980 / FUN_140a6ff70 / FUN_140a78d70: ignore invalid sources,
/// deep-copy the first valid descriptor/grid, then union viewports and merge
/// only the incoming tile's depth blocks. Native MAXPS chooses its second
/// operand for equal or unordered lanes; f32::max would change NaN/zero bits.
pub fn merge_render_query_state(
    destination: &mut Option<RenderQueryState>,
    source: Option<&RenderQueryState>,
) -> Result<(), String> {
    let Some(source) = source else {
        return Ok(());
    };
    let Some(destination) = destination else {
        *destination = Some(source.clone());
        return Ok(());
    };
    let viewport = [
        destination.viewport[0].min(source.viewport[0]),
        destination.viewport[1].min(source.viewport[1]),
        destination.viewport[2].max(source.viewport[2]),
        destination.viewport[3].max(source.viewport[3]),
    ];
    let cropped_rows = crop_query_rows(destination.render_rows, viewport)?;
    if destination.depth_grid.is_some() && source.depth_grid.is_some() {
        let [left, top, right, bottom] = source.viewport;
        if left < 0
            || top < 0
            || right > 64
            || bottom > 64
            || left >= right
            || top >= bottom
            || left % 8 != 0
            || right % 8 != 0
            || top % 4 != 0
            || bottom % 4 != 0
        {
            return Err("unsupported Tome depth-merge tile alignment".into());
        }
    }
    destination.viewport = viewport;
    destination.cropped_rows = cropped_rows;
    // The scalar original comparison differs from MAXPS: an unordered
    // maximum leaves the destination unchanged, including its NaN payload.
    if destination.maximum_depth < source.maximum_depth {
        destination.maximum_depth = source.maximum_depth;
    }
    if let (Some(destination_grid), Some(source_grid)) =
        (&mut destination.depth_grid, &source.depth_grid)
    {
        let [left, top, right, bottom] = source.viewport;
        for block_y in top / 4..bottom / 4 {
            for block_x in left / 4..right / 4 {
                let first = (block_y * 16 + block_x) as usize * 16;
                for i in first..first + 16 {
                    let previous = destination_grid[i];
                    let incoming = source_grid[i];
                    destination_grid[i] = if previous > incoming {
                        previous
                    } else {
                        incoming
                    };
                }
            }
        }
    }
    Ok(())
}

pub struct RenderQueryJob {
    pub diagnostics: RenderQueryJobDiagnostics,
    pub state: Option<RenderQueryState>,
    pub result: Result<Option<VisibleObjectIndexOutput>, String>,
}

/// FUN_14037e1d0's supported ordinary, direct-Tome world-object/cell query.
/// Requested descriptors receive a depth grid; collection traversal and an
/// optional input grid remain unsupported. Failure exposes progress, not partial indices.
pub fn ordinary_direct_tome_render_job(
    tree: &SpatialTree,
    bytes: &[u8],
    data: &DirectTomeQueryData,
    input: &OrdinaryDirectQueryInput<'_>,
    job: u32,
    count: u32,
) -> RenderQueryJob {
    ordinary_direct_tome_render_job_inner(tree, bytes, Some(data), input, job, count)
}

pub fn ordinary_direct_tome_render_job_uncached(
    tree: &SpatialTree,
    bytes: &[u8],
    input: &OrdinaryDirectQueryInput<'_>,
    job: u32,
    count: u32,
) -> RenderQueryJob {
    ordinary_direct_tome_render_job_inner(tree, bytes, None, input, job, count)
}

fn ordinary_direct_tome_render_job_inner(
    tree: &SpatialTree,
    bytes: &[u8],
    data: Option<&DirectTomeQueryData>,
    input: &OrdinaryDirectQueryInput<'_>,
    job: u32,
    count: u32,
) -> RenderQueryJob {
    let started = std::time::Instant::now();
    let mut diagnostics = RenderQueryJobDiagnostics {
        job_index: job,
        viewport: None,
        elapsed_ns: 0,
        progress: OrdinaryQueryDiagnostics::default(),
        error: None,
    };
    let mut state = None;
    let result = input.for_render_job(job, count).and_then(|job_input| {
        let viewport = render_query_job_tile(job, count)?;
        diagnostics.viewport = Some(viewport);
        state = Some(RenderQueryState::from_input(&job_input, viewport));
        ordinary_direct_tome_visible_objects_inner(
            tree,
            bytes,
            &job_input,
            data,
            &mut diagnostics.progress,
            state.as_mut(),
        )
    });
    diagnostics.elapsed_ns = started.elapsed().as_nanos();
    diagnostics.error = result.as_ref().err().cloned();
    RenderQueryJob {
        diagnostics,
        state,
        result,
    }
}

/// FUN_14037ef90 appends per-job world-index lists in job-index order through
/// FUN_1407db560, which grows the destination for the combined count. The
/// 0x10000 query capacity is per worker, not a cap on this merged list. Do not
/// deduplicate across jobs: the original bitset is local to each query, and
/// texture demand consumes their aligned full-view projected-area metrics.
#[derive(Debug, Default, Clone)]
pub struct RenderQueryObjectOutput {
    indices: Vec<u32>,
    area_metrics: Vec<Option<f32>>,
    cell_indices: Vec<u32>,
    pub state: Option<RenderQueryState>,
}

impl RenderQueryObjectOutput {
    pub fn indices(&self) -> &[u32] {
        &self.indices
    }
    pub fn area_metrics(&self) -> &[Option<f32>] {
        &self.area_metrics
    }
    pub fn cell_indices(&self) -> &[u32] {
        &self.cell_indices
    }
}

pub fn merge_render_query_outputs(
    jobs: &[RenderQueryJob],
) -> Result<Option<RenderQueryObjectOutput>, String> {
    let mut output = None;
    let mut state = None;
    for (expected, job) in jobs.iter().enumerate() {
        if job.diagnostics.job_index as usize != expected {
            return Err("Tome render-query jobs are not in dispatch order".into());
        }
        // FUN_14037ef90 merges every initialized worker descriptor, even
        // when that worker's object/cell lists were cleared after an error.
        merge_render_query_state(&mut state, job.state.as_ref())?;
        match &job.result {
            Err(_) => {
                // FUN_140166830 returns; after 0x14037e9cb the failed worker's
                // lists are cleared, while successful siblings still merge.
                output.get_or_insert_with(RenderQueryObjectOutput::default);
            }
            Ok(None) => {}
            Ok(Some(job_output)) => {
                let output = output.get_or_insert_with(RenderQueryObjectOutput::default);
                output.indices.extend_from_slice(job_output.indices());
                output
                    .area_metrics
                    .extend_from_slice(job_output.area_metrics());
                if let Some(cells) = job_output.cell_output() {
                    // Native lists concatenate in dispatch order. Duplicate
                    // cells across jobs remain until the later mask builder.
                    output.cell_indices.extend_from_slice(cells.indices());
                }
            }
        }
    }
    if output.is_none() && state.is_some() {
        output = Some(RenderQueryObjectOutput::default());
    }
    if let Some(output) = &mut output {
        output.state = state;
    }
    Ok(output)
}

/// Default registered by the installed game for `umbra_accurateOcclusionThreshold`.
pub const DEFAULT_GLOBAL_DISTANCE_THRESHOLD: f32 = 70.0;

pub fn ordinary_direct_tome_visible_objects(
    tree: &SpatialTree,
    bytes: &[u8],
    input: &OrdinaryDirectQueryInput<'_>,
) -> Result<Option<VisibleObjectIndexOutput>, String> {
    ordinary_direct_tome_visible_objects_with_diagnostics(
        tree,
        bytes,
        input,
        &mut OrdinaryQueryDiagnostics::default(),
    )
}

pub fn ordinary_direct_tome_visible_objects_with_diagnostics(
    tree: &SpatialTree,
    bytes: &[u8],
    input: &OrdinaryDirectQueryInput<'_>,
    diagnostics: &mut OrdinaryQueryDiagnostics,
) -> Result<Option<VisibleObjectIndexOutput>, String> {
    ordinary_direct_tome_visible_objects_inner(tree, bytes, input, None, diagnostics, None)
}

pub fn ordinary_direct_tome_visible_objects_cached_with_diagnostics(
    tree: &SpatialTree,
    bytes: &[u8],
    data: &DirectTomeQueryData,
    input: &OrdinaryDirectQueryInput<'_>,
    diagnostics: &mut OrdinaryQueryDiagnostics,
) -> Result<Option<VisibleObjectIndexOutput>, String> {
    ordinary_direct_tome_visible_objects_inner(tree, bytes, input, Some(data), diagnostics, None)
}

fn ordinary_direct_tome_visible_objects_inner(
    tree: &SpatialTree,
    bytes: &[u8],
    input: &OrdinaryDirectQueryInput<'_>,
    data: Option<&DirectTomeQueryData>,
    diagnostics: &mut OrdinaryQueryDiagnostics,
    mut output_state: Option<&mut RenderQueryState>,
) -> Result<Option<VisibleObjectIndexOutput>, String> {
    *diagnostics = OrdinaryQueryDiagnostics::default();
    diagnostics.stage = "setup";
    //a77560 normalizes the first depth plane before either the global
    //selection or cell-object clipping. Keep the same prepared planes used
    //by the descriptor; unnormalized arithmetic changes near-plane edges.
    let (planes, object_query_bounds) = query_plane_geometry_from_rows(
        input.render_rows,
        input.cropped_rows,
        input.camera_imprecision,
    )?;
    let stored_matrix = stored_query_matrix_from_render_rows(input.render_rows);
    let portal_projection = PortalQueryProjection::new(stored_matrix, input.winding_flip);
    let initial_mask = PortalTileMask::full(input.initial_tile_rect)?;
    let depth_query = output_state
        .as_deref()
        .filter(|state| state.depth_grid.is_some())
        .map(RenderAabbQuery::for_cell_depth)
        .transpose()?;
    let mut exterior_mask = if depth_query.is_some() {
        Some(PortalTileMask::new(input.initial_tile_rect)?)
    } else {
        None
    };
    let parsed_rows;
    let rows = if let Some(data) = data {
        &data.slot_rows
    } else {
        parsed_rows = SpatialCellSlotRows::parse(bytes)?;
        &parsed_rows
    };
    let mut worklists = SpatialCellWorklists::new_for_query();
    let mut pool = CellWorkNodePool::new_for_query()?;
    let mut coverage = VisitedCellCoverage::default();
    diagnostics.stage = "global_seed";
    let Some(mut global) = tree.seed_ordinary_camera_global_query(
        bytes,
        data,
        input.camera_point,
        &planes,
        input.camera_imprecision,
        render_query_global_distance_threshold(
            bytes,
            input.global_distance_threshold,
            input.object_distance_scale,
        )?,
        &mut worklists,
        &mut pool,
        &mut coverage,
        &initial_mask,
    )?
    else {
        diagnostics.stage = "outside_tome_root";
        return Err("Tome query input outside root bounds (error 5)".into());
    };
    diagnostics.root_accepted = true;
    diagnostics.global_nodes_visited = global.nodes_visited;
    diagnostics.link_target_records = global
        .link_target_mask
        .iter()
        .map(|word| word.count_ones() as usize)
        .sum();
    diagnostics.seeded_cells = global
        .seeded_records
        .iter()
        .map(|seed| [seed.spatial_node_index, seed.selection.cell_index])
        .collect();
    diagnostics.stage = "spatial_activation";
    let mut active_tree_nodes = global.link_target_mask.clone();
    let mut mapper = SpatialCellSlotMapper::default();
    let object_count = match data {
        Some(data) => data.object_count,
        None => word(bytes, 0x40)? as usize,
    };
    let mut output = VisibleObjectIndexOutput::new(object_count, input.output_capacity);
    let cell_count = match data {
        Some(data) => data.cell_count,
        None => word(bytes, 0x7c)? as usize,
    };
    output.cells = Some(VisibleCellIndexOutput::new(
        cell_count,
        VISIBLE_CELL_OUTPUT_CAPACITY,
    ));
    while let Some(activation) = global.activate_next_spatial_record(
        tree,
        input.camera_point,
        &mut active_tree_nodes,
        &mut worklists,
    )? {
        if activation.activated_cells == 0 {
            continue;
        }
        diagnostics.spatial_records_activated += 1;
        diagnostics.current_spatial_record = Some(activation.spatial_node_index);
        diagnostics.stage = "record_setup";
        worklists.bind_active_cells_to_spatial_record(
            activation.spatial_node_index,
            &mut pool,
            &mut coverage,
        )?;
        let record_offset = tree
            .record_offset(activation.spatial_node_index)
            .filter(|&offset| offset != 0)
            .ok_or("active Tome spatial node has no record")?;
        let parsed_cells;
        let cells = if let Some(data) = data {
            data.cells(activation.spatial_node_index)?
        } else {
            parsed_cells = CellTree::parse(bytes, record_offset)?;
            &parsed_cells
        };
        let setup = setup_spatial_record_query(
            bytes,
            record_offset,
            input.camera_point,
            input.camera_imprecision,
            &planes,
        )?;
        diagnostics.active_planes.clone_from(&setup.active_planes);
        let record_padding = float(bytes, record_offset as usize + 0x30)?;
        diagnostics.stage = "cell_traversal";
        let direction = LinkQueryDirection::Volume {
            center: setup.link_center,
            tolerance: setup.link_tolerance,
        };
        let mut process_recycled = |item: CellWorkItem,
                                    owner: TraversalCellId,
                                    state: &VisitedCellCoverage|
         -> Result<(), String> {
            if owner.spatial_index != activation.spatial_node_index {
                return Err("recycled Tome node belongs to another spatial record".into());
            }
            let portal = state
                .coverage(owner)
                .ok_or("recycled Tome node has no portal coverage")?;
            diagnostics.stage = "object_pass";
            diagnostics.current_object_cell = Some(item.cell_index as usize);
            diagnostics.portal_rect = Some(portal.rect);
            diagnostics.object_passes += 1;
            let query = CellObjectVisibilityQuery {
                //a82710 reads descriptor+530/+540, the finite frustum box.
                //The spatial-record box selects active planes only.
                record_query_bounds: object_query_bounds,
                query_planes: &planes,
                active_planes: &setup.active_planes,
                projection_rows: stored_matrix,
                camera_translation_imprecision: input.object_imprecision,
                object_distance_point: input.camera_point,
                object_distance_scale_squared: [if input.object_distance_scale <= 0.0 {
                    1.0
                } else {
                    input.object_distance_scale * input.object_distance_scale
                }; 4],
                minimum_area_metric: input.minimum_area_metric,
                viewport_tile_bounds: portal.rect,
                portal,
                depth_grid: None,
                //a81500 initializes+1c84 to0; a85090 only derives a
                //perspective near offset when query flags bit1 is set.
                //The ordinary37e1d0/a73820 caller passes flags0.
                point_occlusion_near_offset: Some(0.0),
                objects: data.and_then(|data| data.objects.as_ref()),
            };
            let result = cells.append_visible_object_candidates(
                bytes,
                item.cell_index as usize,
                &query,
                &mut output,
            );
            let result = result.and_then(|()| {
                let result = (|| {
                    // 140a82710 emits cell depth after objects, before cells.
                    if let (Some(depth_query), Some(state)) =
                        (depth_query.as_ref(), output_state.as_deref_mut())
                    {
                        let bounds = cells.cell_depth_bounds(
                            bytes,
                            item.cell_index as usize,
                            record_padding,
                            input.camera_imprecision,
                        )?;
                        let value = depth_query.cell_depth_value(bounds, &setup.active_planes)?;
                        if let Some(grid) = state.depth_grid.as_deref_mut() {
                            state.maximum_depth = rasterize_depth_mask(
                                grid,
                                portal.rect,
                                &portal.bits,
                                value,
                                state.maximum_depth,
                            )?;
                        }
                    }
                    cells.append_visible_cell_indices(
                        bytes,
                        item.cell_index as usize,
                        None,
                        output.cells.as_mut(),
                    )
                })();
                result
            });
            diagnostics.accepted_cells = output
                .cells
                .as_ref()
                .map_or(0, VisibleCellIndexOutput::count);
            diagnostics.accepted_objects = output.count();
            diagnostics.distance_rejected_objects = output.distance_rejected_objects;
            result.map_err(|error| {
                format!(
                    "spatial {} cell {} object pass: {error}",
                    owner.spatial_index, item.cell_index
                )
            })?;
            diagnostics.stage = "cell_traversal";
            Ok(())
        };
        let mut cells_processed = 0;
        let record_result = (|| -> Result<(), String> {
            while process_next_active_direct_cell(
                cells,
                bytes,
                record_offset,
                activation.spatial_node_index,
                direction,
                &active_tree_nodes,
                input.gate_states,
                input.camera_point,
                None,
                &portal_projection,
                &setup.active_planes,
                rows,
                &mut mapper,
                &mut global.branch_states,
                &mut worklists,
                &mut pool,
                &mut coverage,
                exterior_mask.as_mut(),
                &mut process_recycled,
            )
            .map_err(|error| {
                format!(
                    "spatial {} direct pass: {error}",
                    activation.spatial_node_index
                )
            })?
            .is_some()
            {
                cells_processed += 1;
            }
            pool.flush_recycled(
                worklists.cell_states_mut(),
                &mut coverage,
                &mut process_recycled,
            )?;
            Ok(())
        })();
        diagnostics.cells_processed += cells_processed;
        record_result?;
        diagnostics.stage = "spatial_activation";
    }
    if let (Some(mask), Some(state)) = (exterior_mask.as_ref(), output_state.as_deref_mut()) {
        if let Some(grid) = state.depth_grid.as_deref_mut() {
            // 140a85bd0 flushes every delayed cell before the exterior mask.
            // Ordinary world jobs have no input grid to min-clamp against.
            if mask.bits.iter().any(|&word| word != 0) {
                state.maximum_depth =
                    rasterize_depth_mask(grid, mask.rect, &mask.bits, 1.0, state.maximum_depth)?;
            }
        }
    }
    diagnostics.stage = "complete";
    diagnostics.accepted_objects = output.count();
    diagnostics.distance_rejected_objects = output.distance_rejected_objects;
    Ok(Some(output))
}
