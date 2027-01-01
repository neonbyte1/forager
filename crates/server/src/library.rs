//! The save slots a player can pick from.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::{fs, io};

use forager_save::config::{Secret, Secrets};
use forager_save::{SaveFile, Value};
use forager_sim::Leniency;

use crate::slot::{GAME_FILE, GLOBALS};

const SECRETS_FILE: &str = "secretSettings.ini";

/// Slot folders are this followed by their number.
const SLOT_PREFIX: &str = "saveData";
/// A folder below the progress that nothing makes.
const NOWHERE: &str = "no-originals";
/// Marks a slot of the original's as deleted here, beside where its progress was.
const DELETED: &str = "deleted";

/// A slot and what to tell it apart by.
#[derive(Debug, PartialEq)]
pub struct SlotInfo {
    pub number: u32,
    /// The original game's folder, which is only read. A slot begun here has
    /// nothing there.
    pub source: PathBuf,
    /// Where progress goes.
    pub progress: PathBuf,
    /// Whether it has been played here, so that `progress` is what loads.
    pub continued: bool,
    pub coins: u64,
    pub level: u32,
    pub lands: u32,
    /// The kind of game, as `GameMode` numbers them.
    pub mode: u8,
    pub cheats: bool,
    /// No cheat or mod has touched it.
    pub pure: bool,
    /// Ticks it has been played.
    pub playtime: u32,
    /// Seconds since 1970 when it was last saved.
    pub timestamp: u32,
}

/// The slots in `saves` and those begun below `progress`, the last saved first.
/// Slots that cannot be read, or were deleted here, are left out.
pub fn slots(saves: Option<&Path>, progress: &Path) -> Vec<SlotInfo> {
    // Without the original's folder, its paths are ones that hold nothing.
    let originals = saves.map_or_else(|| progress.join(NOWHERE), Path::to_path_buf);
    let numbers: BTreeSet<u32> = numbers(&originals)
        .into_iter()
        .chain(numbers(progress))
        .collect();
    let mut slots: Vec<SlotInfo> = numbers
        .into_iter()
        .filter(|number| {
            let slot = progress.join(format!("{SLOT_PREFIX}{number}"));

            !slot.with_extension(DELETED).exists()
        })
        .filter_map(|number| {
            let name = format!("{SLOT_PREFIX}{number}");

            slot(number, originals.join(&name), progress.join(name))
        })
        .collect();

    slots.sort_by_key(|slot| (std::cmp::Reverse(slot.timestamp), slot.number));

    slots
}

/// `SaveDelete`: removes what was played here. The original's folder is only read,
/// so a slot that lies there is hidden instead.
pub fn delete_slot(slot: &SlotInfo) -> io::Result<()> {
    if slot.progress.exists() {
        fs::remove_dir_all(&slot.progress)?;
    }

    if slot.source.join(GAME_FILE).exists() {
        if let Some(progress) = slot.progress.parent() {
            fs::create_dir_all(progress)?;
        }

        fs::write(slot.progress.with_extension(DELETED), [])?;
    }

    Ok(())
}

fn numbers(folder: &Path) -> Vec<u32> {
    let Ok(folders) = fs::read_dir(folder) else {
        return Vec::new();
    };

    folders
        .filter_map(|entry| {
            let name = entry.ok()?.file_name();

            name.to_str()?.strip_prefix(SLOT_PREFIX)?.parse().ok()
        })
        .collect()
}

fn slot(number: u32, source: PathBuf, progress: PathBuf) -> Option<SlotInfo> {
    let continued = progress.join(GAME_FILE).exists();
    let folder = if continued { &progress } else { &source };
    let save = SaveFile::parse(&fs::read(folder.join(GAME_FILE)).ok()?).ok()?;
    let globals = save.chunk(GLOBALS)?.fields();
    let coins = save.value(globals, "Coins").and_then(crate::slot::number)?;
    let Some(&Value::U32(level)) = save.value(globals, "PlayerLevel") else {
        return None;
    };
    let Some(Value::Bits { bytes, .. }) = save.value(globals, "LandsOwned") else {
        return None;
    };
    let lands = bytes.iter().map(|byte| byte.count_ones()).sum();
    let number_of = |name| match save.value(globals, name) {
        Some(&Value::U32(value)) => value,
        Some(&Value::U8(value)) => value.into(),
        _ => 0,
    };
    let flag = |name, missing| match save.value(globals, name) {
        Some(&Value::Bool(value)) => value != 0,
        _ => missing,
    };

    Some(SlotInfo {
        number,
        source,
        progress,
        continued,
        coins: coins as u64,
        level,
        lands,
        mode: u8::try_from(number_of("GameMode")).unwrap_or(0),
        cheats: flag("CheatsEnabled", false),
        pure: flag("Pure", true),
        playtime: number_of("Playtime"),
        timestamp: number_of("Timestamp"),
    })
}

#[cfg(test)]
mod tests;

/// The mercies of the `secretSettings.ini` that lies beside the original's slots,
/// for a server without settings of its own.
pub fn leniency(slot: &Path) -> Leniency {
    let secrets = slot
        .parent()
        .and_then(|saves| fs::read_to_string(saves.join(SECRETS_FILE)).ok())
        .map_or_else(Secrets::default, |text| Secrets::parse(&text));

    Leniency {
        animals: secrets.on(Secret::InvulnerableAnimals),
        bridges: secrets.on(Secret::InvulnerableBridges),
    }
}
