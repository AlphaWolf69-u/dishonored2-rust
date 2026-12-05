//! Original-backed candidate classification and caster-mask selection.
//!
//! `ShadowCasterTome` is built once from the immutable level Tome. Each frame,
//! `ShadowCasterSelectionScratch::select` consumes the deduplicated indices
//! from the ordinary tiled visibility query and caller-supplied receiver,
//! caster-flag, and parent-suppression state. It deliberately does not invent
//! the native receiver initializer or decode unverified instance flag bits.

use std::ops::Range;

use super::{
    active_query_planes_into, append_object_ids_for_index, classify_receiver_bounds, float,
    object_bounds, object_count, object_distance_bounds, object_distance_rejection_mask,
    query_bounds_accepts_aabb, recorded_bounds, word, ReceiverBoundsClass,
    VisibleObjectIndexOutput,
};

/// Typed ownership of the fields FUN_140a71f80 modifies in its opaque owner.
/// The mask is persistent caller-owned storage; this function does not clear it.
pub struct ReceiverDepthProjection {
    pub receiver_rows: [[f32; 4]; 4],
    pub transposed_rows: [[f32; 4]; 4],
    pub mask: Box<[u16; 128 * 128]>,
}

/// FUN_140a71f80: build four receiver-space depth segments per coarse tile.
pub fn fill_receiver_depth_projection(
    state: &mut ReceiverDepthProjection,
    depths: &[f32; 4096],
    camera_inverse_rows: [[f32; 4]; 4],
    receiver_rows: [[f32; 4]; 4],
    cutoff: f32,
) {
    state.receiver_rows = receiver_rows;
    state.transposed_rows =
        std::array::from_fn(|row| std::array::from_fn(|column| receiver_rows[column][row]));
    let unproject = |point: [f32; 3]| -> [f32; 3] {
        let row = camera_inverse_rows[3];
        let denominator = ((point[0] * row[0] + point[1] * row[1]) + point[2] * row[2]) + row[3];
        let reciprocal = 1.0f64 / f64::from(denominator);
        std::array::from_fn(|axis| {
            let row = camera_inverse_rows[axis];
            let numerator = ((point[0] * row[0] + point[1] * row[1]) + point[2] * row[2]) + row[3];
            (f64::from(numerator) * reciprocal) as f32
        })
    };
    let transform = |point: [f32; 3]| -> [f32; 3] {
        std::array::from_fn(|axis| {
            let row = receiver_rows[axis];
            ((point[0] * row[0] + point[1] * row[1]) + point[2] * row[2]) + row[3]
        })
    };
    let coarse = coarse_receiver_depth(depths);
    let mut near = unproject([-1.0, -1.0, 0.0]);
    let right = unproject([1.0, -1.0, 0.0]);
    let up = unproject([-1.0, 1.0, 0.0]);
    let dx: [f32; 3] = std::array::from_fn(|axis| (right[axis] - near[axis]) * (1.0 / 16.0));
    let dy: [f32; 3] = std::array::from_fn(|axis| (up[axis] - near[axis]) * (1.0 / 16.0));
    for y in 0..16 {
        let next_row: [f32; 3] = std::array::from_fn(|axis| near[axis] + dy[axis]);
        let v = (y as f32 * 0.125 + 0.0625) - 1.0;
        for x in 0..16 {
            let next_x: [f32; 3] = std::array::from_fn(|axis| near[axis] + dx[axis]);
            let depth = if coarse[y * 16 + x] < cutoff {
                coarse[y * 16 + x]
            } else {
                cutoff
            };
            if depth != 0.0 {
                let near_corners = [
                    near,
                    std::array::from_fn(|axis| near[axis] + dy[axis]),
                    std::array::from_fn(|axis| next_x[axis] + dy[axis]),
                    next_x,
                ];
                let u = (x as f32 * 0.125 + 0.0625) - 1.0;
                let far_corners = [
                    unproject([u - 0.0625, v - 0.0625, depth]),
                    unproject([u - 0.0625, v + 0.0625, depth]),
                    unproject([u + 0.0625, v + 0.0625, depth]),
                    unproject([u + 0.0625, v - 0.0625, depth]),
                ];
                let rays: [[f32; 3]; 4] = std::array::from_fn(|corner| {
                    std::array::from_fn(|axis| {
                        far_corners[corner][axis] - near_corners[corner][axis]
                    })
                });
                for segment in 0..4 {
                    let mut minimum = [f32::MAX; 3];
                    let mut maximum = [-f32::MAX; 3];
                    for corner in 0..4 {
                        for fraction in [segment as f32 * 0.25, (segment as f32 + 1.0) * 0.25] {
                            let point = transform(std::array::from_fn(|axis| {
                                rays[corner][axis] * fraction + near_corners[corner][axis]
                            }));
                            for axis in 0..3 {
                                minimum[axis] = if minimum[axis] < point[axis] {
                                    minimum[axis]
                                } else {
                                    point[axis]
                                };
                                maximum[axis] = if point[axis] < maximum[axis] {
                                    maximum[axis]
                                } else {
                                    point[axis]
                                };
                            }
                        }
                    }
                    rasterize_receiver_depth_mask(&mut state.mask, minimum, maximum);
                }
            }
            near = next_x;
        }
        near = next_row;
    }
}

/// FUN_140a70200: max-rasterize a receiver-space AABB into the 128x128
/// U16 depth mask. The native AL return reports whether a rectangle was covered.
pub fn rasterize_receiver_depth_mask(
    mask: &mut [u16; 128 * 128],
    minimum: [f32; 3],
    maximum: [f32; 3],
) -> bool {
    // Use the native CVTTSS2SI integer-indefinite behavior, not a saturating cast.
    let cvtt = |value: f32| unsafe {
        core::arch::x86_64::_mm_cvttss_si32(core::arch::x86_64::_mm_set_ss(value))
    };
    let x0 = cvtt(((minimum[0] + 1.0) * 0.5) * 128.0).max(0);
    let y0 = cvtt(((minimum[1] + 1.0) * 0.5) * 128.0).max(0);
    let x1 = 1i32
        .wrapping_sub(cvtt(((maximum[0] + 1.0) * -0.5) * 128.0))
        .min(128);
    let y1 = 1i32
        .wrapping_sub(cvtt(((maximum[1] + 1.0) * -0.5) * 128.0))
        .min(128);
    // COMISS zero,Z / JA rejects strictly negative Z, but admits unordered Z.
    if x0 >= x1 || y0 >= y1 || maximum[2] < 0.0 {
        return false;
    }
    let depth = 1i32.wrapping_sub(cvtt(maximum[2] * -65534.0)).min(65535) as u16;
    for y in y0..y1 {
        for value in &mut mask[y as usize * 128 + x0 as usize..y as usize * 128 + x1 as usize] {
            *value = (*value).max(depth);
        }
    }
    true
}

