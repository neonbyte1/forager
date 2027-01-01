//! The 103 feats: their counters, what unlocks them and what follows.

use crate::gather::Change;
use crate::registry;
use crate::stats::Character;
use crate::{Sfx, World};

pub const FEATS: usize = 103;
const UNLOCKED_AT: f64 = 100.0;
/// Ticks between two reports of progress.
const REPORT_PERIOD: u32 = 30;
/// Steps of a feat's bar for each percent.
const BAR_STEPS: f64 = 3.6;
/// `10800 * room_speed` seconds of play.
const PLAYTIME_TICKS: f64 = 10_800.0 * 60.0;

/// What is counted by name elsewhere.
pub(crate) mod feat {
    pub const TYCOON: u8 = 0;
    pub const MINER: u8 = 1;
    pub const ROYAL: u8 = 2;
    pub const GEMOLOGIST: u8 = 3;
    pub const TOUGH: u8 = 4;
    pub const UNSCARRED: u8 = 13;
    pub const OCCULT: u8 = 14;
    pub const JESTER: u8 = 15;
    pub const SHARPSHOOTER: u8 = 16;
    pub const SWORDMASTER: u8 = 17;
    pub const WINNER: u8 = 18;
    pub const GREEDY: u8 = 19;
    pub const BEETS: u8 = 20;
    pub const CHALLENGE: u8 = 21;
    pub const RAINBOW: u8 = 22;
    pub const DROID: u8 = 23;
    pub const BOMBS: u8 = 24;
    pub const ARCHAEOLOGY: u8 = 25;
    pub const EDIBLE: u8 = 26;
    pub const DEATHS: u8 = 27;
    pub const PLAYTIME: u8 = 28;
    pub const BUILDER: u8 = 29;
    pub const LANDLORD: u8 = 30;
    pub const KILLS: u8 = 31;
    pub const JELLY: u8 = 32;
    pub const POOP: u8 = 33;
    pub const FISHING: u8 = 34;
    pub const HOARD_SMALL: u8 = 35;
    pub const HOARD_LARGE: u8 = 36;
    pub const WATERING: u8 = 37;
    pub const PLANTING: u8 = 38;
    pub const RICH: u8 = 39;
    pub const RICHER: u8 = 40;
    pub const SMELTING: u8 = 41;
    pub const MINTING: u8 = 42;
    pub const BIG_CHESTS: u8 = 43;
    pub const DIGGING: u8 = 44;
    pub const CRAFTING: u8 = 45;
    pub const ARCHITECT: u8 = 46;
    pub const SKULL_CHEST: u8 = 47;
    pub const WATERPROOF: u8 = 48;
    pub const SECRETS: u8 = 49;
    pub const ALL_SECRETS: u8 = 50;
    pub const ARROWS: u8 = 51;
    pub const DODGES: u8 = 52;
    pub const CLOSE_CALL: u8 = 53;
    pub const GRAVES: u8 = 54;
    pub const CRITTERS: u8 = 55;
    pub const FRIENDLY: u8 = 56;
    pub const QUESTS: u8 = 57;
    pub const BIG_SPENDER: u8 = 76;
    pub const EXPLORER: u8 = 77;
    pub const BIG_CHESTS_MORE: u8 = 78;
    pub const TOOLS: u8 = 79;
    pub const ACCESSORIES: u8 = 80;
    pub const SEALS: u8 = 81;
    pub const ARTIFACTS: u8 = 82;
    pub const FEATS: u8 = 83;
    pub const VOID_5: u8 = 84;
    pub const VOID_10: u8 = 85;
    pub const VOID_20: u8 = 86;
    pub const VOID_30: u8 = 87;
    pub const SKULL_LANTERNS: u8 = 88;
    pub const VOID_GEAR: u8 = 89;
    pub const COSMIC_GEAR: u8 = 90;
    pub const SIGIL: u8 = 91;
    pub const SLIME_KING: u8 = 92;
    pub const SKELETON_KING: u8 = 93;
    pub const DARK_BEET: u8 = 94;
    pub const BANKER: u8 = 95;
    pub const RODS: u8 = 96;
    pub const BILLION: u8 = 97;
    pub const TRILLION: u8 = 98;
    pub const GUARDIAN: u8 = 99;
    pub const NUCLEAR_GEAR: u8 = 100;
    pub const NUCLEAR_STRUCTURE: u8 = 101;
    pub const ALL_NUCLEAR: u8 = 102;
}

/// Unlocked outright in the modes that cannot earn them.
const SPEEDRUN_FREE: [u8; 4] = [28, 95, 97, 98];
const SINGLE_ISLAND_FREE: [u8; 5] = [95, 88, 96, 97, 98];
const MODE_FREE: [u8; 2] = [97, 98];

