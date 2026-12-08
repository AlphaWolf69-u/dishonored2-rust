//! Native save-thread raw DEFLATE stream primitive.
//!
//! The save thread feeds fixed uncompressed blocks to one raw DEFLATE stream;
//! the stream framing/checksum wrapper is owned separately by the physical
//! save-file processor. `zlib_header=false` matches the native raw stream.
use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};

pub fn compress(input: &[u8]) -> Result<Vec<u8>, String> {
    let mut compressor = Compress::new(Compression::best(), false);
    let mut output = Vec::new();
    let status = compressor
        .compress_vec(input, &mut output, FlushCompress::Finish)
        .map_err(|error| format!("native save compression failed: {error}"))?;
    if status != Status::StreamEnd {
        return Err("native save compression did not reach stream end".into());
    }
    Ok(output)
}

pub fn decompress(input: &[u8], expected_size: usize) -> Result<Vec<u8>, String> {
    let mut decompressor = Decompress::new(false);
    let mut output = Vec::with_capacity(expected_size);
    let status = decompressor
        .decompress_vec(input, &mut output, FlushDecompress::Finish)
        .map_err(|error| format!("native save decompression failed: {error}"))?;
    if status != Status::StreamEnd {
        return Err("native save decompression did not reach stream end".into());
    }
    if output.len() != expected_size {
        return Err(format!(
            "native save decompressed {} bytes, expected {expected_size}",
            output.len()
        ));
    }
    Ok(output)
}
