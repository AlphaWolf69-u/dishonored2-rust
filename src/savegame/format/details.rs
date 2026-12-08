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

#[derive(Clone, Debug)]
pub struct SlotFields<'a> {
    pub difficulty: i32,
    pub map_desc: i32,
    pub chaos_level: i32,
    pub character: i32,
    pub mission: i32,
    pub chapter: i32,
    pub slot_type: i32,
    pub map_name: &'a str,
    pub game_version: i32,
    pub savegame_version: i32,
    pub play_time: i32,
    pub date: i32,
    pub screenshot: bool,
}

/// The fields written by FUN_1406583f0, before the native CRC field.
pub fn slot_values(fields: &SlotFields<'_>) -> Result<Details, String> {
    let mut values = Details::new();
    for (key, value) in [
        ("difficulty", fields.difficulty.to_string()),
        ("mapDesc", fields.map_desc.to_string()),
        ("chaosLevel", fields.chaos_level.to_string()),
        ("character", fields.character.to_string()),
        ("mission", fields.mission.to_string()),
        ("chapter", fields.chapter.to_string()),
        ("slotType", fields.slot_type.to_string()),
        ("mapName", fields.map_name.to_owned()),
        ("gameVersion", fields.game_version.to_string()),
        ("savegameVersion", fields.savegame_version.to_string()),
        ("time", fields.play_time.to_string()),
        ("date", fields.date.to_string()),
    ] {
        values.insert(key.to_owned(), value);
    }
    if fields.screenshot {
        values.insert("screenshot".into(), "screenshot.png".into());
    }
    Ok(values)
}