/// FUN_140a73bf0, 1050–1164: receiver-mask rejection of a world AABB.
/// This is only the enabled depth-mask branch, not the full caster query.
/// Native factors are 64 / 128 / 65534, with UV endpoint offsets [0,0,1,1]
/// at 0x141e68080. Native acceptance is STRICTLY threshold < stored depth.
pub fn receiver_depth_allows_aabb(
    state: &ReceiverDepthProjection,
    bounds: [[f32; 3]; 2],
) -> Result<bool, String> {
    let mut lower = [0.0; 3];
    let mut upper = [0.0; 3];
    for axis in 0..3 {
        let row: [f32; 4] = std::array::from_fn(|component| state.transposed_rows[component][axis]);
        let mut minimum = [0.0; 3];
        let mut maximum = [0.0; 3];
        for component in 0..3 {
            let a = row[component] * bounds[0][component];
            let b = row[component] * bounds[1][component];
            // CMPPS/LT selects the second operand on unordered/equal inputs.
            (minimum[component], maximum[component]) = if a < b { (a, b) } else { (b, a) };
        }
        lower[axis] = ((row[3] + minimum[0]) + minimum[1]) + minimum[2];
        upper[axis] = ((row[3] + maximum[0]) + maximum[1]) + maximum[2];
    }
    let cvtt_clamped = |value: f32, limit: f32| unsafe {
        use core::arch::x86_64::*;
        let value = _mm_max_ss(_mm_setzero_ps(), _mm_set_ss(value));
        let value = _mm_min_ss(_mm_set_ss(limit), value);
        _mm_cvttss_si32(value)
    };
    let rect = [
        cvtt_clamped(lower[0] * 64.0 + 64.0, 128.0),
        cvtt_clamped(lower[1] * 64.0 + 64.0, 128.0),
        cvtt_clamped((upper[0] * 64.0 + 1.0) + 64.0, 128.0),
        cvtt_clamped((upper[1] * 64.0 + 1.0) + 64.0, 128.0),
    ];
    let threshold = cvtt_clamped(lower[2] * 65534.0, 65534.0);
    // Preserve valid native inputs; report malformed owners rather than index
    // arbitrary memory when CVTT returns integer-indefinite for an unordered UV.
    if rect.iter().any(|&value| value < 0) || threshold < 0 {
        return Err("nonfinite native receiver depth query".into());
    }
    if rect[0] >= rect[2] || rect[1] >= rect[3] {
        return Ok(false);
    }
    for y in rect[1]..rect[3] {
        let row = y as usize * 128;
        if state.mask[row + rect[0] as usize..row + rect[2] as usize]
            .iter()
            .any(|&depth| threshold < i32::from(depth))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// FUN_140a6f640: reduce the native tiled 64x64 visibility depth to 16x16.
/// Its decompiled signature omits a fifth stack argument: machine code shows
/// the caller passes the state/context there, and the native helper loads the
/// source pointer from `context+0x590` (valid byte `+0x598`). This Rust helper
/// takes the extracted 4096 samples directly. A tile is 16 contiguous samples;
/// ignore exact 1.0 sky sentinel and retain the greatest positive depth.
pub fn coarse_receiver_depth(depths: &[f32; 4096]) -> [f32; 256] {
    std::array::from_fn(|tile| {
        let mut maximum = 0.0;
        for &depth in &depths[tile * 16..tile * 16 + 16] {
            if depth != 1.0 && maximum < depth {
                maximum = depth;
            }
        }
        maximum
    })
}

/// FUN_140a872a0: the original normalized camera planes and finite-far
/// flag used by the receiver-volume initializer. Preserve its unordered
/// comparison behavior and coefficient operand order.
pub fn normalized_frustum_planes(rows: [[f32; 4]; 4]) -> ([[f32; 4]; 6], bool) {
    let mut planes = super::query_planes_from_rows(rows, rows);
    let [x, y, z, _] = planes[1];
    let far_length = (y * y + x * x + z * z).sqrt();
    let near = planes[0];
    let depth_dot = near[1] * y + near[0] * x + near[2] * z;
    let finite_far = !(far_length <= 0.0 || depth_dot >= 0.0);
    for (index, plane) in planes.iter_mut().enumerate() {
        let [x, y, z, _] = *plane;
        let reciprocal = 1.0 / (x * x + y * y + z * z).sqrt();
        for (axis, value) in plane.iter_mut().enumerate() {
            *value = if index >= 4 && axis < 3 {
                mulss(*value, reciprocal)
            } else {
                mulss(reciprocal, *value)
            };
        }
    }
    (planes, finite_far)
}

/// FUN_140a87720: intersect the six frustum planes in the original corner
/// order. Keep the cofactor order and the two final swaps; the extrusion's
/// fixed face/edge topology consumes precisely this layout.
pub fn frustum_plane_corners(planes: &[[f32; 4]; 6]) -> [[f32; 3]; 8] {
    let mut corners = [[0.0; 3]; 8];
    for (index, point) in corners.iter_mut().enumerate() {
        let a = planes[index >> 2];
        let b = planes[2 + ((index >> 1) & 1)];
        let c = planes[4 + (index & 1)];
        let cross_x = c[2] * b[1] - c[1] * b[2];
        let cross_y = c[0] * b[2] - c[2] * b[0];
        let cross_z = c[1] * b[0] - c[0] * b[1];
        // ADDSS at 140a878cd/140a878db and 140a8790a/140a8790f
        // sums the last two terms FIRST. Decompiled text flattens this into
        // a left-associated expression, which fails oblique gameplay planes.
        let numerator_z = (b[1] * a[0] - b[0] * a[1]) * c[3]
            + ((c[0] * a[1] - c[1] * a[0]) * b[3] + cross_z * a[3]);
        let numerator_y = (b[0] * a[2] - b[2] * a[0]) * c[3]
            + ((c[2] * a[0] - c[0] * a[2]) * b[3] + cross_y * a[3]);
        let reciprocal = 1.0 / (cross_x * a[0] + cross_y * a[1] + cross_z * a[2]);
        let numerator_x = (b[2] * a[1] - b[1] * a[2]) * c[3]
            + ((c[1] * a[2] - c[2] * a[1]) * b[3] + cross_x * a[3]);
        *point = [
            -numerator_x * reciprocal,
            -numerator_y * reciprocal,
            -numerator_z * reciprocal,
        ];
    }
    corners.swap(0, 1);
    corners.swap(4, 5);
    corners
}

/// FUN_140a88460: retain facing frustum planes and add the silhouette-edge
/// planes of its extrusion along the light direction. No guessed shadow box.
/// Only the returned prefix is written; the caller owns all other plane slots.
pub fn extrude_receiver_planes(
    direction: [f32; 3],
    planes: &[[f32; 4]; 6],
    output: &mut [[f32; 4]; 32],
) -> usize {
    let dot_yxz = |normal: [f32; 3]| {
        direction[1] * normal[1] + direction[0] * normal[0] + direction[2] * normal[2]
    };
    let mut count = 0;
    for plane in planes {
        if dot_yxz([plane[0], plane[1], plane[2]]) < 0.0 {
            output[count] = *plane;
            count += 1;
        }
    }
    let corners = frustum_plane_corners(planes);
    let difference = |a: usize, b: usize| {
        std::array::from_fn::<_, 3, _>(|axis| corners[a][axis] - corners[b][axis])
    };
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let normalized = |normal: [f32; 3], order: [usize; 3]| {
        let [a, b, c] = order;
        let reciprocal =
            1.0 / (normal[a] * normal[a] + normal[b] * normal[b] + normal[c] * normal[c]).sqrt();
        normal.map(|value| value * reciprocal)
    };
    let faces = [
        (3, 2, 1),
        (4, 5, 6),
        (0, 1, 5),
        (1, 2, 6),
        (2, 3, 7),
        (3, 0, 4),
    ];
    let normals: [[f32; 3]; 6] = std::array::from_fn(|index| {
        let (a, origin, b) = faces[index];
        normalized(
            cross(difference(a, origin), difference(b, origin)),
            [1, 0, 2],
        )
    });
    let center: [f32; 3] = std::array::from_fn(|axis| {
        corners.iter().fold(0.0, |sum, point| sum + point[axis]) * 0.125
    });
    // Cube-edge topology used by DAT_141e68450..DAT_141e68500:
    // (endpoint A, endpoint B, adjacent face A, adjacent face B).
    // Native stack publication order, not address order of the table rows.
    let edges = [
        (0, 1, 0, 2),
        (1, 2, 0, 3),
        (2, 3, 0, 4),
        (3, 0, 0, 5),
        (7, 6, 1, 4),
        (6, 5, 1, 3),
        (5, 4, 1, 2),
        (4, 7, 1, 5),
        (7, 3, 4, 5),
        (5, 1, 2, 3),
        (2, 6, 4, 3),
        (0, 4, 2, 5),
    ];
    for (a, b, face_a, face_b) in edges {
        let facing_a = dot_yxz(normals[face_a]);
        let facing_b = dot_yxz(normals[face_b]);
        if !((facing_a > 0.0 && facing_b <= 0.0) || (facing_a <= 0.0 && facing_b > 0.0)) {
            continue;
        }
        let mut normal = normalized(cross(difference(b, a), direction), [1, 0, 2]);
        let from_edge = difference_from_point(center, corners[a]);
        if from_edge[0] * normal[0] + from_edge[1] * normal[1] + from_edge[2] * normal[2] < 0.0 {
            normal = normal.map(|value| -value);
        }
        let p = corners[a];
        let offset = -(p[0] * normal[0] + p[1] * normal[1] + p[2] * normal[2]);
        let length = (normal[0] * normal[0]
            + normal[1] * normal[1]
            + normal[2] * normal[2]
            + offset * offset)
            .sqrt();
        let mut plane = [normal[0], normal[1], normal[2], offset];
        if length != 0.0 {
            let reciprocal = (1.0f64 / f64::from(length)) as f32;
            plane = plane.map(|value| mulss(reciprocal, value));
        }
        output[count] = plane;
        count += 1;
    }
    count
}

/// Preserve the native MULSS destination/source NaN selection. Rust's scalar
/// multiplication permits operand commuting; 140a88fa4..140a88fb2 does not.
#[inline]
fn mulss(mut left: f32, right: f32) -> f32 {
    #[cfg(target_arch = "x86_64")]
    unsafe {
        core::arch::asm!(
            "mulss {left}, {right}",
            left = inout(xmm_reg) left,
            right = in(xmm_reg) right,
            options(nomem, nostack, preserves_flags),
        );
        left
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        let _ = (left, right);
        panic!("Receiver MULSS normalization requires x86_64")
    }
}

fn difference_from_point(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|axis| a[axis] - b[axis])
}

/// FUN_140a73bf0's baked caster-direction lookup at 0x140a74732.
/// The receiver's direction is negated before selecting the dominant axis.
/// Keep the original tie order, CVTT truncation, and un-clamped 16x16 bins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CasterDirection {
    pub face: u32,
    pub x: i32,
    pub y: i32,
}

