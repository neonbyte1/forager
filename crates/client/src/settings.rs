//! The player's options: read from ours, else from the original's files, and
//! written in the original's format to our own folder.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use forager_save::config::{Config, Device, Secrets, option};

use crate::audio::Volumes;
use crate::strings::LANGUAGES;

const CONFIG_FILE: &str = "config.txt";
const SECRETS_FILE: &str = "secretSettings.ini";
const FALLBACK_LANGUAGE: &str = "english";
/// What `os_get_language` says, and the language the original then starts in.
const SYSTEM_LANGUAGES: [(&str, &str); 10] = [
    ("zh", "chinese"),
    ("fr", "french"),
    ("de", "german"),
    ("ja", "japanese"),
    ("ko", "korean"),
    ("pt", "portuguese"),
    ("ru", "russian"),
    ("es", "spanish"),
    ("th", "thai"),
    ("tr", "turkish"),
];

pub struct Settings {
    pub config: Config,
    pub secrets: Secrets,
    folder: PathBuf,
    /// Whether options were saved before, ours or the original's.
    pub saved_before: bool,
}

/// The first of our file and the original's that there is.
fn first(folder: &Path, originals: Option<&Path>, name: &str) -> Option<(PathBuf, String)> {
    std::iter::once(folder)
        .chain(originals)
        .map(|place| place.join(name))
        .find_map(|path| fs::read_to_string(&path).ok().map(|text| (path, text)))
}

fn system_language() -> &'static str {
    let locale = sys_locale::get_locale().unwrap_or_default();
    let code = locale.split(['-', '_']).next().unwrap_or_default();

    SYSTEM_LANGUAGES
        .iter()
        .find_map(|&(system, language)| (system == code).then_some(language))
        .unwrap_or(FALLBACK_LANGUAGE)
}

impl Settings {
    /// `folder` is ours; `originals` is the original's, which is only read.
    pub fn load(folder: &Path, originals: Option<&Path>) -> Self {
        let language = system_language();
        let found = first(folder, originals, CONFIG_FILE);
        let saved_before = found.is_some();
        let config = found
            .and_then(|(path, text)| {
                Config::parse(&text, language)
                    .inspect_err(|error| eprintln!("Ignoring {}: {error}", path.display()))
                    .ok()
            })
            .unwrap_or_else(|| Config::new(language));
        let secrets = first(folder, originals, SECRETS_FILE)
            .map_or_else(Secrets::default, |(_, text)| Secrets::parse(&text));
        let mut settings = Self {
            config,
            secrets,
            folder: folder.to_owned(),
            saved_before,
        };

        // The original's `portuguse` and languages there are no texts of.
        if !LANGUAGES.contains(&settings.language()) {
            settings
                .config
                .set_text(option::LANGUAGE, FALLBACK_LANGUAGE);
        }

        // The original's feats count however long ago our file was written.
        if let Some(text) =
            originals.and_then(|place| fs::read_to_string(place.join(CONFIG_FILE)).ok())
            && let Ok(original) = Config::parse(&text, language)
        {
            settings.config.total_feats = settings.config.total_feats.max(original.total_feats);
        }

        settings
    }

    /// `SaveConfig`.
    pub fn save(&self) -> Result<()> {
        fs::create_dir_all(&self.folder)
            .with_context(|| format!("making {}", self.folder.display()))?;

        for (name, text) in [
            (CONFIG_FILE, self.config.write()),
            (SECRETS_FILE, self.secrets.write()),
        ] {
            let path = self.folder.join(name);

            fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
        }

        Ok(())
    }

    /// Writes, and says on the terminal if that fails.
    pub fn keep(&self) {
        if let Err(error) = self.save() {
            eprintln!("The options are not saved: {error:#}");
        }
    }

    pub fn language(&self) -> &str {
        self.config.text(option::LANGUAGE)
    }

    pub fn volumes(&self) -> Volumes {
        let volume = |place| self.config.number(place).clamp(0.0, 1.0) as f32;

        Volumes {
            sound: volume(option::SOUND),
            music: volume(option::MUSIC),
        }
    }

    /// Whether the first player plays with a controller.
    pub fn controller(&self) -> bool {
        self.config.flag(option::INPUT)
    }

    /// Which bindings the first player's device uses.
    pub fn device(&self) -> Device {
        if self.controller() {
            Device::Gamepad
        } else {
            Device::Keyboard
        }
    }

    pub fn flag(&self, place: usize) -> bool {
        self.config.flag(place)
    }
}

#[cfg(test)]
mod tests;
