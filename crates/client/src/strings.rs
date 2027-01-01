//! The game's texts in its languages, which come with the player's copy of it.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use forager_assets::Assets;

/// The texts of `local/`, in the order the option goes through them.
pub const LANGUAGES: [&str; 12] = [
    "chinese",
    "chinese_traditional",
    "english",
    "french",
    "german",
    "japanese",
    "korean",
    "portuguese",
    "russian",
    "spanish",
    "thai",
    "turkish",
];
const ENGLISH: &str = "english";
/// What the files write where a line ends.
const BREAK: char = '*';

pub struct Strings {
    texts: BTreeMap<String, String>,
    /// `NumDisplay`'s switch among the secret settings.
    pub abbreviates: bool,
}

fn texts(assets: &Assets, language: &str) -> Result<BTreeMap<String, String>> {
    let name = format!("local/{language}.json");

    serde_json::from_str(&assets.companion(&name)?).with_context(|| format!("reading {name}"))
}

impl Strings {
    /// The texts of `language`, with English ones where it has none.
    pub fn load(assets: &Assets, language: &str) -> Result<Self> {
        let mut found = texts(assets, ENGLISH)?;

        if language != ENGLISH {
            found.extend(texts(assets, language)?);
        }

        Ok(Self {
            texts: found
                .into_iter()
                .map(|(key, text)| (key, text.replace(BREAK, "\n")))
                .collect(),
            abbreviates: true,
        })
    }

    /// `NumDisplay`.
    pub fn number(&self, value: u64) -> String {
        if self.abbreviates {
            abbreviated(value)
        } else {
            value.to_string()
        }
    }

    /// `Localize`: empty if there is no such text.
    pub fn get(&self, key: &str) -> &str {
        self.texts.get(key).map_or("", String::as_str)
    }
}

/// The first four characters of the number of thousands, millions and so on, with
/// the letter for which.
pub fn abbreviated(value: u64) -> String {
    const UNITS: [(u64, &str); 6] = [
        (1_000_000_000_000_000_000, "qn"),
        (1_000_000_000_000_000, "qu"),
        (1_000_000_000_000, "t"),
        (1_000_000_000, "b"),
        (1_000_000, "m"),
        (1_000, "k"),
    ];
    const KEPT: usize = 4;

    let Some(&(unit, letter)) = UNITS.iter().find(|&&(unit, _)| value >= unit) else {
        return value.to_string();
    };
    let mut text = format!("{:.6}", value as f64 / unit as f64);

    text.truncate(KEPT);

    let kept = text.trim_end_matches('0').trim_end_matches('.');

    format!("{kept}{letter}")
}

#[cfg(test)]
mod tests;