impl CasterDirection {
    #[inline(always)]
    pub fn from_receiver_direction(direction: [f32; 3]) -> Result<Self, String> {
        if direction.iter().any(|value| !value.is_finite()) {
            return Err("nonfinite native caster direction".into());
        }
        let direction = direction.map(|value| f32::from_bits(value.to_bits() ^ 0x8000_0000));
        let absolute = direction.map(|value| value.to_bits() & 0x7fff_ffff);
        let axis = if absolute[0] < absolute[1] {
            if absolute[1] < absolute[2] {
                2
            } else {
                1
            }
        } else if absolute[2] <= absolute[0] {
            0
        } else {
            2
        };
        if absolute[axis] == 0 {
            return Ok(Self {
                face: 0,
                x: 0,
                y: 0,
            });
        }
        let next = (1usize << axis) & 3;
        let last = (1usize << next) & 3;
        let scale = 8.0 / f32::from_bits(absolute[axis]); // DAT_141ac8fe4 = 8
        #[cfg(target_arch = "x86_64")]
        let cvtt = super::simd_predicates::truncate_i32;
        #[cfg(not(target_arch = "x86_64"))]
        let cvtt = |value: f32| {
            if value >= -2147483648.0 && value < 2147483648.0 {
                value as i32
            } else {
                i32::MIN
            }
        };
        Ok(Self {
            face: ((!direction[axis].to_bits()) >> 31) | ((axis as u32) * 2),
            x: cvtt(scale * direction[next] + 8.0),
            y: cvtt(scale * direction[last] + 8.0),
        })
    }

    /// Both packed forms used by FUN_140a73bf0. This consumes the original
    /// node/global Tome bytes without duplicating the large baked tables.
    #[inline(always)]
    pub fn allows_object(self, bytes: &[u8], index: u32) -> Result<bool, String> {
        direction_allows_object(self, index, &mut CheckedDirectionHeader { bytes })
    }
}

