//! Native `game.details` validation and writing facade.
use std::{collections::BTreeMap, path::Path};

pub type Details = BTreeMap<String, String>;

pub fn read(path: &Path) -> Result<Details, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let values = crate::gameplay::save_list::parse_details(&bytes)
        .ok_or_else(|| format!("{}: malformed details dictionary", path.display()))?;
    let stored = values
        .get("fileChecksum")
        .or_else(|| values.get("checksum"))
        .and_then(|value| value.parse::<i32>().ok())
        .ok_or_else(|| format!("{}: details checksum missing", path.display()))?
        as u32;
    if crate::gameplay::save_list::checksum(&values) != stored {
        return Err(format!("{}: details checksum mismatch", path.display()));
    }
    Ok(values)
}

pub fn write(path: &Path, values: &Details) -> Result<(), String> {
    crate::gameplay::save_list::write_details(path, values)
}
