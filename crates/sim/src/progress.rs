//! What the players have bought and learned together: lands, skills, what may be
//! built and what it costs by now. Rules are those of Forager 4.1.9.

use crate::story::feat;
use std::collections::BTreeSet;

use crate::craft::Storage;
use crate::gather::{COIN, Change};
use crate::map::LANDS;
use crate::registry;
use crate::stats::skill;
use crate::{World, build};

/// What each learned skill is worth to its feat.
const SKILL_WORTH: f64 = 1.5625;
/// A skill nobody next to which was learned yet.
pub const SKILL_HIDDEN: i8 = -1;
/// A skill that a point can be spent on.
pub const SKILL_OPEN: i8 = 1;
pub const SKILL_LEARNED: i8 = 2;
/// The biomes that have a pool of layouts of their own.
pub const POOLS: usize = 5;
/// The skill that needs the inventory to grow, and by how much.
const GATHERING_SLOTS: usize = 4;
const ECONOMY_COINS: f64 = 40.0;
const SPIRIT_ORB: &str = "Forager.spiritorb";
const SPIRIT_ORBS: u32 = 2;
const SPIRIT_FORGE: u8 = 29;
const SPIRITUALITY: u16 = 61;
/// Items every load unlocks, and those it locks again until their rod is owned.
const ALWAYS_UNLOCKED: [u16; 11] = [69, 82, 83, 89, 91, 92, 44, 97, 99, 98, 317];
const ALWAYS_LOCKED: [u16; 8] = [181, 182, 183, 193, 195, 196, 197, 198];

#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    /// The lands owned; bit `column * 7 + row`.
    pub lands: u64,
    /// The layouts still to be drawn, by biome: grass, desert, graveyard, snow and
    /// volcano.
    pub pool: [Vec<u8>; POOLS],
    /// The state of every skill of the grid.
    pub skills: Vec<i8>,
    /// How many skills were learned.
    pub learned: u8,
    /// The structures that may be built.
    pub structures: BTreeSet<u8>,
    /// What the cost of each structure is multiplied by, by its number. In double
    /// precision, as the game works it out: half a stone rounds differently else.
    pub scaling: Vec<f64>,
}

impl Default for Progress {
    /// That of a new game, before its first land.
    fn default() -> Self {
        /// The first layout of each pool; each biome has ten blocks, of which the
        /// last is never used. The grass pool also lacks the starting one.
        const FIRST_BLOCKS: [(u8, u8); POOLS] = [(1, 8), (10, 19), (21, 30), (32, 41), (43, 52)];

        Self {
            lands: 0,
            pool: FIRST_BLOCKS.map(|(first, last)| (first..=last).collect()),
            skills: registry::skills()
                .iter()
                .map(|skill| skill.initial)
                .collect(),
            learned: 0,
            structures: registry::structures()
                .iter()
                .filter(|structure| structure.unlocked)
                .map(|structure| structure.number)
                .collect(),
            scaling: vec![1.0; registry::structures().len()],
        }
    }
}

impl Progress {
    pub const fn land_bit(column: usize, row: usize) -> u64 {
        1 << (column * LANDS + row)
    }

    pub const fn owns_land(&self, column: usize, row: usize) -> bool {
        column < LANDS && row < LANDS && self.lands & Self::land_bit(column, row) != 0
    }
}

impl World {
    pub const fn progress(&self) -> &Progress {
        &self.progress
    }

    /// Takes over what a save or the host holds.
    pub fn set_progress(&mut self, progress: Progress) {
        if progress.lands != 0 {
            self.character.lands = progress.lands.count_ones();
        }

        self.character.skills = (0..)
            .zip(&progress.skills)
            .filter(|&(_, &state)| state == SKILL_LEARNED)
            .map(|(number, _)| number)
            .collect();
        self.progress = progress;
    }