// Host optimization: per-gather immutable header words, borrowed and lazy.
// Only their reached first-use sites read bytes; dependent records stay checked.
#[derive(Clone, Copy)]
enum DirectionWord {
    Flags,
    Records,
    Stride,
    Bits,
    Palette,
}
impl DirectionWord {
    #[inline(always)]
    fn offset(self) -> usize {
        match self {
            Self::Flags => 0x10,
            Self::Records => 0x13c,
            Self::Stride => 0x148,
            Self::Bits => 0x140,
            Self::Palette => 0x144,
        }
    }
}
trait DirectionHeaderSource<'a> {
    fn bytes(&self) -> &'a [u8];
    fn count(&mut self) -> Result<usize, String>;
    fn fixed(&mut self, field: DirectionWord) -> Result<u32, String>;
}
struct CheckedDirectionHeader<'a> {
    bytes: &'a [u8],
}
impl<'a> DirectionHeaderSource<'a> for CheckedDirectionHeader<'a> {
    #[inline(always)]
    fn bytes(&self) -> &'a [u8] {
        self.bytes
    }
    #[inline(always)]
    fn count(&mut self) -> Result<usize, String> {
        object_count(self.bytes)
    }
    #[inline(always)]
    fn fixed(&mut self, field: DirectionWord) -> Result<u32, String> {
        word(self.bytes, field.offset())
    }
}
struct CasterDirectionHeader<'a> {
    bytes: &'a [u8],
    count: usize,
    flags: Option<u32>,
    records: Option<u32>,
    stride: Option<u32>,
    bits: Option<u32>,
    palette: Option<u32>,
}
#[inline(always)]
fn direction_header_word(slot: &mut Option<u32>, bytes: &[u8], at: usize) -> Result<u32, String> {
    if let Some(value) = *slot {
        return Ok(value);
    }
    let value = word(bytes, at)?;
    *slot = Some(value);
    Ok(value)
}
impl<'a> CasterDirectionHeader<'a> {
    fn new(bytes: &'a [u8], count: usize) -> Self {
        Self {
            bytes,
            count,
            flags: None,
            records: None,
            stride: None,
            bits: None,
            palette: None,
        }
    }
    #[inline(always)]
    fn allows_object(&mut self, direction: CasterDirection, index: u32) -> Result<bool, String> {
        direction_allows_object(direction, index, self)
    }
}
impl<'a> DirectionHeaderSource<'a> for CasterDirectionHeader<'a> {
    #[inline(always)]
    fn bytes(&self) -> &'a [u8] {
        self.bytes
    }
    #[inline(always)]
    fn count(&mut self) -> Result<usize, String> {
        Ok(self.count)
    }
    #[inline(always)]
    fn fixed(&mut self, field: DirectionWord) -> Result<u32, String> {
        let at = field.offset();
        let slot = match field {
            DirectionWord::Flags => &mut self.flags,
            DirectionWord::Records => &mut self.records,
            DirectionWord::Stride => &mut self.stride,
            DirectionWord::Bits => &mut self.bits,
            DirectionWord::Palette => &mut self.palette,
        };
        direction_header_word(slot, self.bytes, at)
    }
}
// One canonical direction algorithm; static read policies have no vtable.
#[inline(always)]
fn direction_allows_object<'a>(
    direction: CasterDirection,
    index: u32,
    header: &mut impl DirectionHeaderSource<'a>,
) -> Result<bool, String> {
    let bytes = header.bytes();
    let count = header.count()?;
    if index as usize >= count
        || direction.face >= 6
        || !(0..=16).contains(&direction.x)
        || !(0..=16).contains(&direction.y)
    {
        return Err("caster direction/object index out of range".into());
    }
    let flags = header.fixed(DirectionWord::Flags)? & 3;
    if flags == 0 {
        return Ok(true);
    }
    let bin = i64::from(direction.y) * 16 + i64::from(direction.x);
    let bit_at = if flags & 2 != 0 {
        bin * count as i64 + i64::from(direction.face) * count as i64 * 256 + i64::from(index)
    } else {
        let records = header.fixed(DirectionWord::Records)? as usize;
        if records == 0 {
            return Err("caster direction record table is absent".into());
        }
        let record = records + index as usize * 0x40 + direction.face as usize * 8;
        bin * i64::from(header.fixed(DirectionWord::Stride)?) * 4
            + i64::from(word(bytes, record)? as i32) * 4
    };
    let bit_at =
        usize::try_from(bit_at).map_err(|_| "negative native caster direction bit offset")?;
    let bits = header.fixed(DirectionWord::Bits)? as usize;
    if bits == 0 {
        return Err("caster direction bit table is absent".into());
    }
    let packed = word(bytes, bits + (bit_at >> 5) * 4)? >> (bit_at & 31);
    if flags & 2 != 0 {
        return Ok(packed & 1 != 0);
    }
    let records = header.fixed(DirectionWord::Records)? as usize;
    let record = records + index as usize * 0x40 + direction.face as usize * 8;
    let palette_at = header.fixed(DirectionWord::Palette)? as usize;
    if palette_at == 0 {
        return Err("caster direction palette is absent".into());
    }
    let palette_index = u64::from(word(bytes, record + 4)?) + u64::from(packed & 15);
    let at = palette_at
        .checked_add(
            usize::try_from(palette_index * 2)
                .map_err(|_| "caster direction palette offset overflow")?,
        )
        .ok_or("caster direction palette offset overflow")?;
    let value = bytes
        .get(at..at + 2)
        .ok_or("truncated native caster direction palette")?;
    let mut palette_word = [0; 2];
    palette_word.copy_from_slice(value);
    Ok(u16::from_le_bytes(palette_word) == 0x7f7f)
}

///a82710's perspective baked-occlusion test, using the same64-byte
///direction records/palette as a73bf0. Unlike directional caster admission,
///the palette word is a truncated float distance (bits shifted left16).
///The query's near-plane displacement is added before the radial test.
#[inline(always)]
pub fn point_occlusion_visible(
    bytes: &[u8],
    index: u32,
    point: [f32; 3],
    near_offset: f32,
) -> Result<bool, String> {
    if word(bytes, 0x10)? & 1 == 0 {
        return Ok(true);
    }
    if index as usize >= object_count(bytes)? {
        return Err("point occlusion object is outside the Tome".into());
    }
    let records = word(bytes, 0x13c)? as usize;
    if records == 0 {
        return Err("point occlusion record table is absent".into());
    }
    let record = records
        .checked_add(index as usize * 64)
        .ok_or("point occlusion record overflow")?;
    let origin = [
        float(bytes, record + 48)?,
        float(bytes, record + 52)?,
        float(bytes, record + 56)?,
    ];
    let delta: [f32; 3] = std::array::from_fn(|axis| point[axis] - origin[axis]);
    let absolute = delta.map(|value| value.to_bits() & 0x7fffffff);
    let axis = if absolute[0] < absolute[1] {
        if absolute[1] < absolute[2] {
            2
        } else {
            1
        }
    } else {
        if absolute[2] <= absolute[0] {
            0
        } else {
            2
        }
    };
    let direction = CasterDirection::from_receiver_direction(
        delta.map(|value| f32::from_bits(value.to_bits() ^ 0x80000000)),
    )?;
    let face_record = record + direction.face as usize * 8;
    let bin = i64::from(direction.y) * 16 + i64::from(direction.x);
    let bit =
        (bin * i64::from(word(bytes, 0x148)?) + i64::from(word(bytes, face_record)? as i32)) * 4;
    let bit = usize::try_from(bit).map_err(|_| "negative native point occlusion bit offset")?;
    let bits = word(bytes, 0x140)? as usize;
    let palette = word(bytes, 0x144)? as usize;
    if bits == 0 || palette == 0 {
        return Err("point occlusion bit/palette table is absent".into());
    }
    let nibble = (word(bytes, bits + (bit >> 5) * 4)? >> (bit & 31)) & 15;
    let entry = u64::from(word(bytes, face_record + 4)?) + u64::from(nibble);
    let at = palette
        .checked_add(
            usize::try_from(entry * 2).map_err(|_| "point occlusion palette offset overflow")?,
        )
        .ok_or("point occlusion palette overflow")?;
    let value = bytes
        .get(at..at + 2)
        .ok_or("truncated native point occlusion palette")?;
    let mut palette_word = [0; 2];
    palette_word.copy_from_slice(value);
    let distance = f32::from_bits(u32::from(u16::from_le_bytes(palette_word)) << 16);
    //COMISS/JBE also rejects an unordered palette distance.
    Ok(distance + near_offset > f32::from_bits(absolute[axis]))
}

