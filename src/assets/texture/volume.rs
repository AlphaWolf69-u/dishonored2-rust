//! BIM volume records: mip-major, then Z slices, with a two-dimensional
//! payload header for each slice. Installed colour cubes use this layout.
use std::ops::Range;

use super::{compact_payload_ranges, compressed_mip, word, BimageInfo};

pub struct InlineVolumeChain {
    pub info: BimageInfo,
    pub depth: u32,
    pub payload: Vec<u8>,
}

pub fn compressed_inline_volume(bytes: &[u8]) -> Result<InlineVolumeChain, String> {
    let mut payload = Vec::new();
    let (info, depth) =
        visit_volume_slices(bytes, |range| payload.extend_from_slice(&bytes[range]))?;
    Ok(InlineVolumeChain {
        info,
        depth,
        payload,
    })
}

/// Reuse the installed member allocation for the contiguous upload payload.
/// The uploader needs the slice bytes in their authored order without headers.
pub fn compressed_inline_volume_owned(bytes: Vec<u8>) -> Result<InlineVolumeChain, String> {
    let mut ranges = Vec::new();
    let (info, depth) = visit_volume_slices(&bytes, |range| ranges.push(range))?;
    let payload = compact_payload_ranges(bytes, &ranges);
    Ok(InlineVolumeChain {
        info,
        depth,
        payload,
    })
}

fn visit_volume_slices(
    bytes: &[u8],
    mut visit: impl FnMut(Range<usize>),
) -> Result<(BimageInfo, u32), String> {
    let info = BimageInfo::parse(bytes)?;
    // +32/+36 retain width/height fields; +40 is slice depth. Cubic colour
    // LUTs mask that distinction, while installed256x256x64 FX volumes do not.
    let depth = word(bytes, 40)?;
    if word(bytes, 8)? != 1
        || word(bytes, 52)? != 1
        || info.width == 0
        || info.height == 0
        || depth == 0
        || !(1..=16).contains(&info.mip_count)
    {
        return Err("invalid BIM volume descriptor".into());
    }
    let records: u64 = (0..info.mip_count)
        .map(|m| u64::from((depth >> m).max(1)))
        .sum();
    if records > bytes.len().saturating_sub(62) as u64 / 20 {
        return Err("truncated BIM volume slice records".into());
    }
    let mut at = 62usize;
    for level in 0..info.mip_count {
        let width = (info.width >> level).max(1);
        let height = (info.height >> level).max(1);
        for slice in 0..(depth >> level).max(1) {
            let start = at.checked_add(20).ok_or("volume slice record overflow")?;
            let header = bytes
                .get(at..start)
                .ok_or("truncated volume slice header")?;
            let size = word(header, 16)? as usize;
            let end = start
                .checked_add(size)
                .ok_or("volume slice record overflow")?;
            let record = bytes.get(at..end).ok_or("truncated volume slice payload")?;
            let mip = compressed_mip(record, level, info.format)?;
            if word(record, 4)? != slice || (mip.width, mip.height) != (width, height) {
                return Err("volume slice/mip descriptor mismatch".into());
            }
            visit(start..end);
            at = end;
        }
    }
    if at != bytes.len() {
        return Err("volume mip chain size mismatch".into());
    }
    Ok((info, depth))
}
