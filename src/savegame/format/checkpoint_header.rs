//! Native in-memory checkpoint stream header.
//!
//! The physical `checkpoint.dat` transform is not decoded here. This parser is
//! used for native serializer buffers before the save processor transforms them.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub magic: u32,
    pub savegame_version: u32,
    pub game_version: u32,
    pub build_flags: u32,
}

impl Header {
    pub const MAGIC: u32 = 0x534b_5241; // `ARKS` little endian
    pub const SIZE: usize = 0x4c;

    pub fn encode_prefix(&self) -> [u8; Self::SIZE] {
        let mut bytes = [0u8; Self::SIZE];
        bytes[0..4].copy_from_slice(&self.magic.to_le_bytes());
        bytes[4..8].copy_from_slice(&self.savegame_version.to_le_bytes());
        bytes[8..12].copy_from_slice(&self.game_version.to_le_bytes());
        bytes[12..16].copy_from_slice(&self.build_flags.to_le_bytes());
        bytes
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < Self::SIZE {
            return Err("checkpoint stream header is truncated".into());
        }
        let word = |offset| u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
        let header = Self {
            magic: word(0),
            savegame_version: word(4),
            game_version: word(8),
            build_flags: word(12),
        };
        if header.magic != Self::MAGIC {
            return Err(format!(
                "checkpoint stream magic {:#x} is not ARKS",
                header.magic
            ));
        }
        Ok(header)
    }
}