/// FUN_140a70620: distribute aligned blocks, then assign the unaligned tail
/// to the original last nonempty worker. Shadow gather passes alignment 2.
pub fn aligned_job_range(
    job: u32,
    jobs: u32,
    count: u32,
    alignment: u32,
) -> Result<Range<usize>, String> {
    if alignment == 0
        || (jobs != 0 && job >= jobs)
        || [job, jobs, count, alignment]
            .iter()
            .any(|&value| value > i32::MAX as u32)
    {
        return Err("invalid aligned job range".into());
    }
    if jobs == 0 || count == 0 {
        return Ok(0..0);
    }
    let aligned = count - count % alignment;
    let base = (aligned / jobs) / alignment * alignment;
    let extra = (aligned - base * jobs) / alignment;
    let start = base * job + job.min(extra) * alignment;
    let mut length = base + if job < extra { alignment } else { 0 };
    let tail_job = if base == 0 {
        extra.min(jobs - 1)
    } else {
        jobs - 1
    };
    if job == tail_job {
        length += count % alignment;
    }
    if length == 0 {
        Ok(0..0)
    } else {
        Ok(start as usize..(start + length) as usize)
    }
}

/// FUN_140a73bf0's optional 20-byte object-distance descriptor. The final
/// flag selects the descriptor's center instead of the receiver camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowDistanceDescriptor {
    pub center: [f32; 3],
    pub radius: f32,
    pub override_center: bool,
}

/// The distance test alone, not a replacement for the full caster query.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowObjectDistanceQuery {
    pub point: [f32; 3],
    pub scale_squared: [f32; 4],
}

impl ShadowObjectDistanceQuery {
    /// FUN_140a73bf0: receiver camera at +0x86a0, not its ray at +0x86ac.
    /// Nonpositive radii select the original default 1.0. Unordered radii
    /// survive the native ordered <= comparison; do not sanitize their NaNs.
    pub fn from_descriptor(
        receiver_camera: [f32; 3],
        descriptor: Option<ShadowDistanceDescriptor>,
    ) -> Self {
        let radius = match descriptor {
            Some(value) if !(value.radius <= 0.0) => value.radius,
            _ => 1.0,
        };
        Self {
            point: descriptor
                .filter(|value| value.override_center)
                .map_or(receiver_camera, |value| value.center),
            scale_squared: [radius * radius; 4],
        }
    }

    /// The original +0x48 record is lower XYZ / near², upper XYZ / far².
    /// Reuse the independently verified ordered SIMD comparison rule.
    #[inline(always)]
    pub fn accepts(self, record: Option<[[f32; 4]; 2]>) -> bool {
        record.is_none_or(|record| {
            object_distance_rejection_mask(record, self.point, self.scale_squared) == 0
        })
    }
}

#[derive(Debug, Clone)]
struct TomeObject {
    bounds: [[f32; 3]; 2],
    object_ids: Range<usize>,
    distance_record: Option<[[f32; 4]; 2]>,
}

/// Load-time cache of Tome object bounds and authored render IDs. Build it
/// alongside the other immutable Tome query data, not inside the frame loop.
#[derive(Debug)]
pub struct ShadowCasterTome {
    objects: Vec<TomeObject>,
    object_ids: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowCasterObject<'a> {
    pub tome_index: u32,
    pub bounds: [[f32; 3]; 2],
    pub object_ids: &'a [u32],
    pub distance_record: Option<[[f32; 4]; 2]>,
}

impl ShadowCasterTome {
    /// Cache the original FUN_140a767e0 object-ID mapping and
    /// FUN_140a82710 six-float AABBs once for this Tome resource.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let count = object_count(bytes)?;
        let mut objects = Vec::with_capacity(count);
        let mut object_ids = Vec::new();
        for index in 0..count {
            let start = object_ids.len();
            append_object_ids_for_index(bytes, index as u32, &mut object_ids)?;
            let bounds = object_bounds(bytes, index as u32)?;
            objects.push(TomeObject {
                bounds,
                object_ids: start..object_ids.len(),
                distance_record: object_distance_bounds(bytes, index as u32)?,
            });
        }
        Ok(Self {
            objects,
            object_ids,
        })
    }

    pub fn object_count(&self) -> usize {
        self.objects.len()
    }

    pub fn object(&self, index: u32) -> Option<ShadowCasterObject<'_>> {
        let object = self.objects.get(index as usize)?;
        Some(ShadowCasterObject {
            tome_index: index,
            bounds: object.bounds,
            object_ids: &self.object_ids[object.object_ids.start..object.object_ids.end],
            distance_record: object.distance_record,
        })
    }
}

/// A receiver state after the caller has constructed the original query
/// volume. Bounds and planes must be in Tome/game coordinates and correspond
/// to the same original receiver/cascade test. This type does not derive the
/// receiver extrusion, distance flags, or +0x1840/+0x1850 instance inputs.
#[derive(Debug, Clone, Copy)]
pub struct ShadowReceiverState<'a> {
    pub bounds: [[f32; 3]; 2],
    pub planes: &'a [[f32; 4]],
    pub active_planes: &'a [usize],
}

impl<'a> ShadowReceiverState<'a> {
    /// FUN_140a707e0 passes the extruded planes to FUN_140a77b10. That
    /// initializer leaves the world-space query bounds at +/-FLT_MAX.
    /// The receiver's finite fitting box is in light space and cannot be
    /// used as a world-space broad phase for this query.
    pub fn from_planes(planes: &'a [[f32; 4]], active_planes: &'a [usize]) -> Self {
        assert!(planes.len() <= 22 && active_planes.len() == planes.len());
        Self {
            bounds: [[-f32::MAX; 3], [f32::MAX; 3]],
            planes,
            active_planes,
        }
    }
}

/// Plane fields of FUN_140a72df0's fresh cascade contexts. The original
/// calls FUN_140a77560 with offset=[0,0,0], job=0, jobs=1 and partition=0.
/// This owns only the geometry consumed by caster tests, not its portal scratch.
#[derive(Clone, Copy, Debug)]
pub struct ShadowFrustumQuery {
    pub planes: [[f32; 4]; 6],
    pub bounds: [[f32; 4]; 2],
}

impl ShadowFrustumQuery {
    pub fn from_projection_rows(rows: [[f32; 4]; 4]) -> Result<Self, String> {
        let (planes, bounds) = super::query_plane_geometry_from_rows(rows, rows, [0.0; 3])?;
        Ok(Self { planes, bounds })
    }

