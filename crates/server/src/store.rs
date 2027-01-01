//! Where a world's progress is written: a slot folder of its own, never the one the
//! game was first loaded from.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use forager_save::SaveFile;
use forager_sim::{Vec2, World};

use crate::furnish::stocked;
use crate::slot::{GAME_FILE, OVERWORLD_FILE, Slot, SlotError, load_slot};
use crate::writeback::{Original, stamp, written_back};

/// Below the destination, one folder per earlier state, `1` being the newest.
const BACKUPS: &str = "backup";
/// How many earlier states are kept.
const KEPT_BACKUPS: u32 = 5;
const TEMPORARY_EXTENSION: &str = "tmp";
/// What a slot folder can hold besides [`GAME_FILE`].
const ZONES: &str = "Zones";

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error(transparent)]
    Slot(#[from] SlotError),
    #[error("cannot write the save")]
    Write(#[from] io::Error),
    #[error("cannot encode the save")]
    Encode(#[from] forager_save::Error),
    #[error("the save is not written back into the folder it is loaded from")]
    SameFolder,
    #[error("there is a save in that folder already")]
    Occupied,
    #[error("the game's data.txt or translations cannot be read")]
    Layouts,
}

pub struct Store {
    original: Original,
    /// The slot that `original` was read from.
    source: PathBuf,
    destination: PathBuf,
    /// Whether this run has already set the previous state aside.
    backed_up: bool,
}

/// Loads `source` to play it. With a destination, progress is written there, and a
/// save already there is continued instead of `source`.
pub fn open_slot(source: &Path, destination: Option<&Path>) -> Result<Slot, StoreError> {
    let from = match destination {
        Some(destination) => {
            if same_folder(source, destination) {
                return Err(StoreError::SameFolder);
            }

            if destination.join(GAME_FILE).exists() {
                destination
            } else {
                source
            }
        }
        None => source,
    };
    let original = read(from)?;
    let mut slot = load_slot(&original.game, &original.overworld)?;

    slot.store = destination.map(|destination| Store {
        original,
        source: from.to_path_buf(),
        destination: destination.to_path_buf(),
        backed_up: false,
    });

    Ok(slot)
}

/// Proves on a real slot that saving an untouched world changes nothing.
pub fn check_slot(folder: &Path) -> Result<(), StoreError> {
    let original = read(folder)?;
    let slot = load_slot(&original.game, &original.overworld)?;
    let (player, selected) = (slot.player, slot.toolbar.selected);
    let world = stocked(slot);
    let out = written_back(&original, &world, player, Some(selected))?;

    for (file, save) in [(GAME_FILE, out.game), (OVERWORLD_FILE, out.overworld)] {
        let before = fs::read(folder.join(file))?;

        if save.to_bytes()? != before {
            return Err(forager_save::Error::NotLossless(*b"file").into());
        }
    }

    Ok(())
}

impl Store {
    pub fn destination(&self) -> &Path {
        &self.destination
    }

    /// Writes the world's progress; `selected` is what the save's player has in hand,
    /// if somebody plays them. Each file is replaced whole or not at all.
    pub fn save(
        &mut self,
        world: &World,
        player: Vec2,
        selected: Option<u8>,
    ) -> Result<(), StoreError> {
        let mut out = written_back(&self.original, world, player, selected)?;

        stamp(&self.original.game, &mut out.game);

        let files = [
            (GAME_FILE, out.game.to_bytes()?),
            (OVERWORLD_FILE, out.overworld.to_bytes()?),
        ];

        if !self.destination.join(GAME_FILE).exists() {
            copy_slot(&self.source, &self.destination)?;
        } else if !self.backed_up {
            back_up(&self.destination)?;
        }

        self.backed_up = true;

        // The Void is kept in no file; the overworld on disk is the one left by the
        // save on the way down.
        let kept = if world.in_void() { 1 } else { files.len() };

        for (file, bytes) in files.into_iter().take(kept) {
            replace_file(&self.destination.join(file), &bytes)?;
        }

        Ok(())
    }
}

fn read(folder: &Path) -> Result<Original, SlotError> {
    let parse = |file: &'static str| {
        let bytes = fs::read(folder.join(file)).map_err(|error| SlotError::Read(file, error))?;

        SaveFile::parse(&bytes).map_err(|error| SlotError::Parse(file, error))
    };

    Ok(Original {
        game: parse(GAME_FILE)?,
        overworld: parse(OVERWORLD_FILE)?,
    })
}

/// Also through links and other spellings of the path.
fn same_folder(source: &Path, destination: &Path) -> bool {
    match (source.canonicalize(), destination.canonicalize()) {
        (Ok(source), Ok(destination)) => source == destination,
        _ => source == destination,
    }
}

/// The game file and every zone, so that the destination is a whole slot.
fn copy_slot(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to.join(ZONES))?;
    fs::copy(from.join(GAME_FILE), to.join(GAME_FILE))?;

    for entry in fs::read_dir(from.join(ZONES))? {
        let entry = entry?;

        if entry.file_type()?.is_file() {
            fs::copy(entry.path(), to.join(ZONES).join(entry.file_name()))?;
        }
    }

    Ok(())
}

fn back_up(slot: &Path) -> io::Result<()> {
    let backups = slot.join(BACKUPS);
    let numbered = |number: u32| backups.join(number.to_string());
    let oldest = numbered(KEPT_BACKUPS);

    if oldest.exists() {
        fs::remove_dir_all(oldest)?;
    }

    for number in (1..KEPT_BACKUPS).rev() {
        if numbered(number).exists() {
            fs::rename(numbered(number), numbered(number + 1))?;
        }
    }

    copy_slot(slot, &numbered(1))
}

fn replace_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension(TEMPORARY_EXTENSION);
    let mut file = File::create(&temporary)?;

    file.write_all(bytes)?;
    file.sync_all()?;

    fs::rename(temporary, path)
}

#[cfg(test)]
pub(crate) mod tests;
