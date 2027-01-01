//! `secretSettings.ini`, the switches the original has no menu for.

use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Secret {
    NumberAbbreviations,
    IAmNotAMonster,
    RainbowsForever,
    InvulnerableAnimals,
    InvulnerableBridges,
    TransparentBuildings,
    AnnoyingPickaxe,
    BabyDroids,
    GenericDroids,
    SingleClickAttack,
    TheSeeker,
    DamageNumbers,
    PickAFriend,
    HurryUp,
}

/// In the order of the file, with their names there and what a fresh game has.
const SECRETS: [(Secret, &str, u32); 14] = [
    (Secret::NumberAbbreviations, "numberabbreviations", 1),
    (Secret::IAmNotAMonster, "iAmNotAMonster", 0),
    (Secret::RainbowsForever, "rainbowsForever", 0),
    (Secret::InvulnerableAnimals, "invulnerableAnimals", 0),
    (Secret::InvulnerableBridges, "invulnerableBridges", 0),
    (Secret::TransparentBuildings, "transparentBuildings", 0),
    (Secret::AnnoyingPickaxe, "annoyingPickaxe", 0),
    (Secret::BabyDroids, "babyDroids", 0),
    (Secret::GenericDroids, "genericDroids", 0),
    (Secret::SingleClickAttack, "singleClickAttack", 0),
    (Secret::TheSeeker, "theSeeker", 0),
    (Secret::DamageNumbers, "damageNumbers", 0),
    (Secret::PickAFriend, "pickAFriend", 0),
    (Secret::HurryUp, "hurryUp", 0),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Secrets([u32; SECRETS.len()]);

impl Default for Secrets {
    fn default() -> Self {
        Self(SECRETS.map(|(_, _, fresh)| fresh))
    }
}

impl Secrets {
    /// Reads the file; what it does not name is a fresh game's.
    pub fn parse(text: &str) -> Self {
        let mut secrets = Self::default();

        for line in text.lines() {
            let Some((name, value)) = line.split_once('=') else {
                continue;
            };
            let Some(place) = SECRETS.iter().position(|&(_, held, _)| held == name.trim()) else {
                continue;
            };
            // `string_digits`: everything but digits is dropped.
            let digits: String = value.chars().filter(char::is_ascii_digit).collect();

            if let Ok(value) = digits.parse() {
                secrets.0[place] = value;
            }
        }

        secrets
    }

    pub fn write(&self) -> String {
        let mut text = String::from("[internal]\nmvc=\"1.4\"\n[secrets]\n");

        for (&(_, name, _), value) in SECRETS.iter().zip(self.0) {
            // Writing to a string cannot fail.
            let _ = writeln!(text, "{name}=\"{value}\"");
        }

        text
    }

    /// The number written for a secret; `pickAFriend` is the pet it picks.
    pub fn value(&self, secret: Secret) -> u32 {
        self.0[secret as usize]
    }

    pub fn on(&self, secret: Secret) -> bool {
        self.0[secret as usize] != 0
    }
}