    pub fn as_receiver(&self) -> ShadowReceiverState<'_> {
        const FRESH_PLANES: [usize; 6] = [0, 1, 2, 3, 4, 5];
        ShadowReceiverState {
            bounds: self.bounds.map(|row| [row[0], row[1], row[2]]),
            planes: &self.planes,
            active_planes: &FRESH_PLANES,
        }
    }
}

/// A global-mode FUN_140a73bf0 hit and the parallel auxiliary output mask.
/// The index is global even when the caller dispatches several aligned jobs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlobalShadowCasterHit {
    pub tome_index: u32,
    pub cascade_mask: u32,
}

/// Per-instance bytes published by FUN_14032a690 after each gatherCaster job.
/// These are independent of ordinary camera visibility. Storage is retained
/// across frames; the caller clears it once, merges every job, then applies
/// FUN_140330c10's ordered parent suppression before submitting any draws.
pub struct ShadowInstanceMasks {
    masks: Vec<Vec<u8>>,
}

impl ShadowInstanceMasks {
    pub fn new(instance_count: usize, cascade_count: usize) -> Self {
        Self {
            masks: (0..cascade_count)
                .map(|_| vec![0; instance_count])
                .collect(),
        }
    }

    pub fn clear(&mut self) {
        for mask in &mut self.masks {
            mask.fill(0);
        }
    }

    pub fn masks(&self) -> &[Vec<u8>] {
        &self.masks
    }

    /// This frame's masks for publication. Buffers of the same shape (the
    /// previous publication) are swapped in as storage and are cleared before
    /// their next use; otherwise the masks are copied.
    pub fn publish_masks(&mut self, mut recycled: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
        let same_shape = recycled.len() == self.masks.len()
            && recycled
                .iter()
                .zip(&self.masks)
                .all(|(old, new)| old.len() == new.len());
        if same_shape {
            std::mem::swap(&mut self.masks, &mut recycled);
            recycled
        } else {
            self.masks.clone()
        }
    }

    ///32c2a0 intersects the WORLD tree result with the published Tome bytes.
    pub fn intersect_world_query(&mut self, cascade: usize, world: &[u8]) -> Result<(), String> {
        let mask = self
            .masks
            .get_mut(cascade)
            .ok_or("invalid WORLD query cascade")?;
        if mask.len() != world.len() {
            return Err("WORLD and Tome instance mask lengths differ".into());
        }
        // Eight bytes at a time: a word AND equals the byte-wise AND.
        let mut selected = mask.chunks_exact_mut(8);
        let mut broad = world.chunks_exact(8);
        for (a, b) in (&mut selected).zip(&mut broad) {
            let mut selected_word = [0; 8];
            selected_word.copy_from_slice(a);
            let mut broad_word = [0; 8];
            broad_word.copy_from_slice(b);
            let word = u64::from_ne_bytes(selected_word) & u64::from_ne_bytes(broad_word);
            a.copy_from_slice(&word.to_ne_bytes());
        }
        for (a, &b) in selected.into_remainder().iter_mut().zip(broad.remainder()) {
            *a &= b;
        }
        Ok(())
    }

    /// Native world+0x408 is the same Tome-index-to-BWM-instance list already
    /// decoded as WorldMesh::tome_object_instances. Empty lists stay empty:
    /// authored object IDs are not a replacement for these renderer indices.
    pub fn publish(
        &mut self,
        hits: &[GlobalShadowCasterHit],
        tome_object_instances: &[Vec<usize>],
    ) -> Result<(), String> {
        let result = (|| {
            for hit in hits {
                let instances = tome_object_instances
                    .get(hit.tome_index as usize)
                    .ok_or("shadow caster Tome index exceeds world instance groups")?;
                for &instance in instances {
                    let mut bit = 1u32;
                    for mask in &mut self.masks {
                        let selected = mask
                            .get_mut(instance)
                            .ok_or("shadow caster world instance index exceeds mask storage")?;
                        if hit.cascade_mask & bit != 0 {
                            *selected = 1;
                        }
                        // SHL / sign-bit OR in the original is a rotate, not
                        // a shift that becomes undefined after 32 cascades.
                        bit = bit.rotate_left(1);
                    }
                }
            }
            Ok(())
        })();
        if result.is_err() {
            self.clear();
        }
        result
    }

    /// Native suppression visits groups in serialized order. A selected
    /// parent clears its children in THAT cascade only; it does not clear the
    /// parent, test main-view visibility, or recursively traverse a graph.
    pub fn suppress_parents<'a>(
        &mut self,
        groups: impl IntoIterator<Item = (usize, &'a [usize])>,
    ) -> Result<(), String> {
        let result = (|| {
            for (parent, children) in groups {
                for mask in &mut self.masks {
                    let selected = *mask
                        .get(parent)
                        .ok_or("shadow suppression parent exceeds instance mask storage")?;
                    if selected == 1 {
                        for &child in children {
                            *mask.get_mut(child).ok_or(
                                "shadow suppression child exceeds instance mask storage",
                            )? = 0;
                        }
                    }
                }
            }
            Ok(())
        })();
        if result.is_err() {
            self.clear();
        }
        result
    }
}

/// The global, no-visibility-bitset, accumulating-mask path in
/// FUN_140a73bf0, with auxiliary output and receiver+0x86bc bit4 clear.
/// Receiver+0x86ba is not read by this function: it is NOT the switch for
/// containment-stop mode. Do not reject a valid owner based on that byte.
/// The mode-bit4 and spatial-node branches remain separate paths.
/// `source` must be the same immutable Tome from which `tome` was parsed.
/// Receiver states must be freshly initialized (all plane indices in order),
/// not the reduced lists produced for a previously visited spatial node.
#[derive(Clone, Copy)]
pub struct GlobalShadowCasterInput<'a> {
    pub source: &'a [u8],
    pub primary: ShadowReceiverState<'a>,
    pub cascades: &'a [ShadowReceiverState<'a>],
    pub distance: ShadowObjectDistanceQuery,
    pub direction: CasterDirection,
    pub depth: Option<&'a ReceiverDepthProjection>,
    pub job: u32,
    pub jobs: u32,
}

/// Original global gather scratch, retained across camera updates. Unlike the
/// older AABB-only candidate query, this evaluates distance records, baked
/// direction tables and receiver depth before publishing one index/mask pair.
pub struct GlobalShadowCasterScratch {
    object_count: usize,
    primary_active: Vec<usize>,
    cascade_active: Vec<Vec<usize>>,
    cascade_enabled: Vec<bool>,
    output: Vec<GlobalShadowCasterHit>,
}

#[inline]
fn gather_bounds_accepts<const VALIDATED: bool>(
    query: [[f32; 4]; 2],
    bounds: [[f32; 4]; 2],
    planes: &[[f32; 4]],
    active: &[usize],
) -> Result<bool, String> {
    if VALIDATED {
        // gather_impl proves original lists are 0..len; reduced lists come
        // exclusively from active_query_planes_into's 0..len iterator.
        Ok(super::query_bounds_accepts_aabb_prevalidated(
            query, bounds, planes, active,
        ))
    } else {
        query_bounds_accepts_aabb(query, bounds, planes, active)
    }
}

