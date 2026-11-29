//! Decode Void bimage7 mips and port the original texture streamer rules.

use std::sync::atomic::{AtomicU64, Ordering};

#[path = "texture/volume.rs"]
mod volume;
pub use volume::{compressed_inline_volume, compressed_inline_volume_owned, InlineVolumeChain};

/// FUN_1402eab10: image priority is a monotonic byte maximum, not a
/// replacement value. The owning material enumerator supplies the request.
pub fn raise_image_priority(priority: &mut u8, requested: u8) {
    if *priority < requested {
        *priority = requested;
    }
}

/// FUN_1402c2b90 clears the 21 format bits, retaining descriptor ownership
/// bits, and returns the same caller-owned word (not an allocated resource).
pub fn reset_resource_format(packed: &mut u32) -> &mut u32 {
    *packed &= 0xffe0_0000;
    packed
}

/// FUN_1402c2e30: the low six format-family bits determine upload/storage bpp.
pub fn image_bits_per_pixel(packed: u32) -> u32 {
    match packed & 63 {
        1 | 15 | 16 | 18 | 19 | 20 => 8,
        2 | 4 => 16,
        3 | 5 | 10 | 13 | 22 | 24 => 32,
        6 | 11 => 64,
        7 | 21 => 24,
        8 => 48,
        9 => 96,
        12 => 128,
        14 | 17 => 4,
        23 => 40,
        _ => 0,
    }
}

/// FUN_1402c2f50. Success can deliberately leave the caller's output unchanged;
/// retain that distinction rather than replacing it with a made-up GPU format.
pub fn map_image_format(family: u32, selector: i32, precision: u32, output: &mut u32) -> bool {
    let choose = |pairs: &[(i32, u32)]| pairs.iter().find(|(s, _)| *s == selector).map(|(_, v)| *v);
    let value = match family {
        0 => Some(0),
        1 => choose(&[
            (1, 60),
            (2, 64),
            (3, 62),
            (4, 63),
            (5, if precision == 1 { 61 } else { 65 }),
        ]),
        2 => choose(&[
            (1, 53),
            (2, 59),
            (3, 57),
            (4, 58),
            (5, 56),
            (7, if precision == 4 { 53 } else { 54 }),
        ]),
        3 => {
            if precision == 0 {
                return true;
            }
            if precision > 3 {
                if precision == 4 {
                    Some(if selector == 1 { 39 } else { 40 })
                } else if precision == 6 {
                    return false;
                } else {
                    return true;
                }
            } else {
                choose(&[(1, 39), (2, 43), (3, 42), (7, 41)])
            }
        }
        4 => choose(&[(1, 48), (2, 52), (3, 50), (4, 51), (5, 49)]),
        5 => choose(&[(1, 33), (2, 38), (3, 36), (4, 37), (5, 35), (7, 34)]),
        6 => choose(&[(1, 15), (2, 18), (3, 17), (7, 16)]),
        7 | 8 | 15 | 21 => None,
        9 => choose(&[(1, 5), (2, 8), (3, 7), (7, 6)]),
        10 => match precision {
            1 => choose(&[(1, 27), (2, 32), (3, 30), (4, 31), (5, 28), (6, 29)]),
            3 => choose(&[(1, 90), (5, 87), (6, 91)]),
            _ => None,
        },
        11 => choose(&[(1, 9), (2, 14), (3, 12), (4, 13), (5, 11), (7, 10)]),
        12 => choose(&[(1, 1), (2, 4), (3, 3), (7, 2)]),
        13 => choose(&[(1, 23), (3, 25), (5, 24)]),
        14 => choose(&[(1, 70), (5, 71), (6, 72)]),
        16 => choose(&[(1, 76), (5, 77), (6, 78)]),
        17 => choose(&[(1, 79), (4, 81), (5, 80)]),
        18 => choose(&[(1, 82), (4, 84), (5, 83)]),
        19 => choose(&[(1, 94), (2, 96), (3, 95)]),
        20 => choose(&[(1, 97), (5, 98), (6, 99)]),
        22 | 23 => {
            if precision == 5 {
                if selector != 3 {
                    return false;
                }
                Some(if family == 22 { 47 } else { 22 })
            } else if precision != 4 && precision != 6 {
                return true;
            } else if family == 22 {
                choose(&[(1, 44), (5, 46)])
            } else {
                choose(&[(1, 19), (7, 21)])
            }
        }
        24 => choose(&[(7, 26)]),
        _ => return true,
    };
    if let Some(value) = value {
        *output = value;
        true
    } else {
        false
    }
}

/// FUN_1402e98a0: auto-fill the four mip-count fields (+0x24..+0x30)
/// only when the first is zero. This is the original descriptor rule,
/// not the usual max-dimension full mip chain. Families14..20 stop at4x4.
pub fn initialize_image_mip_counts(family: u32, dimensions: [i32; 3], counts: &mut [i32; 4]) {
    if counts[0] != 0 {
        return;
    }
    let [mut width, mut height, mut depth] = dimensions;
    let has_depth = depth >= 2;
    let blocked = family.wrapping_sub(14) < 7;
    let mut count = 1;
    if width > 1 {
        while height > 1 && (!has_depth || depth > 1) {
            width >>= 1;
            height >>= 1;
            depth >>= 1;
            if blocked && (width < 4 || height < 4) {
                break;
            }
            count += 1;
            if width < 2 {
                break;
            }
        }
    }
    counts.fill(count);
}

