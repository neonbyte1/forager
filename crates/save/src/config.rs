//! The original's `config.txt`: a JSON object whose `config` is a `ds_map_write`
//! holding the options as a `ds_list_write`, and whose bindings are JSON in a text.

use std::collections::BTreeMap;
use std::fmt::Write;

use serde_json::Value;

pub use self::secrets::{Secret, Secrets};

use crate::error::Error;
use crate::gm::{self, Datum};

mod secrets;

/// The places of the options in their list.
pub mod option {
    pub const LANGUAGE: usize = 0;
    pub const FULLSCREEN: usize = 1;
    pub const VSYNC: usize = 2;
    pub const SOUND: usize = 3;
    pub const MUSIC: usize = 4;
    /// 0 is the keyboard, everything else a controller.
    pub const INPUT: usize = 5;
    pub const VIBRATION: usize = 6;
    pub const FPS: usize = 7;
    /// `yes`, `new only` or `no`.
    pub const TOAST: usize = 8;
    /// `xbox`, `ps4` or `switch`.
    pub const GLYPHS: usize = 9;
    /// `yes`, `build only` or `no`.
    pub const RANGES: usize = 10;
    /// 0 to 100 in steps of 25.
    pub const ZOOM: usize = 11;
    pub const FLASH: usize = 12;
    pub const SHAKE: usize = 13;
    pub const EXPERIENCE: usize = 14;
    pub const FLOATING: usize = 15;
    pub const BOUNCE: usize = 16;
    pub const PAN: usize = 17;
    pub const WEATHER: usize = 18;
    pub const COUNT: usize = 19;
}

/// How many actions the bindings name.
pub const ACTIONS: usize = 20;
/// An empty place of a binding.
pub const UNBOUND: i32 = -4;

/// The primary and secondary code of every action.
pub type Bindings = [[i32; 2]; ACTIONS];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Keyboard,
    Gamepad,
}

const MAP_VERSION: &str = "1.2";
/// The version from which the weather option is kept.
const WEATHER_VERSION: &str = "1.2";
const OPTIONS: &str = "options";
const FEATS: &str = "totalFeats";
const EXTRAS: &str = "extrasUnlocked";
/// The `Start` button, which can not be given to an action.
const PAD_START: i32 = 32778;
/// The actions of tabs, scrolling and menus, which rebinding always puts back.
const FIXED: std::ops::RangeInclusive<usize> = 11..=16;

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// [`option::COUNT`] values.
    options: Vec<Datum>,
    pub total_feats: f64,
    pub extras_unlocked: f64,
    keyboard: Bindings,
    gamepad: Bindings,
}

/// `InputsReset`.
pub fn default_bindings(device: Device) -> Bindings {
    let mut bindings = [[UNBOUND; 2]; ACTIONS];
    let mut bind = |action: usize, primary: i32, secondary: i32| {
        bindings[action] = [primary, secondary];
    };

    match device {
        Device::Keyboard => {
            bind(1, 87, 38);
            bind(2, 68, 39);
            bind(3, 83, 40);
            bind(4, 65, 37);

            for (action, code) in [
                (7, 1),
                (8, 2),
                (9, 1),
                (10, 17),
                (11, 81),
                (12, 69),
                (13, 81),
                (14, 69),
                (15, 27),
                (16, 27),
                (17, 32),
                (18, 69),
                (19, 27),
            ] {
                bind(action, code, UNBOUND);
            }
        }
        Device::Gamepad => {
            bind(1, 32781, -32786);
            bind(2, 32784, 32785);
            bind(3, 32782, 32786);
            bind(4, 32783, -32785);

            for (action, code) in (7..=16).zip(32769..) {
                bind(action, code, UNBOUND);
            }

            bind(18, 32769, UNBOUND);
            bind(19, 32770, UNBOUND);
        }
    }

    bindings
}

fn default_option(place: usize, language: &str) -> Datum {
    let text = |text: &str| Datum::Text(text.to_owned());

    match place {
        option::LANGUAGE => text(language),
        option::SOUND => Datum::Real(0.5),
        option::MUSIC => Datum::Real(0.25),
        option::INPUT => Datum::Int64(0),
        option::TOAST | option::RANGES => text("yes"),
        option::GLYPHS => text("xbox"),
        option::ZOOM => Datum::Real(75.0),
        option::FULLSCREEN | option::VSYNC | option::FPS => Datum::Real(0.0),
        _ => Datum::Real(1.0),
    }
}

impl Config {
    /// A fresh game's, in `language`.
    pub fn new(language: &str) -> Self {
        Self {
            options: (0..option::COUNT)
                .map(|place| default_option(place, language))
                .collect(),
            total_feats: 0.0,
            extras_unlocked: 0.0,
            keyboard: default_bindings(Device::Keyboard),
            gamepad: default_bindings(Device::Gamepad),
        }
    }

