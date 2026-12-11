//! Native save chunk discovery and opaque payload retention.
//!
//! The checkpoint serializer stream is deliberately opaque until its native
//! framing/compression registry is recovered. This module owns discovery and
//! exact byte retention so callers cannot accidentally replace it with a
//! guessed payload format.
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct Chunk {
    pub path: PathBuf,
    pub bytes: Vec<u8>,
}

impl Chunk {
    pub fn checkpoint(slot: &Path) -> Result<Self, String> {
        let path = slot.join("checkpoint.dat");
        let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        if bytes.is_empty() {
            return Err(format!("{}: native checkpoint is empty", path.display()));
        }
        Ok(Self { path, bytes })
    }

    /// Decode the native physical wrapper into its in-memory ARKS stream.
    /// Component sections remain typed/opaque until their owner serializers are
    /// mapped; this function is still useful for validating the outer chain.
    pub fn decode_native(&self) -> Result<Vec<u8>, String> {
        crate::savegame::format::outer::decode_checkpoint(&self.path)
    }
}