/// FUN_1402c2ef0, on its defined writing/failure branches. Successful no-write
/// conversions otherwise read an uninitialized native stack local: reject them.
pub fn normalize_image_format(packed: &mut u32) -> Result<(), String> {
    let mut mapped = u32::MAX;
    if map_image_format(
        *packed & 63,
        ((*packed >> 6) & 15) as i32,
        (*packed >> 10) & 7,
        &mut mapped,
    ) {
        if mapped == u32::MAX {
            return Err("image format conversion has unspecified output".into());
        }
        *packed = (*packed & !0x1fe000) | ((mapped << 13) & 0x1fe000);
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    // Uncompressed native intrinsics and BIM resources share the mip uploader.
    Rgba8,
    Rgba8Srgb,
    Rgba32Float,
    Rg8,
    R16Float,
    R16Unorm,
    Rg32Float,
    Bgra8,
    Bc1,
    Bc1Srgb,
    Bc3,
    Bc3Srgb,
    Bc4,
    Bc4Snorm,
    Bc5,
    Bc5Snorm,
    Bc6Unsigned,
    Bc6Signed,
    Bc7,
    Bc7Srgb,
}

impl ImageFormat {
    pub fn from_dxgi(value: u32) -> Result<Self, String> {
        Ok(match value {
            2 => Self::Rgba32Float,
            28 => Self::Rgba8,
            29 => Self::Rgba8Srgb,
            49 => Self::Rg8,
            54 => Self::R16Float,
            56 => Self::R16Unorm,
            16 => Self::Rg32Float,
            87 => Self::Bgra8,
            71 => Self::Bc1,
            72 => Self::Bc1Srgb,
            77 => Self::Bc3,
            78 => Self::Bc3Srgb,
            80 => Self::Bc4,
            81 => Self::Bc4Snorm,
            83 => Self::Bc5,
            84 => Self::Bc5Snorm,
            95 => Self::Bc6Unsigned,
            96 => Self::Bc6Signed,
            98 => Self::Bc7,
            99 => Self::Bc7Srgb,
            _ => return Err(format!("unsupported texture format {value}")),
        })
    }
    pub fn block_bytes(self) -> usize {
        match self {
            Self::Rgba8 | Self::Rgba8Srgb => 4,
            Self::Rg8 | Self::R16Float | Self::R16Unorm => 2,
            Self::Rg32Float => 8,
            Self::Bgra8 => 4,
            Self::Bc1 | Self::Bc1Srgb | Self::Bc4 | Self::Bc4Snorm => 8,
            _ => 16,
        }
    }
    pub fn bits_per_pixel(self) -> i32 {
        if self.block_width() == 1 {
            self.block_bytes() as i32 * 8
        } else {
            self.block_bytes() as i32 / 2
        }
    }
    pub fn block_width(self) -> u32 {
        match self {
            Self::Rgba8
            | Self::Rgba8Srgb
            | Self::Rgba32Float
            | Self::Rg8
            | Self::R16Float
            | Self::R16Unorm
            | Self::Rg32Float
            | Self::Bgra8 => 1,
            _ => 4,
        }
    }
    pub fn mip_bytes(self, width: u32, height: u32) -> usize {
        width.div_ceil(self.block_width()) as usize
            * height.div_ceil(self.block_width()) as usize
            * self.block_bytes()
    }
}

/// The base BIM file owns the format. Separate mip headers contain no format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BimageInfo {
    pub width: u32,
    pub height: u32,
    pub mip_count: u32,
    pub packed_format: u32,
    pub format: ImageFormat,
}
fn block_aligned_extent(width: u32, height: u32, block: u32) -> Result<(u32, u32), String> {
    let align = |value: u32| {
        value
            .checked_add(block - 1)
            .map(|value| value / block * block)
            .ok_or_else(|| "BIM storage extent overflow".to_string())
    };
    Ok((align(width)?, align(height)?))
}

