//! Native `game.details` validation and writing facade.
use std::{collections::BTreeMap, path::Path};

pub type Details = BTreeMap<String, String>;

pub fn read(path: &Path) -> Result<Details, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut values = Details::new();
    for raw in bytes.split(|byte| *byte == b'\n') {
        let line = String::from_utf8_lossy(raw).trim().to_owned();
        if line.is_empty() {
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| format!("{}: malformed details line", path.display()))?;
        if values
            .insert(key.trim().to_owned(), value.trim().to_owned())
            .is_some()
        {
            return Err(format!("{}: duplicate details key {key}", path.display()));
        }
    }
    let checksum = values
        .get("fileChecksum")
        .or_else(|| values.get("checksum"))
        .ok_or_else(|| format!("{}: details checksum missing", path.display()))?
        .parse::<u32>()
        .map_err(|_| format!("{}: details checksum malformed", path.display()))?;
    let expected = values
        .iter()
        .filter(|(key, _)| key.as_str() != "fileChecksum" && key.as_str() != "checksum")
        .fold(flate2::Crc::new(), |mut crc, (key, value)| {
            crc.update(key.as_bytes());
            crc.update(value.as_bytes());
            crc
        })
        .sum();
    if checksum != expected {
        return Err(format!("{}: details checksum mismatch", path.display()));
    }
    Ok(values)
}

pub fn write(path: &Path, values: &Details) -> Result<(), String> {
    crate::gameplay::save_list::write_details(path, values)
}