#[derive(Clone, Debug, PartialEq)]
pub struct Feats {
    pub progress: [f64; FEATS],
    pub unlocked: [bool; FEATS],
    /// The most completed in any game, `totalFeats` of the game's config.
    pub most_ever: u8,
}

impl Default for Feats {
    fn default() -> Self {
        Self {
            progress: [0.0; FEATS],
            unlocked: [false; FEATS],
            most_ever: 0,
        }
    }
}

impl Feats {
    /// `FeatsCompleted`.
    pub fn completed(&self) -> u8 {
        let count = self.unlocked.iter().filter(|&&unlocked| unlocked).count();

        u8::try_from(count).unwrap_or(u8::MAX)
    }

    /// `max(totalFeats, FeatsCompleted)`.
    pub fn total(&self) -> u8 {
        self.most_ever.max(self.completed())
    }
}

/// `NuclearUpgrade` counts this many structures for the whole of feat 102.
fn nuclear_share(count: usize) -> f64 {
    count as f64 / 100.0 * UNLOCKED_AT
}

impl World {
    pub const fn feats(&self) -> &Feats {
        &self.story.feats
    }

    /// Takes over what a save, the config or the host holds.
    pub fn set_feats(&mut self, feats: Feats) {
        self.story.feats = feats;
    }

    /// What carries over from other games: the most feats ever completed, and the
    /// secret that hands out the beets' feat.
    pub fn remember_feats(&mut self, most_ever: u8, not_a_monster: bool) {
        self.story.feats.most_ever = most_ever;

        if not_a_monster {
            self.feat_done(feat::BEETS);
        }
    }

    pub const fn playtime(&self) -> u32 {
        self.story.playtime
    }

    pub const fn set_playtime(&mut self, ticks: u32) {
        self.story.playtime = ticks;
    }

    /// Counts towards a feat that is still locked.
    pub(crate) fn feat_add(&mut self, id: u8, amount: f64) {
        let index = usize::from(id);

        if !self.story.feats.unlocked[index] {
            self.story.feats.progress[index] += amount;
        }
    }

    /// Sets the progress of a feat that is still locked.
    pub(crate) fn feat_set(&mut self, id: u8, value: f64) {
        let index = usize::from(id);

        if !self.story.feats.unlocked[index] {
            self.story.feats.progress[index] = value;
        }
    }

    pub(crate) fn feat_done(&mut self, id: u8) {
        self.feat_set(id, UNLOCKED_AT);
    }

    /// A dungeon was entered unharmed.
    pub(crate) const fn start_unscarred(&mut self) {
        self.story.unscarred = true;
    }

    pub(crate) const fn scar(&mut self) {
        self.story.unscarred = false;
    }

    pub(crate) const fn unscarred(&self) -> bool {
        self.story.unscarred
    }

    /// A structure other than a bridge went up.
    pub(crate) fn feat_built(&mut self) {
        self.feat_add(feat::BUILDER, 5.0);
        self.feat_add(feat::ARCHITECT, 0.5);
    }

    /// A station at `at` finished one craft of an item.
    pub(crate) fn feat_crafted(&mut self, item: u16, at: crate::Vec2) {
        let furnace = self
            .map
            .objects()
            .iter()
            .any(|object| object.position == at && object.name == "objFurnace");

        if furnace {
            self.feat_add(feat::SMELTING, f64::from(0.2_f32));
        }

        if item == crate::registry::id::COIN {
            let minted = if self.character.has(crate::stats::skill::MINTING) {
                12.0
            } else {
                8.0
            };

            self.feat_add(feat::MINTING, minted * f64::from(0.04_f32));
        } else if !furnace {
            self.feat_add(feat::CRAFTING, f64::from(0.01_f32));
        }
    }

    /// A big chest, or a small one of the skull's kind, was opened.
    pub(crate) fn feat_opened(&mut self, big: bool, skull: bool) {
        if big {
            self.feat_add(feat::BIG_CHESTS, 5.0);
            self.feat_add(feat::BIG_CHESTS_MORE, 2.18);
        } else if skull {
            self.feat_done(feat::SKULL_CHEST);
        }
    }

    /// Counts the nuclear structures, after one was made so.
    pub(crate) fn feat_nuclear(&mut self) {
        let count = self
            .map
            .objects()
            .iter()
            .filter(|object| object.upkeep.nuclear)
            .count();

        self.feat_done(feat::NUCLEAR_STRUCTURE);
        self.feat_set(feat::ALL_NUCLEAR, nuclear_share(count));
    }

    /// `FeatWaterproof`: the share of tiles that are neither water nor empty.
    pub(crate) fn feat_waterproof(&mut self) {
        if self.story.feats.unlocked[usize::from(feat::WATERPROOF)] {
            return;
        }

        let tiles = self.map.tiles().len();
        let free = self.waterless_gaps().count();

        if tiles > 0 {
            let value = UNLOCKED_AT - free as f64 / tiles as f64 * UNLOCKED_AT;

            self.feat_set(feat::WATERPROOF, value);
        }
    }