impl BimageInfo {
    ///1402f4060 keeps logical metadata but creates block-aligned GPU storage.
    pub fn storage_info(mut self) -> Result<Self, String> {
        (self.width, self.height) =
            block_aligned_extent(self.width, self.height, self.format.block_width())?;
        Ok(self)
    }
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.get(..3) != Some(b"BIM") {
            return Err("not a BIM image".into());
        }
        let family = word(bytes, 12)?;
        let selector = word(bytes, 16)?;
        let precision = word(bytes, 20)?;
        if family > 63 || selector > 15 || precision > 7 {
            return Err("invalid BIM format fields".into());
        }
        let mut packed_format = family | selector << 6 | precision << 10;
        normalize_image_format(&mut packed_format)?;
        let format = ImageFormat::from_dxgi((packed_format >> 13) & 255)?;
        Ok(Self {
            width: word(bytes, 24)?,
            height: word(bytes, 28)?,
            mip_count: word(bytes, 44)?,
            packed_format,
            format,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompressedMip<'a> {
    pub width: u32,
    pub height: u32,
    pub payload: &'a [u8],
}

pub fn compressed_mip(
    bytes: &[u8],
    level: u32,
    format: ImageFormat,
) -> Result<CompressedMip<'_>, String> {
    let header = BimageMipHeader::parse(bytes, bytes.len())?;
    header.validate_format(level, format)?;
    Ok(CompressedMip {
        width: header.width,
        height: header.height,
        payload: &bytes[20..],
    })
}

pub struct OwnedCompressedMip {
    pub width: u32,
    pub height: u32,
    pub payload: Vec<u8>,
}

/// Acquire the payload owned by one separate mip upload. Original 14030e840
/// reads the five header words before handing the stream to 14030f030.
pub fn read_separate_mip(
    catalog: &super::archive::Catalog,
    path: &str,
    level: u32,
    format: ImageFormat,
) -> Result<Option<OwnedCompressedMip>, String> {
    read_separate_mip_cancellable(catalog, path, level, format, None)
}

pub(crate) fn read_separate_mip_cancellable(
    catalog: &super::archive::Catalog,
    path: &str,
    level: u32,
    format: ImageFormat,
    cancelled: Option<&dyn Fn() -> bool>,
) -> Result<Option<OwnedCompressedMip>, String> {
    let mut payload = Vec::new();
    Ok(append_separate_mip(
        catalog,
        path,
        level,
        format,
        &mut payload,
        |_, _| 0,
        cancelled,
    )?
    .map(|(width, height)| OwnedCompressedMip {
        width,
        height,
        payload,
    }))
}

/// Append to the final upload chain so initial views need no temporary
/// whole-member allocation either. A failed archive read leaves it intact.
pub(crate) fn append_separate_mip(
    catalog: &super::archive::Catalog,
    path: &str,
    level: u32,
    format: ImageFormat,
    payload: &mut Vec<u8>,
    chain_capacity: impl FnOnce(u32, u32) -> usize,
    cancelled: Option<&dyn Fn() -> bool>,
) -> Result<Option<(u32, u32)>, String> {
    let streamed = !catalog.has_overlays();
    let offset = payload.len();
    let reserve = |output: &mut Vec<u8>, width, height, bytes| {
        let needed = if offset == 0 {
            chain_capacity(width, height).max(bytes)
        } else {
            bytes
        };
        output
            .try_reserve_exact(needed)
            .map_err(|error| error.to_string())
    };
    let result = if streamed {
        catalog.with_stream_cancellable(path, cancelled, |input, size| {
            let mut words = [0; 20];
            input
                .read_exact(&mut words)
                .map_err(|error| error.to_string())?;
            let header = BimageMipHeader::parse(&words, size)?;
            header.validate_format(level, format)?;
            reserve(payload, header.width, header.height, header.payload_size)?;
            payload.resize(offset + header.payload_size, 0);
            input
                .read_exact(&mut payload[offset..])
                .map_err(|error| error.to_string())?;
            Ok((header.width, header.height))
        })
    } else {
        let Some(bytes) = catalog
            .read_cancellable(path, cancelled)
            .map_err(|error| error.to_string())?
        else {
            return Ok(None);
        };
        let mip = compressed_mip(&bytes, level, format)?;
        reserve(payload, mip.width, mip.height, mip.payload.len())?;
        payload.extend_from_slice(mip.payload);
        Ok(Some((mip.width, mip.height)))
    };
    if result.is_err() {
        payload.truncate(offset);
    }
    result
}

pub struct InlineCompressedChain {
    pub info: BimageInfo,
    pub payload: Vec<u8>,
}

/// A BIM cubemap stores one (level, face, width, height, byte count)
/// record for each of its six faces, with mip level as the outer order.
pub struct InlineCubeChain {
    pub info: BimageInfo,
    pub payload: Vec<u8>,
}

/// All resident mip/layer records of a BIM Texture2DArray (image kind zero).
/// Payload order follows the file and native upload loop: mip, then layer.
pub struct InlineArrayChain {
    pub info: BimageInfo,
    pub layers: u32,
    pub payload: Vec<u8>,
}

// The installed 1402d2740 reader validates mip/layer records in order.
// Ranges borrow the existing archive allocation; owned callers can compact it
// in place instead of keeping another complete payload during preparation.
fn layered_records(
    bytes: &[u8],
    cube: bool,
) -> Result<(BimageInfo, u32, Vec<std::ops::Range<usize>>), String> {
    let info = BimageInfo::parse(bytes)?;
    let stored_layers = word(bytes, 52)?;
    // 1402d2740 and1402f4060: a single cube descriptor owns six faces.
    let layers = if cube && stored_layers == 1 {
        6
    } else {
        stored_layers
    };
    if cube {
        if word(bytes, 8)? != 2
            || layers != 6
            || info.width == 0
            || info.width != info.height
            || info.mip_count == 0
            || info.mip_count > 16
        {
            return Err("invalid BIM cubemap descriptor".into());
        }
    } else {
        if word(bytes, 8)? != 0
            || layers == 0
            || info.width == 0
            || info.height == 0
            || info.mip_count == 0
            || info.mip_count > 16
        {
            return Err("invalid BIM texture-array descriptor".into());
        }
        if u64::from(layers) * u64::from(info.mip_count)
            > bytes.len().saturating_sub(62) as u64 / 20
        {
            return Err("truncated texture-array records".into());
        }
    }
    let mut at = 62usize;
    let mut ranges = Vec::new();
    for level in 0..info.mip_count {
        let width = (info.width >> level).max(1);
        let height = (info.height >> level).max(1);
        for layer in 0..layers {
            let size = if cube {
                info.format.mip_bytes(width, width)
            } else {
                let header = bytes
                    .get(at..at + 20)
                    .ok_or("truncated texture-array header")?;
                word(header, 16)? as usize
            };
            let end = at
                .checked_add(20)
                .and_then(|n| n.checked_add(size))
                .ok_or(if cube {
                    "cube mip overflow"
                } else {
                    "texture-array record size overflow"
                })?;
            let record = bytes.get(at..end).ok_or(if cube {
                "truncated cube mip"
            } else {
                "truncated texture-array payload"
            })?;
            let mip = compressed_mip(record, level, info.format)?;
            if word(record, 4)? != layer || (mip.width, mip.height) != (width, height) {
                return Err(if cube {
                    "cube face/mip descriptor mismatch"
                } else {
                    "texture-array layer/mip descriptor mismatch"
                }
                .into());
            }
            ranges.push(at + 20..end);
            at = end;
        }
    }
    if at != bytes.len() {
        return Err(if cube {
            "cube mip chain size mismatch"
        } else {
            "texture-array mip chain size mismatch"
        }
        .into());
    }
    Ok((info, layers, ranges))
}

fn copy_layered(bytes: &[u8], ranges: &[std::ops::Range<usize>]) -> Vec<u8> {
    let mut payload = Vec::with_capacity(ranges.iter().map(|range| range.len()).sum());
    for range in ranges {
        payload.extend_from_slice(&bytes[range.clone()]);
    }
    payload
}

fn compact_payload_ranges(mut bytes: Vec<u8>, ranges: &[std::ops::Range<usize>]) -> Vec<u8> {
    let mut written = 0;
    for range in ranges {
        bytes.copy_within(range.clone(), written);
        written += range.len();
    }
    bytes.truncate(written);
    bytes
}

pub fn compressed_inline_array(bytes: &[u8]) -> Result<InlineArrayChain, String> {
    let (info, layers, ranges) = layered_records(bytes, false)?;
    Ok(InlineArrayChain {
        info,
        layers,
        payload: copy_layered(bytes, &ranges),
    })
}

pub fn compressed_inline_array_owned(bytes: Vec<u8>) -> Result<InlineArrayChain, String> {
    let (info, layers, ranges) = layered_records(&bytes, false)?;
    Ok(InlineArrayChain {
        info,
        layers,
        payload: compact_payload_ranges(bytes, &ranges),
    })
}

/// Validated mip-major cube payload ranges over an installed archive member.
pub(crate) fn compressed_cube_records(
    bytes: &[u8],
) -> Result<(BimageInfo, Vec<std::ops::Range<usize>>), String> {
    let (info, _, ranges) = layered_records(bytes, true)?;
    Ok((info, ranges))
}

pub fn compressed_inline_cube(bytes: &[u8]) -> Result<InlineCubeChain, String> {
    let (info, _, ranges) = layered_records(bytes, true)?;
    Ok(InlineCubeChain {
        info,
        payload: copy_layered(bytes, &ranges),
    })
}

pub fn compressed_inline_cube_owned(bytes: Vec<u8>) -> Result<InlineCubeChain, String> {
    let (info, _, ranges) = layered_records(&bytes, true)?;
    Ok(InlineCubeChain {
        info,
        payload: compact_payload_ranges(bytes, &ranges),
    })
}

pub fn compressed_inline_chain(bytes: &[u8]) -> Result<InlineCompressedChain, String> {
    let mut payload = Vec::new();
    let info = visit_inline_mips(bytes, |_, mip| payload.extend_from_slice(mip.payload))?;
    Ok(InlineCompressedChain { info, payload })
}

/// Validate installed inline records while borrowing their compiled payloads.
/// 1402e9ff0 hands each record to 1402f5500; no intermediate packed copy is needed.
pub fn visit_inline_mips<'a>(
    bytes: &'a [u8],
    mut visit: impl FnMut(u32, CompressedMip<'a>),
) -> Result<BimageInfo, String> {
    visit_inline_ranges(bytes, |level, width, height, range| {
        visit(
            level,
            CompressedMip {
                width,
                height,
                payload: &bytes[range],
            },
        );
    })
}

pub(crate) fn visit_inline_ranges(
    bytes: &[u8],
    mut visit: impl FnMut(u32, u32, u32, std::ops::Range<usize>),
) -> Result<BimageInfo, String> {
    let info = BimageInfo::parse(bytes)?.storage_info()?;
    if info.width == 0 || info.height == 0 || info.mip_count == 0 || info.mip_count > 16 {
        return Err("invalid BIM dimensions/mip count".into());
    }
    // Block-compressed records store each level padded to whole blocks
    // (installed 256x2 lookups carry 256x4 BC payloads), and D3D requires
    // the top level of a BC texture in whole blocks: the texture takes the
    // padded size.
    let mut at = 62usize;
    for level in 0..info.mip_count {
        let width = (info.width >> level).max(1);
        let height = (info.height >> level).max(1);
        let start = at.checked_add(20).ok_or("inline mip size overflow")?;
        let header = bytes.get(at..start).ok_or("truncated inline mip header")?;
        let size = word(header, 16)? as usize;
        let end = start.checked_add(size).ok_or("inline mip size overflow")?;
        let record = bytes.get(at..end).ok_or("truncated inline mip payload")?;
        let mip = compressed_mip(record, level, info.format)?;
        let block = info.format.block_width();
        if mip.width.div_ceil(block) != width.div_ceil(block)
            || mip.height.div_ceil(block) != height.div_ceil(block)
        {
            return Err("inline mip block coverage disagrees with BIM storage".into());
        }
        visit(level, width, height, start..end);
        at = end;
    }
    if at != bytes.len() {
        return Err("inline mip chain size mismatch".into());
    }
    Ok(info)
}

pub(crate) fn compressed_inline_chain_owned(
    bytes: Vec<u8>,
) -> Result<InlineCompressedChain, String> {
    let mut ranges = [const { 0..0 }; 16];
    let info = visit_inline_ranges(&bytes, |level, _, _, range| ranges[level as usize] = range)?;
    let payload = compact_payload_ranges(bytes, &ranges[..info.mip_count as usize]);
    Ok(InlineCompressedChain { info, payload })
}

pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Header and compressed payload for one separate `.bimage7_mipN` resource.
/// Ghidra's FUN_14030e840 reads the five header words before handing the
/// resource to the upload worker; the mip index and final word are retained
/// so the caller can validate a streamed level against its request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BimageMipResource<'a> {
    pub mip_level: u32,
    pub header_flags: u32,
    pub width: u32,
    pub height: u32,
    pub payload: &'a [u8],
}