    /// Spends a point on a skill that is open. `false` if there is no point, or the
    /// skill is hidden or learned already.
    pub fn learn(&mut self, number: u8) -> bool {
        let Some(skill) = registry::skills().get(usize::from(number)) else {
            return false;
        };
        let cost = u32::from(skill.cost);

        if self.vitals.points < cost
            || self.progress.skills.get(usize::from(number)) != Some(&SKILL_OPEN)
        {
            return false;
        }

        self.vitals.points -= cost;
        self.progress.skills[usize::from(number)] = SKILL_LEARNED;
        self.progress.learned = self.progress.learned.saturating_add(1);
        self.feat_set(
            feat::BIG_SPENDER,
            f64::from(self.progress.learned) * SKILL_WORTH,
        );
        self.character.skills.insert(u16::from(number));
        self.unlock_by(number);

        for &neighbour in skill.neighbours {
            if let Some(state) = self.progress.skills.get_mut(usize::from(neighbour))
                && *state == SKILL_HIDDEN
            {
                *state = SKILL_OPEN;
            }
        }

        match u16::from(number) {
            skill::MINTING => {
                self.inventory.coins += ECONOMY_COINS;
                self.report_inventory();
            }
            skill::HARVEST => {
                let slots = self.inventory.slots.len() + GATHERING_SLOTS;

                self.inventory.slots.resize(slots, None);
                self.report_inventory();
            }
            skill::ARCHITECTURE => self.widen_vaults(),
            SPIRITUALITY => self.grant_spirit_forge(),
            _ => {}
        }

        self.report_progress();

        true
    }

    /// Unlocks what a learned skill gives.
    fn unlock_by(&mut self, number: u8) {
        let Some(skill) = registry::skills().get(usize::from(number)) else {
            return;
        };

        for &item in skill.unlock_items {
            if self.character.locked.remove(&item) {
                self.unlocked_items.insert(item);
            }
        }

        // The spirit forge comes with its orbs.
        if u16::from(number) != SPIRITUALITY {
            self.progress.structures.extend(skill.unlock_structures);
        }
    }

    fn grant_spirit_forge(&mut self) {
        if self.progress.structures.insert(SPIRIT_FORGE) && !self.stow(SPIRIT_ORB, SPIRIT_ORBS) {
            let at = self.players.values().next().map(|player| player.position);

            if let Some(at) = at {
                self.drop_item(SPIRIT_ORB.to_owned(), SPIRIT_ORBS, at);
            }
        }
    }

    /// Vaults hold more with the architecture skill.
    fn widen_vaults(&mut self) {
        let capacity = self.vault_capacity();
        let mut widened: Vec<(u32, Storage)> = Vec::new();

        for object in self.map.objects_mut() {
            if object.name == build::VAULT && object.storage.len() < capacity {
                object.storage.resize(capacity, None);
                object.locks.resize(capacity, None);
                widened.push((object.id, object.storage.clone()));
            }
        }

        for (id, storage) in widened {
            self.changes.push(Change::Storage(id, storage));
        }
    }

    /// What the original does after loading a save: what the learned skills give is
    /// given again, and a few items are unlocked or locked whatever was saved.
    pub fn apply_patches(&mut self) {
        for item in ALWAYS_UNLOCKED {
            self.character.locked.remove(&item);
        }

        self.character.locked.extend(ALWAYS_LOCKED);

        let learned: Vec<u16> = self.character.skills.iter().copied().collect();

        for number in learned {
            if let Ok(number) = u8::try_from(number) {
                self.unlock_by(number);
            }
        }

        if self.character.skills.contains(&SPIRITUALITY) {
            self.grant_spirit_forge();
        }

        self.unlock_rod_upgrades();
        // The save has these already, or the original gives them again itself.
        self.unlocked_items.clear();
    }

    pub(crate) fn report_progress(&mut self) {
        self.changes
            .push(Change::Progress(Box::new(self.progress.clone())));
        self.changes.push(Change::Unlocked(
            self.character.locked.iter().copied().collect(),
        ));
    }

    /// Items unlocked since the world was made, which its save has to learn.
    pub fn unlocked_items(&self) -> impl Iterator<Item = u16> {
        self.unlocked_items.iter().copied()
    }

    /// The money in the shared purse, whole coins only.
    pub fn coins(&self) -> u32 {
        self.stock(COIN)
    }
}
