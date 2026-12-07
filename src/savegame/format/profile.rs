//! Native `profile.bin` pair payload facade.
use std::{collections::BTreeMap, path::Path};

pub type Profile = BTreeMap<String, String>;

pub fn read(savegame: &Path) -> Option<Profile> {
    crate::gameplay::save_list::read_profile(savegame)
}

pub fn write(savegame: &Path, values: &Profile) -> Result<(), String> {
    crate::gameplay::save_list::write_profile(savegame, values)
}