/// Validated BC7 block payload ready for direct GPU upload. The game streams
/// the authored block-compressed mip; expanding every 16-byte 4x4 block to 64
/// RGBA bytes before upload needlessly multiplies CPU and GPU image storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompressedBc7Mip<'a> {
    pub width: u32,
    pub height: u32,
    pub payload: &'a [u8],
}

fn validate_bc7_payload(width: u32, height: u32, payload: &[u8]) -> Result<(), String> {
    if width == 0 || height == 0 {
        return Err("invalid BC7 mip dimensions".into());
    }
    let expected = width
        .div_ceil(4)
        .checked_mul(height.div_ceil(4))
        .and_then(|blocks| blocks.checked_mul(16))
        .ok_or("BC7 mip payload size overflow")? as usize;
    if payload.len() != expected {
        return Err(format!(
            "invalid BC7 mip payload: expected {expected} bytes for {width}x{height}, got {}",
            payload.len()
        ));
    }
    Ok(())
}

/// Select a separately stored BC7 mip without CPU decompression.
pub fn compressed_bc7_mip(
    bytes: &[u8],
    requested_level: u32,
) -> Result<CompressedBc7Mip<'_>, String> {
    let mip = BimageMipResource::parse(bytes)?;
    if mip.mip_level != requested_level {
        return Err(format!(
            "bimage mip header level {} does not match requested level {requested_level}",
            mip.mip_level
        ));
    }
    validate_bc7_payload(mip.width, mip.height, mip.payload)?;
    Ok(CompressedBc7Mip {
        width: mip.width,
        height: mip.height,
        payload: mip.payload,
    })
}

struct BimageMipHeader {
    mip_level: u32,
    header_flags: u32,
    width: u32,
    height: u32,
    payload_size: usize,
}

impl BimageMipHeader {
    fn parse(bytes: &[u8], resource_size: usize) -> Result<Self, String> {
        let mip_level = word(bytes, 0)?;
        let header_flags = word(bytes, 4)?;
        let width = word(bytes, 8)?;
        let height = word(bytes, 12)?;
        let payload_size = word(bytes, 16)? as usize;
        if width == 0 || height == 0 {
            return Err("invalid bimage mip dimensions".into());
        }
        let end = 20usize
            .checked_add(payload_size)
            .ok_or("bimage mip payload size overflow")?;
        if end > resource_size {
            return Err("truncated bimage mip payload".into());
        }
        if end != resource_size {
            return Err("bimage mip payload size mismatch".into());
        }
        Ok(Self {
            mip_level,
            header_flags,
            width,
            height,
            payload_size,
        })
    }

    fn validate_format(&self, level: u32, format: ImageFormat) -> Result<(), String> {
        if self.mip_level != level {
            return Err("bimage mip level differs from request".into());
        }
        let blocks_wide = self.width.div_ceil(format.block_width()) as usize;
        let blocks_high = self.height.div_ceil(format.block_width()) as usize;
        let expected = blocks_wide
            .checked_mul(blocks_high)
            .and_then(|blocks| blocks.checked_mul(format.block_bytes()))
            .ok_or("bimage mip payload size overflow")?;
        if self.payload_size != expected {
            return Err(format!(
                "invalid {format:?} mip payload: expected {expected}, got {}",
                self.payload_size
            ));
        }
        Ok(())
    }
}

impl<'a> BimageMipResource<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, String> {
        let header = BimageMipHeader::parse(bytes, bytes.len())?;
        Ok(Self {
            mip_level: header.mip_level,
            header_flags: header.header_flags,
            width: header.width,
            height: header.height,
            payload: &bytes[20..],
        })
    }
}

/// 1402d4e20 / 1402eab10: maximum sampling-role priority per image. The
/// spelling is the source render parameter, independent of backend bind slots.
pub fn image_sampling_priority(parameter: &str, alpha_test: bool) -> u8 {
    if parameter.eq_ignore_ascii_case("specularMap") {
        return if alpha_test { 4 } else { 16 };
    }
    const FOUR: &[&str] = &[
        "Layer1_Maskmap",
        "Layer2_bumpMap",
        "detailBumpmap",
        "selfShadowedBumpMap",
        "hairFresnelLUT",
        "hairAlphaMap",
        "hairSpecularMask",
        "hairFlowMap",
        "SSS/SkinFresnelLookup",
        "translucencyMap",
        "emissiveMap",
        "Layer0_Maskmap",
        "textureMap",
        "Layer2_Maskmap",
        "Layer1_diffuseMap",
        "Layer2_diffuseMap",
        "metallicMap",
        "Layer1_metallicMap",
        "Layer2_metallicMap",
        "Layer1_specularMap",
        "bumpMap",
        "Layer2_specularMap",
        "emissiveNoise1Map",
        "emissiveNoise2Map",
        "emissiveMaskMap",
        "emissiveGradientMap",
        "arkDefault",
    ];
    if FOUR.iter().any(|name| parameter.eq_ignore_ascii_case(name)) {
        4
    } else {
        1
    }
}

/// Coherent material area, mode and sampling-role publication (14031a410).
/// Path priority is fixed on slot admission. The scheduler owns frame age.
#[derive(Debug)]
pub struct ProjectedAreaDemand {
    demand: PackedTextureVisibilityDemand,
    image_priority: u8,
    path_priority: u16,
}

impl Default for ProjectedAreaDemand {
    fn default() -> Self {
        Self::with_priority(1)
    }
}

impl ProjectedAreaDemand {
    pub fn with_priority(image_priority: u8) -> Self {
        Self {
            demand: Default::default(),
            image_priority,
            path_priority: 128,
        }
    }

    pub(crate) fn with_path_priority(mut self, path_priority: u16) -> Self {
        self.path_priority = path_priority;
        self
    }

    pub(crate) fn path_priority(&self) -> u16 {
        self.path_priority
    }

    pub fn raise_priority(&mut self, priority: u8) {
        raise_image_priority(&mut self.image_priority, priority);
    }

    /// Submit one visible-material area metric, preserving the original
    /// compare/exchange retry behavior when workers submit concurrently.
    pub fn submit(&self, area: f32) {
        self.demand.submit(area, 0, self.image_priority);
    }

    /// 14031b9ef: dynamic-model materials submit mode one. Static world
    /// materials use mode zero at 14033973f / 14033d2a3.
    pub fn submit_dynamic(&self, area: f32) {
        self.demand.submit(area, 1, self.image_priority);
    }