    /// The middles of the tiles that are water or empty with nothing on them.
    fn waterless_gaps(&self) -> impl Iterator<Item = crate::Vec2> {
        (0..crate::MAP_TILES as i32)
            .flat_map(|column| (0..crate::MAP_TILES as i32).map(move |row| (column, row).into()))
            .filter_map(|at: crate::IVec2| {
                let centre = (at.as_vec2() + 0.5) * crate::TILE;

                (!self.map.walkable(centre) && !self.tile_taken(at)).then_some(centre)
            })
    }

    /// Where `theSeeker` points somebody at `from`: the nearest of the tiles the
    /// waterproof feat still misses.
    pub fn nearest_water(&self, from: crate::Vec2) -> Option<crate::Vec2> {
        if self.in_void() || self.story.feats.unlocked[usize::from(feat::WATERPROOF)] {
            return None;
        }

        self.waterless_gaps()
            .min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)))
    }

    /// The progresses that are worked out, and unlocking what has reached the end.
    pub(crate) fn run_feats(&mut self) {
        if self.players.is_empty() {
            return;
        }

        let lands = f64::from(self.progress.lands.count_ones().max(self.character.lands));
        let coins = self.inventory.coins;
        let hearts = f64::from(self.vitals.max_hp);
        let secrets = self.finds().secrets.len() as f64;
        let playtime = f64::from(self.story.playtime);
        let completed = f64::from(self.story.feats.completed());

        self.feat_set(
            feat::TYCOON,
            (lands * 5.0).clamp(0.0, 50.0) + (coins * 0.01).clamp(0.0, 50.0),
        );
        self.feat_set(feat::TOUGH, hearts / 10.0 * UNLOCKED_AT);
        self.feat_set(feat::PLAYTIME, playtime / PLAYTIME_TICKS * UNLOCKED_AT);
        self.feat_set(feat::LANDLORD, lands * 20.0);
        self.feat_set(feat::RICH, coins / 1000.0);
        self.feat_set(feat::RICHER, coins / 10_000.0);
        self.feat_set(feat::ALL_SECRETS, 100.1 - secrets * 7.15);
        self.feat_set(feat::FEATS, completed / 102.0 * UNLOCKED_AT);
        self.feat_set(feat::BILLION, coins / 1e9 * UNLOCKED_AT);
        self.feat_set(feat::TRILLION, coins / 1e12 * UNLOCKED_AT);
        self.unlock_for_mode();
        self.unlock_reached();

        if self.ticks.is_multiple_of(REPORT_PERIOD) {
            self.report_moved_feats();
        }
    }

    fn unlock_for_mode(&mut self) {
        let character: &Character = &self.character;
        let free: &[u8] = if character.is_speed_run() {
            &SPEEDRUN_FREE
        } else if character.is_single_island() {
            &SINGLE_ISLAND_FREE
        } else {
            return;
        };

        for &id in free.iter().chain(&MODE_FREE) {
            let index = usize::from(id);

            self.story.feats.unlocked[index] = true;
            self.story.feats.progress[index] = UNLOCKED_AT;
        }
    }

    fn unlock_reached(&mut self) {
        let mut reached = Vec::new();

        for (id, (unlocked, &progress)) in (0_u8..).zip(
            self.story
                .feats
                .unlocked
                .iter_mut()
                .zip(&self.story.feats.progress),
        ) {
            if !*unlocked && progress >= UNLOCKED_AT {
                *unlocked = true;
                reached.push(id);
            }
        }

        if reached.is_empty() {
            return;
        }

        for id in reached {
            self.changes.push(Change::Feat(id));
        }

        self.report_feats();
        self.sound(Sfx::FeatUnlocked);
        self.request_save();
    }

    /// Guests are told once a bar would look different; they start with what the
    /// world had when they joined.
    fn report_moved_feats(&mut self) {
        let bars = self
            .story
            .feats
            .progress
            .map(|progress| (progress.clamp(0.0, UNLOCKED_AT) * BAR_STEPS) as u16);

        if self
            .story
            .reported
            .replace(bars)
            .is_some_and(|before| before != bars)
        {
            self.report_feats();
        }
    }

    fn report_feats(&mut self) {
        self.changes
            .push(Change::Feats(Box::new(self.story.feats.clone())));
    }

    /// The cosmetic a feat gives, if any.
    pub fn feat_reward(id: u8) -> Option<u8> {
        (0_u8..)
            .zip(registry::cosmetics())
            .find(|(_, cosmetic)| cosmetic.unlock == registry::Unlock::Feat(id))
            .map(|(number, _)| number)
    }
}