impl GlobalShadowCasterScratch {
    pub fn new(object_count: usize, cascade_count: usize) -> Self {
        Self {
            object_count,
            primary_active: Vec::with_capacity(22),
            cascade_active: (0..cascade_count).map(|_| Vec::with_capacity(22)).collect(),
            cascade_enabled: vec![false; cascade_count],
            output: Vec::with_capacity(object_count),
        }
    }

    /// FUN_140a73bf0 global branch (ctx null or ctx+30 false), with auxiliary
    /// masks and receiver mode bit4 clear. No ordinary-camera visibility list
    /// is consulted: off-camera objects can cast into a visible receiver.
    pub fn gather<'a>(
        &'a mut self,
        tome: &ShadowCasterTome,
        input: &GlobalShadowCasterInput<'_>,
    ) -> Result<&'a [GlobalShadowCasterHit], String> {
        self.gather_impl::<true, true>(tome, input)
    }

    /// Same-build offline replay control; no device, image or camera access.
    pub fn gather_reference<'a>(
        &'a mut self,
        tome: &ShadowCasterTome,
        input: &GlobalShadowCasterInput<'_>,
    ) -> Result<&'a [GlobalShadowCasterHit], String> {
        self.gather_impl::<false, false>(tome, input)
    }

    /// New direction-only A/B control keeps the accepted plane optimization.
    pub fn gather_direction_reference<'a>(
        &'a mut self,
        tome: &ShadowCasterTome,
        input: &GlobalShadowCasterInput<'_>,
    ) -> Result<&'a [GlobalShadowCasterHit], String> {
        self.gather_impl::<true, false>(tome, input)
    }
    pub fn replay_direction_cycles(
        &mut self,
        tome: &ShadowCasterTome,
        input: &GlobalShadowCasterInput<'_>,
        reference: bool,
        repeats: usize,
    ) -> Result<Option<u64>, String> {
        let start = crate::loading::thread_cycles();
        if reference {
            for _ in 0..repeats {
                std::hint::black_box(
                    self.gather_impl::<true, false>(tome, std::hint::black_box(input))?,
                );
            }
        } else {
            for _ in 0..repeats {
                std::hint::black_box(
                    self.gather_impl::<true, true>(tome, std::hint::black_box(input))?,
                );
            }
        }
        Ok(start
            .zip(crate::loading::thread_cycles())
            .map(|(a, b)| b.saturating_sub(a)))
    }

    /// Reuse the actual thread-cycle provider, outside the measured loop.
    pub fn replay_cycles(
        &mut self,
        tome: &ShadowCasterTome,
        input: &GlobalShadowCasterInput<'_>,
        reference: bool,
        repeats: usize,
    ) -> Result<Option<u64>, String> {
        let start = crate::loading::thread_cycles();
        if reference {
            for _ in 0..repeats {
                std::hint::black_box(
                    self.gather_impl::<false, false>(tome, std::hint::black_box(input))?,
                );
            }
        } else {
            for _ in 0..repeats {
                std::hint::black_box(
                    self.gather_impl::<true, false>(tome, std::hint::black_box(input))?,
                );
            }
        }
        Ok(start
            .zip(crate::loading::thread_cycles())
            .map(|(a, b)| b.saturating_sub(a)))
    }

    fn gather_impl<'a, const VALIDATED: bool, const DIRECTION_HEADER: bool>(
        &'a mut self,
        tome: &ShadowCasterTome,
        input: &GlobalShadowCasterInput<'_>,
    ) -> Result<&'a [GlobalShadowCasterHit], String> {
        self.output.clear();
        if tome.object_count() != self.object_count
            || object_count(input.source)? != self.object_count
        {
            return Err("global shadow gather belongs to a different Tome object domain".into());
        }
        if input.cascades.is_empty() || input.cascades.len() != self.cascade_active.len() {
            return Err(
                "global shadow auxiliary output requires matching nonempty cascades".into(),
            );
        }
        let bounds4 = |bounds: [[f32; 3]; 2]| bounds.map(|p| [p[0], p[1], p[2], 1.0]);
        let root = bounds4(recorded_bounds(input.source, 0x14)?);
        let fresh = |receiver: ShadowReceiverState<'_>| {
            receiver.planes.len() <= 22
                && receiver.active_planes.len() == receiver.planes.len()
                && receiver
                    .active_planes
                    .iter()
                    .enumerate()
                    .all(|(slot, &index)| slot == index)
        };
        if !fresh(input.primary) || input.cascades.iter().any(|&receiver| !fresh(receiver)) {
            return Err(
                "global shadow gather requires unreduced native receiver plane states".into(),
            );
        }
        if !query_bounds_accepts_aabb(
            bounds4(input.primary.bounds),
            root,
            input.primary.planes,
            input.primary.active_planes,
        )? {
            return Ok(&self.output);
        }
        active_query_planes_into(input.primary.planes, root, &mut self.primary_active);
        for (index, &receiver) in input.cascades.iter().enumerate() {
            self.cascade_enabled[index] = query_bounds_accepts_aabb(
                bounds4(receiver.bounds),
                root,
                receiver.planes,
                receiver.active_planes,
            )?;
            active_query_planes_into(receiver.planes, root, &mut self.cascade_active[index]);
        }
        let range = aligned_job_range(input.job, input.jobs, self.object_count as u32, 2)?;
        let mut direction_header = CasterDirectionHeader::new(input.source, self.object_count);
        for index in range {
            let object = &tome.objects[index];
            if !input.distance.accepts(object.distance_record) {
                continue;
            }
            let bounds = bounds4(object.bounds);
            if !gather_bounds_accepts::<VALIDATED>(
                bounds4(input.primary.bounds),
                bounds,
                input.primary.planes,
                &self.primary_active,
            )? || !(if DIRECTION_HEADER {
                direction_header.allows_object(input.direction, index as u32)?
            } else {
                input.direction.allows_object(input.source, index as u32)?
            }) {
                continue;
            }
            if let Some(depth) = input.depth {
                if !receiver_depth_allows_aabb(depth, object.bounds)? {
                    continue;
                }
            }
            let mut cascade_mask = 0;
            for (cascade, &receiver) in input.cascades.iter().enumerate() {
                if self.cascade_enabled[cascade]
                    && gather_bounds_accepts::<VALIDATED>(
                        bounds4(receiver.bounds),
                        bounds,
                        receiver.planes,
                        &self.cascade_active[cascade],
                    )?
                {
                    // The original rotates the mask bit after bit31, not a
                    // Rust shift that would panic on a larger supplied count.
                    cascade_mask |= 1u32.rotate_left(cascade as u32);
                }
            }
            if cascade_mask != 0 {
                self.output.push(GlobalShadowCasterHit {
                    tome_index: index as u32,
                    cascade_mask,
                });
            }
        }
        Ok(&self.output)
    }
}

