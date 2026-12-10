//! Native save-thread compressor chain.
//!
//! FUN_1400d6140 constructs Arithmetic as the outer bitstream and
//! LZSS_ByteAligned as the inner block stream. The two stages are deliberately
//! exposed separately because checkpoint.dat's surrounding file records select
//! per-section lengths before the chain is invoked.

pub fn decode(
    compressed: &[u8],
    arithmetic_bytes: usize,
    decoded_bytes: usize,
) -> Result<Vec<u8>, String> {
    let lzss_stream = super::arithmetic::decode(compressed, arithmetic_bytes)?;
    super::lzss::decode(&lzss_stream, decoded_bytes)
}
