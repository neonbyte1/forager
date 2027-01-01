//! What better pickaxes turn up beside the loot, and the coins of the greedy buff.
//! Odds are those of Forager 4.1.9.

use crate::Sfx;
use crate::gather::COIN;
use crate::stats::skill;
use crate::vitals::buff;
use crate::{PlayerId, Vec2, World, registry};

/// The pickaxes from which a perk is had; better ones keep it.
const SLIME_PICKAXE: u16 = 115;
const GOLDEN_PICKAXE: u16 = 116;
const CRYSTAL_PICKAXE: u16 = 118;
const VOID_PICKAXE: u16 = 281;
const COSMIC_PICKAXE: u16 = 282;
const NUCLEAR_PICKAXE: u16 = 303;
const GEMS: [u16; 4] = [31, 32, 33, 34];
const STAR_FRAGMENT: u16 = 211;
const TOXIC_SLUDGE: u16 = 312;
/// Percent chances out of a hundred.
const JELLY: f32 = 25.0;
const COINS: f32 = 50.0;
const GEM: f32 = 1.0;
const GEM_LUCKY: f32 = 10.0;
const GEM_PROSPECTING: f32 = 5.0;
const STAR: f32 = 2.0;
const SLUDGE: f32 = 3.5;
const HERB_SLUDGE: f32 = 25.0;
const LUCKY_RARE: f32 = 6.0;
/// One, two or three coins, the fewer the likelier.
const COIN_STACKS: [u32; 7] = [1, 1, 1, 1, 2, 2, 3];
/// Percent of hits that shake a coin loose while greedy.
const GREEDY_PERCENT: u32 = 75;

impl World {
    /// Called when a player's swing breaks something; `herb` for what is walked
    /// through.
    pub(crate) fn proc_pickaxe(&mut self, id: PlayerId, position: Vec2, herb: bool) {
        let lucky = self.has_buff(buff::LUCKY);
        let luck = |bonus: f32| if lucky { bonus } else { 0.0 };

        if self.has_buff(buff::ENRAGED) || self.has_gear(id, VOID_PICKAXE) {
            self.perk_blast(id, position);
        }

        if self.has_gear(id, SLIME_PICKAXE) && self.rolls(JELLY) {
            self.drop_item("Forager.jelly".to_owned(), 1, position);
        }

        if self.has_gear(id, GOLDEN_PICKAXE)
            && self.rolls(COINS)
            && let Some(count) = self.rng.pick(&COIN_STACKS)
        {
            self.drop_item(COIN.to_owned(), count, position);
        }

        let mut gem = GEM + luck(GEM_LUCKY);

        if self.character.has(skill::PROSPECTING) {
            gem += GEM_PROSPECTING;
        }

        if self.has_gear(id, CRYSTAL_PICKAXE)
            && self.rolls(gem)
            && let Some(found) = self.rng.pick(&GEMS)
        {
            self.sound(Sfx::GemDrop);
            self.drop_item(registry::key(found).to_owned(), 1, position);
        }

        if self.has_gear(id, COSMIC_PICKAXE) && self.rolls(STAR + luck(LUCKY_RARE)) {
            self.drop_item(registry::key(STAR_FRAGMENT).to_owned(), 1, position);
        }

        let sludge = if herb {
            HERB_SLUDGE
        } else {
            SLUDGE + luck(LUCKY_RARE)
        };

        if self.has_gear(id, NUCLEAR_PICKAXE) && self.rolls(sludge) {
            self.drop_item(registry::key(TOXIC_SLUDGE).to_owned(), 1, position);
        }
    }

    /// `random(0, 100) <= percent`.
    fn rolls(&mut self, percent: f32) -> bool {
        self.rng.between(0.0, 100.0) <= percent
    }

    /// Called for every swing of a player that hits something.
    pub(crate) fn toss_greedy_coin(&mut self, position: Vec2) {
        if self.has_buff(buff::GREEDY) && self.rng.percent(GREEDY_PERCENT) {
            self.sound(Sfx::CoinSpawn);
            self.drop_item(COIN.to_owned(), 1, position);
        }
    }
}