    /// Read and clear this helper's area value. This explicit convenience
    /// operation does not model FUN_14030f3d0's conditional scheduling branch.
    pub fn take(&self) -> f32 {
        self.demand.clear_area()
    }

    /// Host render-to-main publication channel, not the native scheduler's
    /// conditional area clear. Metadata marks even an explicit zero-area
    /// submission; atomically take the entire word so producers cannot be lost.
    pub fn take_submission(&self) -> Option<f32> {
        let word = self.demand.word.swap(0, Ordering::AcqRel);
        (word != 0).then(|| f32::from_bits(word as u32))
    }

    pub fn area(&self) -> f32 {
        self.demand.area()
    }

    pub fn metadata(&self) -> u16 {
        self.demand.metadata()
    }

    pub fn projected_pixels(&self, viewport_pixels: u32, priority_multiplier: bool) -> f32 {
        let priority = if priority_multiplier {
            (self.metadata() >> 1 & 31) as f32
        } else {
            1.0
        };
        self.area() * priority * viewport_pixels as f32
    }
}

/// Order requested images by the area component of FUN_14030f3d0's packed
/// score. With equal priority and frame metadata, the original reverse scan
/// handles the largest projected area first. Special image priorities and
/// the remaining packed metadata are not represented by this helper.
pub fn projected_area_request_order(
    requested: &[bool],
    demands: &[ProjectedAreaDemand],
) -> Result<Vec<usize>, String> {
    let mut slots = Vec::new();
    projected_area_request_order_into(requested, demands, &mut slots)?;
    Ok(slots)
}

/// Host scratch reuse; the slot tie-breaker preserves the complete ordering
/// while in-place sorting avoids a temporary sort allocation.
pub fn projected_area_request_order_into(
    requested: &[bool],
    demands: &[ProjectedAreaDemand],
    slots: &mut Vec<usize>,
) -> Result<(), String> {
    if requested.len() != demands.len() {
        return Err("texture request flags and area demands have different lengths".into());
    }
    slots.clear();
    // One growth at most for the full request domain; filter_map's zero
    // lower size hint must not cause repeated growth during first fill.
    slots.reserve(requested.len());
    slots.extend(
        requested
            .iter()
            .enumerate()
            .filter_map(|(slot, &needed)| needed.then_some(slot)),
    );
    slots.sort_unstable_by(|&left, &right| {
        demands[right]
            .area()
            .total_cmp(&demands[left].area())
            .then_with(|| left.cmp(&right))
    });
    Ok(())
}

/// The 64-bit area/metadata word updated by FUN_14031a410 at streamer-record
/// offset +0x08. The low word is the maximum visible-area metric; the upper
/// word carries material mode bit 0, the image priority in bits 1..5, and
/// preserved fields in bits 6..14. This models the producer-side atomic
/// update only, not FUN_14030f3d0's scheduling and conditional consumption.
#[derive(Debug, Default)]
pub struct PackedTextureVisibilityDemand {
    word: AtomicU64,
}

impl PackedTextureVisibilityDemand {
    /// Match FUN_14031a410's 64-bit compare/exchange update. `material_flags`
    /// contributes only bit 0; `image_priority` contributes only bits 0..4.
    pub fn submit(&self, area: f32, material_flags: u8, image_priority: u8) {
        let mut observed = self.word.load(Ordering::Relaxed);
        loop {
            let old_area = f32::from_bits(observed as u32);
            // The executable's COMISS/JBE retains the old value for <= and
            // unordered inputs, including NaN.
            let next_area = if area > old_area { area } else { old_area };
            let old_metadata = (observed >> 32) as u32;
            let next_metadata = ((old_metadata & 0x7fc0)
                | (u32::from(image_priority & 0x1f) << 1)
                | u32::from(material_flags & 1))
                & 0x7ffe
                | u32::from(material_flags & 1);
            let next = (u64::from(next_metadata) << 32) | u64::from(next_area.to_bits());
            match self.word.compare_exchange_weak(
                observed,
                next,
                Ordering::AcqRel,
                Ordering::Relaxed,
            ) {
                Ok(_) => return,
                Err(actual) => observed = actual,
            }
        }
    }

    pub fn area(&self) -> f32 {
        f32::from_bits(self.word.load(Ordering::Acquire) as u32)
    }

    pub fn metadata(&self) -> u16 {
        (self.word.load(Ordering::Acquire) >> 32) as u16
    }

    /// Model the storage operation that clears the low area word while
    /// retaining metadata. The original frame scheduler performs this only
    /// on its eligible scheduling branch; this method does not model that
    /// branch or decide when consumption occurs.
    pub fn clear_area(&self) -> f32 {
        let mut observed = self.word.load(Ordering::Relaxed);
        loop {
            let area = f32::from_bits(observed as u32);
            let next = observed & 0xffff_ffff_0000_0000;
            match self.word.compare_exchange_weak(
                observed,
                next,
                Ordering::AcqRel,
                Ordering::Relaxed,
            ) {
                Ok(_) => return area,
                Err(actual) => observed = actual,
            }
        }
    }
}

/// FUN_14030f3d0 consumes the per-image maximum visible-area metric and
/// converts it to projected pixels before FUN_14030cce0 checks the next mip.
/// When DAT_1432efeb8 is zero, the image record's bits 1..5 supply the
/// priority multiplier; otherwise the multiplier is 1. The caller provides
/// that original global's state as `priority_multiplier_enabled`.
pub fn streamer_projected_pixels(
    area_metric: f32,
    priority_bits: u32,
    priority_multiplier_enabled: bool,
    render_width: i32,
    render_height: i32,
) -> f32 {
    let multiplier = if priority_multiplier_enabled {
        ((priority_bits >> 1) & 0x1f) as f32
    } else {
        1.0
    };
    area_metric * multiplier * render_width.wrapping_mul(render_height) as f32
}

/// The three image mip fields at +0x58, +0x5c, and +0x60 read by
/// FUN_14030d7a0 and FUN_14030d8d0. `queued` changes when an image update
/// is submitted; `resident` changes only when that update succeeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MipResidency {
    pub resident: i32,
    pub queued: i32,
    pub minimum: i32,
}

