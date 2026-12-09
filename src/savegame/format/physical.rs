//! Physical checkpoint processor boundary.
//!
//! The native save thread feeds 0x10000-byte tasks into one raw compressor;
//! compression state continues across tasks. This module owns that stream
//! boundary while the exact native file-frame/checksum wrapper remains explicit
//! and separate.
use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};

pub const INPUT_BLOCK: usize = 0x10000;
pub const UNCOMPRESSED_BLOCK: usize = 256 * 1024;
pub const COMPRESSED_FRAME: usize = 128 * 1024;


/// Split one raw stream into native fixed-capacity output frames. The caller
/// supplies the capacity recovered for its engine build; no build-specific
/// default is guessed here.
pub fn frame_stream(
    compressed: &[u8],
    capacity: usize,
    checksums: bool,
) -> Result<Vec<u8>, String> {
    if capacity == 0 {
        return Err("checkpoint frame capacity is zero".into());
    }
    let checksum_bytes = if checksums { 4 } else { 0 };
    if capacity <= checksum_bytes {
        return Err("checkpoint frame capacity is too small".into());
    }
    let payload_capacity = capacity - checksum_bytes;
    let mut output = Vec::new();
    for payload in compressed.chunks(payload_capacity) {
        output.extend_from_slice(payload);
        if checksums {
            output.extend_from_slice(
                &crate::savegame::format::md5_checksum::block_checksum(payload).to_le_bytes(),
            );
        }
    }
    Ok(output)
}

pub fn compress_stream(input: &[u8]) -> Result<Vec<u8>, String> {
    let mut compressor = Compress::new(Compression::best(), false);
    let mut output = Vec::new();
    for (index, block) in input.chunks(INPUT_BLOCK).enumerate() {
        let flush = if (index + 1) * INPUT_BLOCK >= input.len() {
            FlushCompress::Finish
        } else {
            FlushCompress::None
        };
        let status = compressor
            .compress_vec(block, &mut output, flush)
            .map_err(|error| format!("checkpoint block {index} compression: {error}"))?;
        if flush == FlushCompress::Finish && status != Status::StreamEnd {
            return Err("checkpoint stream did not finish".into());
        }
    }
    if input.is_empty() {
        compressor
            .compress_vec(&[], &mut output, FlushCompress::Finish)
            .map_err(|error| format!("empty checkpoint compression: {error}"))?;
    }
    Ok(output)
}

pub fn compress_frames(
    input: &[u8],
    frame_capacity: usize,
    checksums: bool,
) -> Result<Vec<u8>, String> {
    frame_stream(&compress_stream(input)?, frame_capacity, checksums)
}

pub fn decompress_frames(
    input: &[u8],
    frame_capacity: usize,
    checksums: bool,
    expected: usize,
) -> Result<Vec<u8>, String> {
    if frame_capacity == 0 {
        return Err("checkpoint frame capacity is zero".into());
    }
    let trailer = if checksums { 4 } else { 0 };
    if frame_capacity <= trailer {
        return Err("checkpoint frame capacity is too small".into());
    }
    let mut compressed = Vec::new();
    let mut cursor = 0usize;
    while cursor < input.len() {
        let remaining = input.len() - cursor;
        let frame_len = remaining.min(frame_capacity);
        if checksums && frame_len < 4 {
            return Err("checkpoint checksum trailer is truncated".into());
        }
        let frame = &input[cursor..cursor + frame_len];
        let payload = if checksums {
            &frame[..frame.len() - 4]
        } else {
            frame
        };
        if checksums {
            let stored = u32::from_le_bytes(frame[frame.len() - 4..].try_into().unwrap());
            let actual = crate::savegame::format::md5_checksum::block_checksum(payload);
            if stored != actual {
                return Err("checkpoint frame checksum mismatch".into());
            }
        }
        compressed.extend_from_slice(payload);
        cursor += frame_len;
    }
    decompress_stream(&compressed, expected)
}

pub fn decompress_stream(input: &[u8], expected: usize) -> Result<Vec<u8>, String> {
    let mut decompressor = Decompress::new(false);
    let mut output = Vec::with_capacity(expected);
    let status = decompressor
        .decompress_vec(input, &mut output, FlushDecompress::Finish)
        .map_err(|error| format!("checkpoint stream decompression: {error}"))?;
    if status != Status::StreamEnd || output.len() != expected {
        return Err(format!(
            "checkpoint stream output mismatch: {} bytes",
            output.len()
        ));
    }
    Ok(output)
}
