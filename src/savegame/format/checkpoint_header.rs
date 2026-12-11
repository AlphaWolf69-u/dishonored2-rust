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
    pub map_count: u32,
    pub compatibility_flags: u32,
    pub extension_version: u32,
}

impl Header {
    pub const MAGIC: u32 = 0x534b_5241; // `ARKS` little endian
    pub const SIZE: usize = 0x4c;

    pub fn encode_prefix(&self) -> [u8; Self::SIZE] {
        let mut bytes = [0u8; Self::SIZE];
        bytes[0..4].copy_from_slice(&self.magic.to_be_bytes());
        bytes[4..8].copy_from_slice(&self.savegame_version.to_be_bytes());
        bytes[8..12].copy_from_slice(&self.game_version.to_be_bytes());
        bytes[16..20].copy_from_slice(&self.build_flags.to_be_bytes());
        bytes[60..64].copy_from_slice(&self.map_count.to_be_bytes());
        bytes[64..68].copy_from_slice(&self.compatibility_flags.to_be_bytes());
        bytes[72..76].copy_from_slice(&self.extension_version.to_be_bytes());
        bytes
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < Self::SIZE {
            return Err("checkpoint stream header is truncated".into());
        }
        let little = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) == Self::MAGIC;
        let word = |offset| {
            let raw = bytes[offset..offset + 4].try_into().unwrap();
            if little {
                u32::from_le_bytes(raw)
            } else {
                u32::from_be_bytes(raw)
            }
        };
        let header = Self {
            magic: word(0),
            savegame_version: word(4),
            game_version: word(8),
            build_flags: word(16),
            map_count: word(60),
            compatibility_flags: word(64),
            extension_version: if bytes.len() >= 0x4c { word(72) } else { 0 },
        };
        if header.magic != Self::MAGIC {
            return Err(format!(
                "checkpoint stream magic {:#x} is not ARKS",
                header.magic
            ));
        }
        if !(11..=54).contains(&header.savegame_version) {
            return Err(format!(
                "unsupported native savegameVersion {}",
                header.savegame_version
            ));
        }
        if header.savegame_version != 54 {
            return Err(format!(
                "native savegameVersion {} is older than current 54",
                header.savegame_version
            ));
        }
        Ok(header)
    }
}