impl MipResidency {
    /// Commit the resident level after the renderer reports a successful
    /// image update. FUN_14030d1e0 calls FUN_1402f5530 only after the upload
    /// work completes; FUN_1402f5530 copies the update descriptor's target
    /// level into the image's resident-mip field. Queueing alone must not
    /// advance residency.
    pub fn commit_successful_update(&mut self, target_mip: i32) -> Result<(), String> {
        if self.queued != target_mip {
            return Err("completed mip does not match the queued image update".into());
        }
        self.resident = target_mip;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MipReductionRequest {
    pub target: i32,
    pub width: i32,
    pub height: i32,
    pub released_bytes: u32,
}

/// The 16-byte descriptor that FUN_14030f3d0 passes to FUN_14030c670.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct MipUpdateDescriptor {
    pub image_token: u64,
    pub target_mip: i32,
    pub byte_estimate: u32,
}

/// Queue state encoded by idList's +0x0c control byte. Growth modes 1 and 2
/// do not grow from FUN_14030e700; mode 3 uses FUN_140577c80 and switches to
/// the mode-0 geometric policy (increment sentinel 0x3f) after a successful
/// reallocation.
#[derive(Debug)]
pub struct MipUpdateQueue {
    entries: Vec<MipUpdateDescriptor>,
    logical_capacity: u32,
    control: u8,
    linear_growth: bool,
}

impl MipUpdateQueue {
    pub fn new(logical_capacity: u32, control: u8, linear_growth: bool) -> Result<Self, String> {
        if logical_capacity > 0x00ff_ffff {
            return Err("texture update queue capacity exceeds its 24-bit field".into());
        }
        let mut entries = Vec::new();
        entries
            .try_reserve_exact(logical_capacity as usize)
            .map_err(|error| format!("cannot allocate texture update queue: {error}"))?;
        Ok(Self {
            entries,
            logical_capacity,
            control,
            linear_growth,
        })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn capacity(&self) -> u32 {
        self.logical_capacity
    }

    pub fn control(&self) -> u8 {
        self.control
    }

    pub fn entries(&self) -> &[MipUpdateDescriptor] {
        &self.entries
    }

    /// Append one descriptor, returning its prior count. None matches the
    /// original 0xffff_ffff result when the configured queue cannot grow.
    pub fn push(&mut self, descriptor: MipUpdateDescriptor) -> Option<u32> {
        if self.entries.len() as u32 == self.logical_capacity {
            let next_capacity = self.grown_capacity()?;
            if next_capacity > 0x00ff_ffff
                || self
                    .entries
                    .try_reserve_exact(next_capacity as usize - self.entries.len())
                    .is_err()
            {
                return None;
            }
            self.logical_capacity = next_capacity;
            if (self.control >> 6) == 3 {
                self.control = 0x3f;
            }
        }

        if self.entries.len() as u32 >= self.logical_capacity {
            return None;
        }
        let index = self.entries.len() as u32;
        self.entries.push(descriptor);
        Some(index)
    }

    fn grown_capacity(&self) -> Option<u32> {
        let current = self.logical_capacity;
        let growth_mode = self.control >> 6;
        if growth_mode != 0 && growth_mode != 3 {
            return None;
        }

        if self.linear_growth {
            return current.checked_add(1);
        }
        let increment = (self.control & 0x3f) as u32;
        if increment == 0x3f {
            return Some(if current == 0 {
                1
            } else {
                current.saturating_mul(2).min(i32::MAX as u32)
            });
        }
        let quantum = 1u32.checked_shl(increment)?;
        Some(current.checked_add(quantum)? & !(quantum - 1))
    }
}

/// Per-frame uploaded-byte threshold used by the original texture streamer.
/// FUN_14030d1e0 checks the configured KB value before starting each pending
/// mip, then adds that mip's uploaded bytes divided by 1000.0. Because the
/// check is before the next item, one upload may take the frame over budget.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MipUploadBudget {
    budget_kb: f32,
    uploaded_kb: f32,
}

impl MipUploadBudget {
    pub fn new(budget_kb: f32) -> Self {
        Self {
            budget_kb,
            uploaded_kb: 0.0,
        }
    }

    /// Whether the game's loop would start another mip upload.
    pub fn allows_next_upload(&self) -> bool {
        self.uploaded_kb < self.budget_kb
    }

    /// Account for bytes uploaded by one completed mip request.
    pub fn record_upload(&mut self, bytes: i32) {
        self.uploaded_kb += bytes as f32 / 1000.0;
    }

