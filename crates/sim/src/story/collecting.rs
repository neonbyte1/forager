//! The feats that go by what is picked up.

use super::feats::feat;
use crate::World;
use crate::registry::{self, ItemType, Subtype};

/// `GetGearProgress`: each chain's items count one more than the one before.
const TOOL_CHAINS: [&[u16]; 10] = [
    &[114, 115, 116, 117, 118, 119, 281, 282, 303],
    &[120, 187, 188, 189, 190],
    &[121, 122, 123, 124, 125, 283, 284, 304],
    &[126, 127, 128, 129, 285, 286, 287, 305],
    &[148, 149, 150, 151, 152, 153],
    &[139, 140, 141, 142, 290, 291, 292, 307],
    &[135, 136, 137, 138, 293, 294, 295, 308],
    &[143, 144, 145, 146, 147, 296, 297, 309],
    &[130, 131, 132, 133, 134, 298, 299, 310],
    &[154, 155, 156, 157, 158, 159, 288, 289, 306],
];
/// The first rods and their upgrades.
const FIRST_RODS: [u16; 4] = [181, 182, 183, 193];
const UPGRADED_RODS: [u16; 4] = [195, 196, 197, 198];
/// `GetAccessoryProgress`.
const ACCESSORY_CHAINS: [&[u16]; 6] = [
    &[143, 144, 145, 146, 147, 296, 297, 309],
    &[130, 131, 132, 133, 134, 298, 299, 310],
    &[149, 150, 151, 152, 153],
    &[155, 156, 157, 158, 159, 288, 289, 306],
    &[139, 140, 141, 142, 290, 291, 292, 307],
    &[135, 136, 137, 138, 293, 294, 295, 308],
];
const TOOL_CATEGORIES: [u8; 4] = [0, 1, 2, 3];
const OUTDOOR_TOOL_CATEGORIES: [u8; 4] = [5, 6, 34, 4];
const OWNED_TOOL_CATEGORIES: [u8; 3] = [39, 40, 35];
const ACCESSORY_CATEGORIES: [u8; 6] = [10, 7, 11, 12, 9, 8];
const ALL_TOOLS: (f64, f64) = (33.0, 41.0);
const ALL_ACCESSORIES: f64 = 45.0;
const FIRST_SEAL: u16 = 160;
const LAST_DUNGEON_SEAL: u16 = 167;
const SEAL_NINE: u16 = 168;
const SEAL_WORTH: f64 = 11.12;
const ARTIFACT_RANGES: [(u16, u16); 2] = [(169, 180), (300, 302)];
const ARTIFACT_WORTH: f64 = 6.67;
const VOID_GEAR: [u16; 7] = [281, 283, 286, 288, 291, 294, 298];
const COSMIC_GEAR: [u16; 7] = [282, 284, 287, 289, 292, 295, 299];
const SIGILS: (u16, u16) = (237, 242);
const ROYAL: [u16; 2] = [39, 40];
const GEMS: [u16; 4] = [31, 32, 33, 34];
const GEM_WORTH: f64 = 25.0;
const JELLY: u16 = 10;
const POOP: u16 = 8;
const HOARDS: (f64, f64) = (1000.0, 5000.0);

fn progress_in(chains: &[&[u16]], number: u16) -> f64 {
    chains
        .iter()
        .find_map(|chain| chain.iter().position(|&item| item == number))
        .map_or(0.0, |place| (place + 1) as f64)
}

fn tool_progress(number: u16) -> f64 {
    if FIRST_RODS.contains(&number) {
        1.0
    } else if UPGRADED_RODS.contains(&number) {
        2.0
    } else {
        progress_in(&TOOL_CHAINS, number)
    }
}

impl World {
    fn held_in(&self, category: u8) -> Option<u16> {
        registry::category_number(category)
            .and_then(|category| self.worn(category.key))
            .and_then(registry::item_of)
            .map(|item| item.number)
    }

