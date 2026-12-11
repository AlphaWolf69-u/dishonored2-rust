//! Outer native checkpoint file record prefix.
//!
//! `idSaveGameThread::Save` writes an integrity word before each physical file;
//! checkpoint.dat's first word is MD5_BlockChecksum over the remaining bytes.
//! The next native record word is retained as a physical stream prefix rather
//! than interpreted as a guessed serializer field.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prefix {
    pub checksum: u32,
    pub payload_word: u32,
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
            payload_word: u32::from_be_bytes(bytes[4..8].try_into().unwrap()),
        })
    }
}