    pub fn uploaded_kb(&self) -> f32 {
        self.uploaded_kb
    }
}

fn mip_bytes(bits_per_pixel: i32, width: i32, height: i32) -> u32 {
    (bits_per_pixel.wrapping_mul(width).wrapping_mul(height) as u32) >> 3
}

/// FUN_14030d7a0 prepares the request that drops all removable resident
/// mips. The original then submits this description to FUN_1402f4990.
pub fn queue_mip_drop_to_minimum(
    state: &mut MipResidency,
    bits_per_pixel: i32,
    width: i32,
    height: i32,
) -> Option<MipReductionRequest> {
    if state.queued != state.resident || state.minimum >= state.resident {
        return None;
    }
    let mut bytes = mip_bytes(bits_per_pixel, width, height);
    let mut released = bytes;
    for _ in state.minimum + 1..state.resident {
        bytes = ((bytes as i32) >> 2) as u32;
        released = released.wrapping_add(bytes);
    }
    state.queued = state.minimum;
    Some(MipReductionRequest {
        target: state.minimum,
        width,
        height,
        released_bytes: released,
    })
}

/// FUN_14030d8d0 prepares the request that drops one resident mip. The
/// submitted image dimensions are each halved with signed arithmetic shift.
pub fn queue_mip_drop_one(
    state: &mut MipResidency,
    bits_per_pixel: i32,
    width: i32,
    height: i32,
) -> Option<MipReductionRequest> {
    if state.queued != state.resident || state.minimum >= state.resident {
        return None;
    }
    state.queued -= 1;
    Some(MipReductionRequest {
        target: state.queued,
        width: width >> 1,
        height: height >> 1,
        released_bytes: mip_bytes(bits_per_pixel, width, height),
    })
}

/// The projected-area gate in the original FUN_14030cce0. This is one
/// condition for requesting a finer mip, not the complete streaming policy.
pub fn next_mip_meets_projected_area(projected_pixels: f32, width: u32, height: u32) -> bool {
    projected_pixels * 4.0 >= (width as f32) * (height as f32)
}

/// FUN_14030cce0's complete eligibility check for the next finer mip.
/// The width/height are the image's dimensions at `base_mip`; the original
/// image record stores those at +0xc/+0x8 and shifts them by the candidate
/// mip difference. `bits_per_pixel` comes from FUN_1402c2e30.
pub fn next_mip_is_eligible(
    current_mip: i32,
    maximum_mip: i32,
    base_mip: i32,
    base_width: i32,
    base_height: i32,
    bits_per_pixel: i32,
    projected_pixels: f32,
    bypass_area_gate: bool,
    max_texture_size_kb: i32,
) -> bool {
    let candidate = current_mip.wrapping_add(1);
    if candidate > maximum_mip {
        return false;
    }
    let shift = (candidate.wrapping_sub(base_mip) as u32) & 31;
    let width = base_width.wrapping_shl(shift);
    let height = base_height.wrapping_shl(shift);
    if !bypass_area_gate && projected_pixels * 4.0 < width.wrapping_mul(height) as f32 {
        return false;
    }
    let size_kb = (bits_per_pixel.wrapping_mul(width).wrapping_mul(height) as u32) >> 13;
    max_texture_size_kb == -1 || (size_kb as i32) <= max_texture_size_kb
}

/// Select and queue the next finer image mip as FUN_14030f3d0 does.
/// `eligibility_width/height` are the image record's +0x3c/+0x40 dimensions;
/// `upload_base_width/height` are its +0x4c/+0x50 dimensions used for the
/// queued byte estimate. `state.resident` is the base-mip index for the
/// projected-size test, while `state.queued + 1` is the candidate level.
///
/// The original aborts if the image already has an outstanding update
/// request. This function reports that invalid state as an error.
pub fn enqueue_next_mip_update(
    queue: &mut MipUpdateQueue,
    state: &mut MipResidency,
    image_token: u64,
    has_pending_update: bool,
    maximum_mip: i32,
    eligibility_width: i32,
    eligibility_height: i32,
    upload_base_width: i32,
    upload_base_height: i32,
    bits_per_pixel: i32,
    projected_pixels: f32,
    bypass_area_gate: bool,
    max_texture_size_kb: i32,
) -> Result<Option<u32>, String> {
    if has_pending_update {
        return Err("image already has a pending mip update".into());
    }

    let target_mip = state.queued.wrapping_add(1);
    if !next_mip_is_eligible(
        state.queued,
        maximum_mip,
        state.resident,
        eligibility_width,
        eligibility_height,
        bits_per_pixel,
        projected_pixels,
        bypass_area_gate,
        max_texture_size_kb,
    ) {
        return Ok(None);
    }

    let mut byte_estimate = mip_bytes(bits_per_pixel, upload_base_width, upload_base_height);
    let mut mip = target_mip;
    while mip < maximum_mip {
        byte_estimate = ((byte_estimate as i32) >> 2) as u32;
        mip = mip.wrapping_add(1);
    }
    let descriptor = MipUpdateDescriptor {
        image_token,
        target_mip,
        byte_estimate,
    };
    // FUN_14030f3d0 ignores FUN_14030c670's failure return and writes the
    // queued mip field afterward. Preserve that order even when the fixed
    // queue mode cannot grow and no descriptor is appended.
    let index = queue.push(descriptor);
    state.queued = target_mip;
    Ok(index)
}

fn word(bytes: &[u8], at: usize) -> Result<u32, String> {
    let value = bytes.get(at..at + 4).ok_or("short bimage7 header")?;
    Ok(u32::from_le_bytes([value[0], value[1], value[2], value[3]]))
}

fn decode_blocks(bytes: &[u8], width: u32, height: u32, bc7: bool) -> Result<RgbaImage, String> {
    if width == 0
        || height == 0
        || width > 4096
        || height > 4096
        || width % 4 != 0
        || height % 4 != 0
    {
        return Err(format!("unsupported texture dimensions {width}x{height}"));
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .ok_or("texture dimensions overflow")?;
    if bytes.len() != expected {
        return Err(format!(
            "unsupported texture payload: {} bytes for {width}x{height}",
            bytes.len()
        ));
    }
    let mut pixels = vec![0; expected * 4];
    let row_blocks = width as usize / 4;
    for by in 0..height as usize / 4 {
        for bx in 0..row_blocks {
            let start = (by * row_blocks + bx) * 16;
            let mut block = [0; 64];
            if bc7 {
                bcdec_rs::bc7(&bytes[start..start + 16], &mut block, 16);
            } else {
                bcdec_rs::bc3(&bytes[start..start + 16], &mut block, 16);
            }
            for row in 0..4 {
                let dest = ((by * 4 + row) * width as usize + bx * 4) * 4;
                pixels[dest..dest + 16].copy_from_slice(&block[row * 16..row * 16 + 16]);
            }
        }
    }
    Ok(RgbaImage {
        width,
        height,
        pixels,
    })
}

pub fn decode_bc7(bytes: &[u8]) -> Result<RgbaImage, String> {
    let mip = BimageMipResource::parse(bytes)?;
    decode_blocks(mip.payload, mip.width, mip.height, true)
}

/// Decode a separately stored mip only when its authored level matches the
/// request that selected the resource, as FUN_14030e840's filename does.
pub fn decode_bc7_mip(bytes: &[u8], requested_level: u32) -> Result<RgbaImage, String> {
    let mip = BimageMipResource::parse(bytes)?;
    if mip.mip_level != requested_level {
        return Err(format!(
            "bimage mip header level {} does not match requested level {requested_level}",
            mip.mip_level
        ));
    }
    decode_blocks(mip.payload, mip.width, mip.height, true)
}

fn inline_layout(bytes: &[u8], selected_mip: usize) -> Result<(u32, u32, usize, usize), String> {
    if bytes.get(0..3) != Some(b"BIM") {
        return Err("not a BIM image".into());
    }
    let (width, height) = block_aligned_extent(word(bytes, 0x18)?, word(bytes, 0x1c)?, 4)?;
    let mip_count = word(bytes, 0x2c)? as usize;
    if mip_count == 0 || mip_count > 16 {
        return Err("unsupported inline mip count".into());
    }
    if selected_mip >= mip_count {
        return Err("inline mip index exceeds image".into());
    }
    let mut at = 62usize;
    let mut selected = (0u32, 0u32, 0usize, 0usize);
    for mip in 0..mip_count {
        let mip_width = (width >> mip).max(1) as usize;
        let mip_height = (height >> mip).max(1) as usize;
        let size = mip_width
            .div_ceil(4)
            .checked_mul(mip_height.div_ceil(4))
            .and_then(|blocks| blocks.checked_mul(16))
            .ok_or("inline mip size overflow")?;
        if (word(bytes, at + 8)? as usize).div_ceil(4) != mip_width.div_ceil(4)
            || (word(bytes, at + 12)? as usize).div_ceil(4) != mip_height.div_ceil(4)
            || word(bytes, at + 16)? as usize != size
        {
            return Err(format!("inline mip {mip} header disagrees with dimensions"));
        }
        at = at.checked_add(20).ok_or("inline header offset overflow")?;
        if mip == selected_mip {
            selected = (mip_width as u32, mip_height as u32, at, size);
        }
        at = at.checked_add(size).ok_or("inline image size overflow")?;
    }
    if bytes.len() != at {
        return Err(format!(
            "unsupported inline image size: expected {at}, got {}",
            bytes.len()
        ));
    }
    Ok(selected)
}

pub fn decode_inline_bc7(bytes: &[u8]) -> Result<RgbaImage, String> {
    decode_inline_bc7_mip(bytes, 0)
}

pub fn decode_inline_bc7_mip(bytes: &[u8], mip: usize) -> Result<RgbaImage, String> {
    let (width, height, start, size) = inline_layout(bytes, mip)?;
    decode_blocks(&bytes[start..start + size], width, height, true)
}

/// Select an inline BC7 mip while retaining its compressed authored blocks.
pub fn compressed_inline_bc7_mip(bytes: &[u8], mip: usize) -> Result<CompressedBc7Mip<'_>, String> {
    let (width, height, start, size) = inline_layout(bytes, mip)?;
    let payload = &bytes[start..start + size];
    validate_bc7_payload(width, height, payload)?;
    Ok(CompressedBc7Mip {
        width,
        height,
        payload,
    })
}

/// Copy the complete authored inline BC7 pyramid in GPU mip order, from its
/// largest inline level to its smallest. The separate `_mipN` resources can
/// be prepended by the caller as higher-resolution levels arrive.
pub struct InlineBc7MipChain {
    pub width: u32,
    pub height: u32,
    pub mip_count: u32,
    pub payload: Vec<u8>,
}

pub fn compressed_inline_bc7_chain(bytes: &[u8]) -> Result<InlineBc7MipChain, String> {
    let mip_count = word(bytes, 0x2c)?;
    if mip_count == 0 || mip_count > 16 {
        return Err("unsupported inline mip count".into());
    }
    let first = compressed_inline_bc7_mip(bytes, 0)?;
    let mut payload = Vec::new();
    for index in 0..mip_count as usize {
        let mip = compressed_inline_bc7_mip(bytes, index)?;
        payload.extend_from_slice(mip.payload);
    }
    Ok(InlineBc7MipChain {
        width: first.width,
        height: first.height,
        mip_count,
        payload,
    })
}

pub fn decode_inline_bc3(bytes: &[u8]) -> Result<RgbaImage, String> {
    decode_inline_bc3_mip(bytes, 0)
}

pub fn decode_inline_bc3_mip(bytes: &[u8], mip: usize) -> Result<RgbaImage, String> {
    let (width, height, start, size) = inline_layout(bytes, mip)?;
    decode_blocks(&bytes[start..start + size], width, height, false)
}

/// Compare supported installed 2D inline storage with the serialized records.
/// Expected extents follow1402f4060's block rounding; expected bytes are the
/// actual member payloads, not a regenerated image or expanded colour data.
#[cfg(feature = "game")]
pub(crate) fn observe_inline_storage(base: &std::path::Path) -> Result<(), String> {
    let catalog = crate::archive::Catalog::open(base).map_err(|error| error.to_string())?;
    let mut count = 0;
    let mut padded = 0;
    let mut total_bytes = 0;
    for path in catalog.paths_with_suffix(".bimage7") {
        let prefix = catalog
            .read_prefix(&path, 62)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("missing BIM header {path}"))?;
        if word(&prefix, 8)? != 0 || word(&prefix, 52)? != 1 {
            continue;
        }
        let bytes = catalog
            .read(&path)
            .map_err(|error| error.to_string())?
            .ok_or("installed image missing")?;
        let header = BimageInfo::parse(&bytes)?;
        let block = header.format.block_width();
        let expected_width = header.width.div_ceil(block) * block;
        let expected_height = header.height.div_ceil(block) * block;
        let mut at = 62;
        let mut expected = blake3::Hasher::new();
        let mut payload_bytes = 0;
        for level in 0..header.mip_count {
            let size = word(&bytes, at + 16)? as usize;
            let end = at
                .checked_add(20)
                .and_then(|start| start.checked_add(size))
                .ok_or("inline source extent overflow")?;
            let payload = bytes
                .get(at + 20..end)
                .ok_or("truncated installed mip payload")?;
            if word(&bytes, at)? != level {
                return Err(format!("installed mip ordering differs: {path}"));
            }
            expected.update(payload);
            payload_bytes += size;
            at = end;
        }
        if at != bytes.len() {
            return Err(format!("installed 2D mip records leave a tail: {path}"));
        }
        let mut actual = blake3::Hasher::new();
        let storage = visit_inline_mips(&bytes, |_, mip| {
            actual.update(mip.payload);
        })
        .map_err(|error| format!("{path}: {error}"))?;
        if storage.width != expected_width
            || storage.height != expected_height
            || storage.format != header.format
            || storage.mip_count != header.mip_count
            || actual.finalize() != expected.finalize()
        {
            return Err(format!(
                "inline storage differs from installed records: {path}"
            ));
        }
        if (storage.width, storage.height) != (header.width, header.height) {
            padded += 1;
            eprintln!("INLINE_STORAGE_PADDED path={path} logical={}x{} storage={}x{} format={:?} mips={} bytes={payload_bytes} signature={}",
                header.width, header.height, storage.width, storage.height, storage.format,
                storage.mip_count, actual.finalize());
        }
        total_bytes += payload_bytes;
        count += 1;
    }
    eprintln!(
        "INLINE_STORAGE_INVENTORY images={count} padded={padded} payload_bytes={total_bytes}"
    );
    if count == 0 {
        return Err("no installed 2D inline images were observed".into());
    }
    Ok(())
}