    /// `GainItem`.
    pub(crate) fn feat_gained(&mut self, key: &str) {
        let Some(number) = registry::item_of(key).map(|item| item.number) else {
            return;
        };

        if ROYAL.contains(&number) {
            self.feat_done(feat::ROYAL);
        }

        if (SIGILS.0..=SIGILS.1).contains(&number) {
            self.feat_done(feat::SIGIL);
        }
    }

    /// Something lying on the ground was picked up into the inventory.
    pub(crate) fn feat_picked_up(&mut self, key: &str) {
        let Some(number) = registry::item_of(key).map(|item| item.number) else {
            return;
        };

        if GEMS.contains(&number) {
            let kinds = GEMS
                .iter()
                .filter(|&&gem| self.stock(registry::key(gem)) > 0)
                .count();

            self.feat_set(feat::GEMOLOGIST, kinds as f64 * GEM_WORTH);
        }

        for (item, id) in [(JELLY, feat::JELLY), (POOP, feat::POOP)] {
            if number == item {
                self.feat_set(id, f64::from(self.stock(key)));
            }
        }

        let total: u64 = self
            .map
            .objects()
            .iter()
            .flat_map(|object| object.storage.iter())
            .chain(&self.inventory.slots)
            .flatten()
            .filter(|(held, _)| {
                registry::item_of(held).is_some_and(|item| item.kind != ItemType::Gear)
            })
            .map(|&(_, count)| u64::from(count))
            .sum();

        self.feat_set(feat::HOARD_SMALL, total as f64 / HOARDS.0 * 100.0);
        self.feat_set(feat::HOARD_LARGE, total as f64 / HOARDS.1 * 100.0);
    }

    /// A piece of gear was just put on.
    pub(crate) fn feat_equipped(&mut self, key: &str) {
        let Some(item) = registry::item_of(key) else {
            return;
        };
        let number = item.number;

        if item.subtype == Subtype::Nuclear {
            self.feat_done(feat::NUCLEAR_GEAR);
        }

        if (FIRST_SEAL..=LAST_DUNGEON_SEAL).contains(&number) {
            // Feats 5 to 12 are the seals' in their order.
            self.feat_done(5 + (number - FIRST_SEAL) as u8);
            self.feat_add(feat::SEALS, SEAL_WORTH);
        }

        if number == SEAL_NINE {
            self.feat_done(75);
            self.feat_add(feat::SEALS, SEAL_WORTH);
        }

        if ARTIFACT_RANGES
            .iter()
            .any(|&(first, last)| (first..=last).contains(&number))
        {
            self.feat_add(feat::ARTIFACTS, ARTIFACT_WORTH);
        }

        if VOID_GEAR.contains(&number) {
            self.feat_done(feat::VOID_GEAR);
        }

        if COSMIC_GEAR.contains(&number) {
            self.feat_done(feat::COSMIC_GEAR);
        }

        if UPGRADED_RODS.iter().all(|&rod| self.wears_item(rod)) {
            self.feat_done(feat::RODS);
        }

        self.feat_tools();
        self.feat_accessories();
    }

    fn feat_tools(&mut self) {
        let single = self.character.is_single_island();
        let outdoor: &[u8] = if single {
            &[]
        } else {
            &OUTDOOR_TOOL_CATEGORIES
        };
        let tiers: f64 = TOOL_CATEGORIES
            .iter()
            .chain(outdoor)
            .filter_map(|&category| self.held_in(category))
            .map(tool_progress)
            .sum();
        let owned = OWNED_TOOL_CATEGORIES
            .iter()
            .filter(|&&category| self.held_in(category).is_some())
            .count();
        let all = if single { ALL_TOOLS.0 } else { ALL_TOOLS.1 };

        self.feat_set(feat::TOOLS, 100.0 * (tiers + owned as f64) / all);
    }

    fn feat_accessories(&mut self) {
        let tiers: f64 = ACCESSORY_CATEGORIES
            .iter()
            .filter_map(|&category| self.held_in(category))
            .map(|number| progress_in(&ACCESSORY_CHAINS, number))
            .sum();

        self.feat_set(feat::ACCESSORIES, 100.0 * tiers / ALL_ACCESSORIES);
    }
}