/// A hierarchy edge already decoded with the original object's suppression
/// semantics: FUN_140330c10 removes `suppressed_child_index` from a receiver's
/// caster mask when `parent_index` is selected. Its raw parent-flag byte and
/// child-link list at +0x7c are intentionally not decoded or guessed here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParentSuppressionEdge {
    pub parent_index: u32,
    pub suppressed_child_index: u32,
}

/// Reusable frame scratch. Its masks are indexed by Tome object index and its
/// output rows by receiver index; capacities are retained across `select` calls.
#[derive(Debug)]
pub struct ShadowCasterSelectionScratch {
    object_count: usize,
    seen: Vec<u32>,
    parent_nodes: Vec<u32>,
    suppressed_children: Vec<u32>,
    candidate_order: Vec<u32>,
    selected_by_receiver: Vec<Vec<u32>>,
    pre_suppression_by_receiver: Vec<Vec<u32>>,
    output_by_receiver: Vec<Vec<u32>>,
}

impl ShadowCasterSelectionScratch {
    pub fn new(object_count: usize, receiver_count: usize) -> Result<Self, String> {
        let word_count = object_count
            .checked_add(31)
            .ok_or("shadow caster mask size overflow")?
            / 32;
        Ok(Self {
            object_count,
            seen: vec![0; word_count],
            parent_nodes: vec![0; word_count],
            suppressed_children: vec![0; word_count],
            candidate_order: Vec::with_capacity(object_count),
            selected_by_receiver: (0..receiver_count).map(|_| vec![0; word_count]).collect(),
            pre_suppression_by_receiver: (0..receiver_count).map(|_| vec![0; word_count]).collect(),
            output_by_receiver: (0..receiver_count).map(|_| Vec::new()).collect(),
        })
    }

    /// Classify visible Tome candidates against verified receiver volumes,
    /// apply caller-decoded native caster eligibility and parent suppression,
    /// then expose reusable per-receiver object-index lists. `visible.count()`
    /// must fit its stored index buffer; a truncated list fails closed.
    ///
    /// `caster_enabled` is aligned to Tome object indices and must come from
    /// the original-backed object-flag path. `parent_suppression_edges` must
    /// contain the complete, already-decoded parent-to-suppressed-child edges;
    /// empty is valid only when the verified hierarchy has no such edges.
    /// Contained boxes stop testing later receiver volumes. Parent/child chains
    /// are rejected until their native traversal ordering is verified.
    pub fn select<'a>(
        &'a mut self,
        tome: &ShadowCasterTome,
        visible: &VisibleObjectIndexOutput,
        caster_enabled: &[bool],
        receivers: &[ShadowReceiverState<'_>],
        parent_suppression_edges: &[ParentSuppressionEdge],
    ) -> Result<&'a [Vec<u32>], String> {
        self.seen.fill(0);
        self.parent_nodes.fill(0);
        self.suppressed_children.fill(0);
        self.candidate_order.clear();
        for mask in &mut self.selected_by_receiver {
            mask.fill(0);
        }
        for output in &mut self.output_by_receiver {
            output.clear();
        }

        if tome.object_count() != self.object_count {
            return Err("shadow caster scratch belongs to a different Tome object domain".into());
        }
        if receivers.len() != self.selected_by_receiver.len() {
            return Err("shadow caster scratch receiver count mismatch".into());
        }
        if caster_enabled.len() != self.object_count {
            return Err("shadow caster flag table does not match Tome object count".into());
        }
        if visible.count() != visible.indices().len() {
            return Err(
                "ordinary Tome visibility output is truncated; caster query refused".into(),
            );
        }
        for edge in parent_suppression_edges {
            let parent = edge.parent_index as usize;
            let child = edge.suppressed_child_index as usize;
            if parent >= self.object_count || child >= self.object_count || parent == child {
                return Err("invalid shadow caster parent-suppression edge".into());
            }
            self.parent_nodes[parent / 32] |= 1u32 << (parent % 32);
            self.suppressed_children[child / 32] |= 1u32 << (child % 32);
        }
        if self
            .parent_nodes
            .iter()
            .zip(&self.suppressed_children)
            .any(|(parents, children)| parents & children != 0)
        {
            return Err("chained shadow parent-suppression semantics are unsupported".into());
        }

        for &index in visible.indices() {
            let object_index = index as usize;
            if object_index >= self.object_count {
                return Err("ordinary Tome visibility index exceeds caster object table".into());
            }
            let bit = 1u32 << (index % 32);
            let word = &mut self.seen[object_index / 32];
            if *word & bit != 0 {
                continue;
            }
            *word |= bit;
            self.candidate_order.push(index);
            if !caster_enabled[object_index] {
                continue;
            }

            let bounds = tome.objects[object_index].bounds;
            let input_bounds = [
                [bounds[0][0], bounds[0][1], bounds[0][2], 1.0],
                [bounds[1][0], bounds[1][1], bounds[1][2], 1.0],
            ];
            for (receiver_index, receiver) in receivers.iter().enumerate() {
                let receiver_bounds = [
                    [
                        receiver.bounds[0][0],
                        receiver.bounds[0][1],
                        receiver.bounds[0][2],
                        1.0,
                    ],
                    [
                        receiver.bounds[1][0],
                        receiver.bounds[1][1],
                        receiver.bounds[1][2],
                        1.0,
                    ],
                ];
                match classify_receiver_bounds(
                    receiver_bounds,
                    input_bounds,
                    receiver.planes,
                    receiver.active_planes,
                )? {
                    ReceiverBoundsClass::Outside => continue,
                    ReceiverBoundsClass::Intersecting => {
                        self.selected_by_receiver[receiver_index][object_index / 32] |= bit;
                    }
                    ReceiverBoundsClass::Contained => {
                        self.selected_by_receiver[receiver_index][object_index / 32] |= bit;
                        // FUN_140a76f30's containment result stops this
                        // candidate's later receiver/cascade tests.
                        break;
                    }
                }
            }
        }

        // Evaluate the verified one-level suppression edges against the
        // unsuppressed mask; chained graphs fail closed above.
        for (selected, reference) in self
            .selected_by_receiver
            .iter_mut()
            .zip(&mut self.pre_suppression_by_receiver)
        {
            reference.copy_from_slice(selected);
            for edge in parent_suppression_edges {
                let parent = edge.parent_index as usize;
                let child = edge.suppressed_child_index as usize;
                let parent_selected = reference[parent / 32] & (1u32 << (parent % 32)) != 0;
                if parent_selected {
                    selected[child / 32] &= !(1u32 << (child % 32));
                }
            }
        }

        for (receiver_index, mask) in self.selected_by_receiver.iter().enumerate() {
            for &index in &self.candidate_order {
                if mask[index as usize / 32] & (1u32 << (index % 32)) != 0 {
                    self.output_by_receiver[receiver_index].push(index);
                }
            }
        }
        Ok(&self.output_by_receiver)
    }

    pub fn selected_indices(&self, receiver_index: usize) -> Option<&[u32]> {
        self.output_by_receiver
            .get(receiver_index)
            .map(Vec::as_slice)
    }
}
