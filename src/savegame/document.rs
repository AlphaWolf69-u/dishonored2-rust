//! Validated native save slot document.
use std::path::{Path, PathBuf};

use crate::gameplay::save_list::Header;

#[derive(Debug)]
pub struct Slot {
    pub root: PathBuf,
    pub header: Header,
    pub checkpoint: Vec<u8>,
}

impl Slot {
    /// Read one native slot without interpreting its gameplay serializer stream.
    /// The opaque checkpoint remains byte-for-byte available to the future
    /// serializer owner instead of being replaced by a guessed snapshot.
    pub fn read(root: &Path) -> Result<Self, String> {
        let header_path = root.join("game.details");
        let header = crate::savegame::format::details::read(&header_path)?;
        let checkpoint = std::fs::read(root.join("checkpoint.dat"))
            .map_err(|error| format!("{}: {error}", root.display()))?;
        let name = root
            .file_name()
            .ok_or("native save slot has no directory name")?
            .to_string_lossy()
            .into_owned();
        let time = std::fs::metadata(&header_path)
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| modified.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |duration| duration.as_secs() as i64);
        Ok(Self {
            root: root.to_owned(),
            header: Header {
                name,
                time,
                values: header,
                corrupted: false,
            },
            checkpoint,
        })
    }
}
