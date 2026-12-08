//! Native slot file operations whose payload remains opaque.
use std::path::Path;

pub fn clone_slot(source: &Path, destination: &Path, slot_type: i32) -> Result<(), String> {
    if destination.exists() {
        return Err(format!(
            "native save replacement target exists: {}",
            destination.display()
        ));
    }
    let source_document = crate::savegame::document::Slot::read(source)?;
    std::fs::create_dir_all(destination).map_err(|error| error.to_string())?;
    let result = (|| {
        for entry in std::fs::read_dir(source).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            if entry
                .file_type()
                .map_err(|error| error.to_string())?
                .is_file()
            {
                std::fs::copy(entry.path(), destination.join(entry.file_name()))
                    .map_err(|error| error.to_string())?;
            }
        }
        let mut details = source_document.header.values;
        details.insert("slotType".into(), slot_type.to_string());
        crate::savegame::format::details::write(&destination.join("game.details"), &details)
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(destination);
    }
    result
}