    /// Reads a `config.txt`. What it lacks is that of a fresh game in `language`.
    pub fn parse(text: &str, language: &str) -> Result<Self, Error> {
        let file: Value =
            serde_json::from_str(text).map_err(|_| Error::Malformed("the config is not JSON"))?;
        let field = |name: &str| file.get(name).and_then(Value::as_str);
        let map = gm::read_map(field("config").ok_or(Error::Malformed("no config"))?)?;
        let entry = |name: &str| {
            map.iter()
                .find(|(key, _)| key.text() == Some(name))
                .map(|(_, value)| value)
        };
        let mut config = Self::new(language);

        if let Some(list) = entry(OPTIONS).and_then(Datum::text) {
            let mut list = gm::read_list(list)?.into_iter();

            for held in &mut config.options {
                // The original puts 0 where a value is missing.
                *held = list
                    .next()
                    .filter(|value| *value != Datum::Undefined)
                    .unwrap_or(Datum::Real(0.0));
            }

            // `VerifyGameOptions`, and the other options that are texts.
            for place in [
                option::LANGUAGE,
                option::TOAST,
                option::GLYPHS,
                option::RANGES,
            ] {
                if config.options[place].text().is_none() {
                    config.options[place] = default_option(place, language);
                }
            }
        }

        if field("mvc").is_none_or(|version| version < WEATHER_VERSION) {
            config.options[option::WEATHER] = Datum::Real(1.0);
        }

        let number = |name| entry(name).and_then(Datum::number).unwrap_or(0.0);

        config.total_feats = number(FEATS);
        config.extras_unlocked = number(EXTRAS);

        for (name, bindings) in [
            ("keyboardInputs", &mut config.keyboard),
            ("gamepadInputs", &mut config.gamepad),
        ] {
            if let Some(text) = field(name) {
                read_bindings(text, bindings)?;
            }
        }

        Ok(config)
    }

    /// The file as `SaveConfig` writes it.
    pub fn write(&self) -> String {
        let entry = |name: &str, value| (Datum::Text(name.to_owned()), value);
        let map = gm::write_map(&[
            entry(EXTRAS, Datum::Real(self.extras_unlocked)),
            entry(OPTIONS, Datum::Text(gm::write_list(&self.options))),
            entry(FEATS, Datum::Real(self.total_feats)),
        ]);
        let quoted = |text: &str| Value::String(text.to_owned()).to_string();

        format!(
            "{{ \"mvc\": \"{MAP_VERSION}\", \"config\": \"{map}\", \"gamepadInputs\": {}, \
             \"keyboardInputs\": {} }}",
            quoted(&write_bindings(&self.gamepad)),
            quoted(&write_bindings(&self.keyboard)),
        )
    }

    pub fn number(&self, place: usize) -> f64 {
        self.options[place].number().unwrap_or(0.0)
    }

    /// A yes or no option.
    pub fn flag(&self, place: usize) -> bool {
        self.number(place) != 0.0
    }

    pub fn text(&self, place: usize) -> &str {
        self.options[place].text().unwrap_or("")
    }

    /// Changes a number, keeping the kind the file had.
    pub fn set_number(&mut self, place: usize, number: f64) {
        self.options[place] = match self.options[place] {
            Datum::Int32(_) => Datum::Int32(number as i32),
            Datum::Int64(_) => Datum::Int64(number as i64),
            Datum::Bool(_) => Datum::Bool(number),
            _ => Datum::Real(number),
        };
    }

    pub fn set_text(&mut self, place: usize, text: &str) {
        self.options[place] = Datum::Text(text.to_owned());
    }

    pub const fn bindings(&self, device: Device) -> &Bindings {
        match device {
            Device::Keyboard => &self.keyboard,
            Device::Gamepad => &self.gamepad,
        }
    }

    const fn bindings_mut(&mut self, device: Device) -> &mut Bindings {
        match device {
            Device::Keyboard => &mut self.keyboard,
            Device::Gamepad => &mut self.gamepad,
        }
    }

    /// `InputReassign`: gives `code` to the primary or secondary place of `action`.
    /// Whoever held it takes what `action` had in that place.
    pub fn reassign(&mut self, device: Device, action: usize, secondary: bool, code: i32) {
        if code == PAD_START || action >= ACTIONS {
            return;
        }

        let bindings = self.bindings_mut(device);
        let old = bindings[action];

        bindings[action][usize::from(secondary)] = code;

        for (other, held) in bindings.iter_mut().enumerate() {
            if other == action {
                continue;
            }

            for place in 0..2 {
                if held[place] == code {
                    held[place] = old[place];
                }
            }
        }

        for device in [Device::Keyboard, Device::Gamepad] {
            let defaults = default_bindings(device);
            let bindings = self.bindings_mut(device);

            for fixed in FIXED {
                bindings[fixed] = defaults[fixed];
            }
        }
    }

    /// `InputsReset`.
    pub fn reset(&mut self, device: Device) {
        *self.bindings_mut(device) = default_bindings(device);
    }
}

/// The places the text names are overwritten, the others kept.
fn read_bindings(text: &str, bindings: &mut Bindings) -> Result<(), Error> {
    let places: BTreeMap<String, [f64; 2]> =
        serde_json::from_str(text).map_err(|_| Error::Malformed("unreadable bindings"))?;

    for (action, [primary, secondary]) in places {
        if let Some(place) = action
            .parse()
            .ok()
            .and_then(|action: usize| bindings.get_mut(action))
        {
            *place = [primary as i32, secondary as i32];
        }
    }

    Ok(())
}

/// As `json_encode` spells a map of lists.
fn write_bindings(bindings: &Bindings) -> String {
    let mut text = String::from("{ ");

    for (action, [primary, secondary]) in bindings.iter().enumerate() {
        let comma = if action == 0 { "" } else { ", " };
        // Writing to a string cannot fail.
        let _ = write!(
            text,
            "{comma}\"{action}\": [ {primary}.000000, {secondary}.000000 ]"
        );
    }

    text.push_str(" }");

    text
}

#[cfg(test)]
mod tests;
