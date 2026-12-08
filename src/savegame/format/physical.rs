//! Physical checkpoint processor boundary.
//!
//! The native save thread feeds 0x10000-byte tasks into one raw compressor;
//! compression state continues across tasks. This module owns that stream
//! boundary while the exact native file-frame/checksum wrapper remains explicit
//! and separate.
use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};

pub const INPUT_BLOCK: usize = 0x10000;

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
