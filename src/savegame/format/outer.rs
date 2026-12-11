//! Outer native checkpoint file record prefix and decode pipeline.
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prefix {
    pub checksum: u32,
    pub uncompressed_size: u32,
}

impl Prefix {
    pub const SIZE: usize = 8;
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < Self::SIZE {
            return Err("checkpoint outer prefix truncated".into());
        }
        let checksum = u32::from_le_bytes(bytes[..4].try_into().unwrap());
        let actual = crate::savegame::format::md5_checksum::block_checksum(&bytes[4..]);
        if checksum != actual {
            return Err("checkpoint outer MD5_BlockChecksum mismatch".into());
        }
        Ok(Self {
            checksum,
            processor_word: u32::from_be_bytes(bytes[4..8].try_into().unwrap()),
        })
    }
}

/// Diagnostic probe only: the exact disk record boundary is not yet proven.
/// Do not use this as a general native-load decoder until the processor's
/// remaining length/type words are recovered.
pub fn decode_checkpoint(path: &Path) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let _prefix = Prefix::parse(&bytes)?;
    let arithmetic = crate::savegame::format::arithmetic::decode_available(&bytes[4..])?;
    let decoded =
        if arithmetic.len() % 2 == 0 && arithmetic.chunks_exact(2).all(|word| word[0] == 0) {
            arithmetic
                .chunks_exact(2)
                .map(|word| word[1])
                .collect::<Vec<_>>()
        } else {
            arithmetic
        };
    let marker = decoded
        .windows(4)
        .position(|bytes| bytes == b"ARKS")
        .ok_or("native ARKS marker absent after outer decode")?;
    Ok(decoded[marker..].to_vec())
}
