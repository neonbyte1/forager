//! The save slots a player can pick from.

use std::fs;
use std::path::{Path, PathBuf};

use forager_save::{SaveFile, Value};

use crate::slot::{GAME_FILE, GLOBALS};

/// Slot folders are this followed by their number.
const SLOT_PREFIX: &str = "saveData";

/// A slot and what to tell it apart by.
#[derive(Debug, PartialEq)]
pub struct SlotInfo {
    pub number: u32,
    /// The original game's folder, which is only read.
    pub source: PathBuf,
    /// Where progress goes.
    pub progress: PathBuf,
    /// Whether it has been played here, so that `progress` is what loads.
    pub continued: bool,
    pub coins: u64,
    pub level: i32,
    pub lands: u32,
}

/// The slots in `saves`, by number, each with its progress below `progress`. Slots
/// that cannot be read are left out.
pub fn slots(saves: &Path, progress: &Path) -> Vec<SlotInfo> {
    let Ok(folders) = fs::read_dir(saves) else {
        return Vec::new();
    };
    let mut slots: Vec<SlotInfo> = folders
        .filter_map(|entry| {
            let name = entry.ok()?.file_name();
            let name = name.to_str()?;
            let number = name.strip_prefix(SLOT_PREFIX)?.parse().ok()?;

            slot(number, saves.join(name), progress.join(name))
        })
        .collect();

    slots.sort_by_key(|slot| slot.number);

    slots
}

fn slot(number: u32, source: PathBuf, progress: PathBuf) -> Option<SlotInfo> {
    let continued = progress.join(GAME_FILE).exists();
    let folder = if continued { &progress } else { &source };
    let save = SaveFile::parse(&fs::read(folder.join(GAME_FILE)).ok()?).ok()?;
    let globals = save.chunk(GLOBALS)?.fields();
    let coins = save.value(globals, "Coins").and_then(crate::slot::number)?;
    let Some(&Value::I32(level)) = save.value(globals, "PlayerLevel") else {
        return None;
    };
    let Some(Value::Bits { bytes, .. }) = save.value(globals, "LandsOwned") else {
        return None;
    };
    let lands = bytes.iter().map(|byte| byte.count_ones()).sum();

    Some(SlotInfo {
        number,
        source,
        progress,
        continued,
        coins: coins as u64,
        level,
        lands,
    })
}

#[cfg(test)]
mod tests;
