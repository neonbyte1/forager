//! What the players look like: which cosmetics are worn and which may be.

use crate::registry::{self, Slot, Unlock};
use crate::{Change, World};

/// `totalFeats` from which the cosmetics of another game's fans come along.
const VETERAN: u8 = 11;
const SLOTS: usize = 4;
/// `objPlayer_Create`: basic head, basic body, no backpack... and no wings.
const STARTING: [u8; SLOTS] = [0, 63, 82, 93];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outfit {
    /// Head, body, backpack and wings, by cosmetic number.
    pub worn: [u8; SLOTS],
    /// The stored unlock flags of the cosmetics that no feat gives.
    pub found: Vec<u8>,
}

impl Default for Outfit {
    fn default() -> Self {
        Self {
            worn: STARTING,
            found: Vec::new(),
        }
    }
}

impl World {
    pub const fn outfit(&self) -> &Outfit {
        &self.story.outfit
    }

    pub fn set_outfit(&mut self, outfit: Outfit) {
        self.story.outfit = outfit;
    }

    pub fn cosmetic_unlocked(&self, number: u8) -> bool {
        let Some(cosmetic) = registry::cosmetics().get(usize::from(number)) else {
            return false;
        };
        let stored = || self.story.outfit.found.contains(&number);

        match cosmetic.unlock {
            Unlock::Always => true,
            Unlock::Feat(id) => self.story.feats.unlocked[usize::from(id)],
            Unlock::Veteran => stored() || self.story.feats.total() >= VETERAN,
            Unlock::Saved => stored(),
        }
    }

    /// The unlocked cosmetics of a slot, by number.
    pub fn wardrobe(&self, slot: Slot) -> impl Iterator<Item = u8> {
        (0_u8..)
            .zip(registry::cosmetics())
            .filter(move |&(number, cosmetic)| {
                cosmetic.slot == slot && self.cosmetic_unlocked(number)
            })
            .map(|(number, _)| number)
    }

    /// Puts on an unlocked cosmetic.
    pub fn wear_cosmetic(&mut self, number: u8) {
        let Some(cosmetic) = registry::cosmetics().get(usize::from(number)) else {
            return;
        };

        if !self.cosmetic_unlocked(number) {
            return;
        }

        self.story.outfit.worn[cosmetic.slot as usize] = number;
        self.changes
            .push(Change::Outfit(Box::new(self.story.outfit.clone())));
    }
}