/// Observe the actual installed layered payloads through their production
/// readers. Expected bytes/order come from serialized records and1402d2740.
#[cfg(feature = "game")]
pub(crate) fn observe_layered_storage(base: &std::path::Path) -> Result<(), String> {
    let catalog = crate::archive::Catalog::open(base).map_err(|error| error.to_string())?;
    let mut counts = [0usize; 3];
    let mut single_cubes = 0;
    let mut total_bytes = 0usize;
    for path in catalog.paths_with_suffix(".bimage7") {
        let prefix = catalog
            .read_prefix(&path, 62)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("missing BIM header {path}"))?;
        let kind = word(&prefix, 8)?;
        let layers = word(&prefix, 52)?;
        if kind == 0 && layers == 1 {
            continue;
        }
        if kind > 2 {
            return Err(format!("unrecognized installed BIM kind {kind}: {path}"));
        }
        let bytes = catalog
            .read(&path)
            .map_err(|error| error.to_string())?
            .ok_or("installed image missing")?;
        let header = BimageInfo::parse(&bytes)?;
        let depth = word(&bytes, 40)?;
        let faces = if kind == 2 && layers == 1 { 6 } else { layers };
        let mut at = 62usize;
        let mut expected = blake3::Hasher::new();
        let mut payload_bytes = 0;
        for level in 0..header.mip_count {
            let slices = if kind == 1 {
                (depth >> level).max(1)
            } else {
                faces
            };
            for slice in 0..slices {
                let size = word(&bytes, at + 16)? as usize;
                let end = at
                    .checked_add(20)
                    .and_then(|start| start.checked_add(size))
                    .ok_or("layered source extent overflow")?;
                let payload = bytes
                    .get(at + 20..end)
                    .ok_or("truncated installed layered payload")?;
                if word(&bytes, at)? != level || word(&bytes, at + 4)? != slice {
                    return Err(format!("installed layered record ordering differs: {path}"));
                }
                expected.update(payload);
                payload_bytes += size;
                at = end;
            }
        }
        if at != bytes.len() {
            return Err(format!("installed layered records leave a tail: {path}"));
        }
        let expected = expected.finalize();
        let (info, payload) = match kind {
            0 => {
                let chain = compressed_inline_array_owned(bytes)
                    .map_err(|error| format!("{path}: {error}"))?;
                if chain.layers != layers {
                    return Err(format!("array layer count changed: {path}"));
                }
                (chain.info, chain.payload)
            }
            1 => {
                let chain = compressed_inline_volume_owned(bytes)
                    .map_err(|error| format!("{path}: {error}"))?;
                if chain.depth != depth {
                    return Err(format!("volume depth changed: {path}"));
                }
                (chain.info, chain.payload)
            }
            _ => {
                let chain = compressed_inline_cube_owned(bytes)
                    .map_err(|error| format!("{path}: {error}"))?;
                (chain.info, chain.payload)
            }
        };
        if info != header || payload.len() != payload_bytes || blake3::hash(&payload) != expected {
            return Err(format!(
                "layered storage differs from installed records: {path}"
            ));
        }
        if kind == 2 && layers == 1 {
            single_cubes += 1;
            eprintln!("LAYERED_STORAGE_SINGLE_CUBE path={path} mips={} bytes={payload_bytes} signature={expected}", header.mip_count);
        }
        counts[kind as usize] += 1;
        total_bytes += payload_bytes;
    }
    eprintln!("LAYERED_STORAGE_INVENTORY arrays={} volumes={} cubes={} single_cubes={single_cubes} payload_bytes={total_bytes}", counts[0], counts[1], counts[2]);
    if counts.iter().any(|count| *count == 0) {
        return Err("installed layered image inventory incomplete".into());
    }
    Ok(())
}
