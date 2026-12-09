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

/// Write a slot once a native ARKS stream has been produced by the component
/// serializer. This function performs the physical stream transform and native
/// metadata write; it refuses to invent missing serializer sections.
pub fn write_stream(
    destination: &Path,
    stream: &[u8],
    details: &crate::savegame::format::details::Details,
) -> Result<(), String> {
    if destination.exists() {
        return Err("native save replacement target exists".into());
    }
    crate::savegame::format::checkpoint_stream::Stream::parse(stream)
        .map_err(|error| format!("native ARKS checkpoint validation failed: {error}"))?;
    let physical = crate::savegame::format::physical::compress_frames(
        stream,
        crate::savegame::format::physical::COMPRESSED_FRAME,
        true,
    )?;
    std::fs::create_dir_all(destination).map_err(|error| error.to_string())?;
    let result = (|| {
        std::fs::write(destination.join("checkpoint.dat"), physical)
            .map_err(|error| error.to_string())?;
        crate::savegame::format::details::write(&destination.join("game.details"), details)
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(destination);
    }
    result
}
