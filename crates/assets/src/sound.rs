//! The recordings: `SOND` names them, `AUDO` holds them, in `data.win` or, for the
//! game's second audio group, in `audiogroup1.dat` beside it.

use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use libgm::prelude::*;

const MUSIC_FILE: &str = "audiogroup1.dat";
/// The tag of the file, its length, the tag of its one chunk and that one's length.
const HEADER: usize = 16;

pub struct SoundAsset {
    pub name: String,
    /// How loud the game's data has it, from 0 to 1.
    pub volume: f32,
    /// The audio group: 0 holds the effects, 1 most of the music.
    pub group: usize,
    /// A whole WAV or Ogg Vorbis file.
    pub data: Vec<u8>,
}

pub(crate) fn read(data: &GMData, folder: &Path) -> Result<Vec<SoundAsset>> {
    let path = folder.join(MUSIC_FILE);
    let second = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
    let second = blobs(&second).with_context(|| format!("reading {}", path.display()))?;

    data.sounds
        .elems
        .iter()
        .map(|sound| {
            let sound = sound.as_ref().context("a sound is missing")?;
            let name = data.strings.by_ref(sound.name)?.clone();
            let group = sound.audio_group.index().unwrap_or(0);
            let number = sound
                .audio
                .index()
                .with_context(|| format!("sound {name} has no recording"))?;
            let recording = match group {
                0 => data
                    .audios
                    .elems
                    .get(number)
                    .map(|audio| audio.data.to_vec()),
                1 => second.get(number).map(|&blob| blob.to_vec()),
                _ => bail!("sound {name} is in the unknown audio group {group}"),
            };

            Ok(SoundAsset {
                data: recording.with_context(|| format!("sound {name} points at no recording"))?,
                volume: sound.volume,
                group,
                name,
            })
        })
        .collect()
}

/// The recordings of an audio group's file.
pub(crate) fn blobs(file: &[u8]) -> Result<Vec<&[u8]>> {
    let number = |at: usize| -> Result<usize> {
        let bytes = file
            .get(at..)
            .and_then(|rest| rest.first_chunk::<4>())
            .context("the file ends early")?;

        Ok(u32::from_le_bytes(*bytes) as usize)
    };

    ensure!(
        file.get(..4) == Some(b"FORM") && file.get(8..12) == Some(b"AUDO"),
        "not an audio group"
    );

    let count = number(HEADER)?;

    ensure!(
        count <= file.len() / size_of::<u32>(),
        "more recordings than fit the file"
    );

    (0..count)
        .map(|index| {
            let at = number(HEADER + size_of::<u32>() * (index + 1))?;
            let length = number(at)?;
            let start = at + size_of::<u32>();

            start
                .checked_add(length)
                .and_then(|end| file.get(start..end))
                .context("a recording passes the end of the file")
        })
        .collect()
}

#[cfg(test)]
mod tests;
