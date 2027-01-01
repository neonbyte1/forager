//! What better pickaxes turn up beside the loot, and the coins of the greedy buff.
//! Odds are those of Forager 4.1.9.

use crate::gather::COIN;
use crate::stats::skill;
use crate::vitals::buff;
use crate::{Vec2, World};

const GEMS: [&str; 4] = [
    "Forager.ruby",
    "Forager.emerald",
    "Forager.topaz",
    "Forager.amethyst",
];
/// Chances out of a thousand.
const JELLY: u32 = 250;
const COINS: u32 = 500;
const GEM: u32 = 10;
const GEM_PROSPECTING: u32 = 50;
const GEM_LUCKY: u32 = 100;
const STAR: u32 = 20;
const SLUDGE: u32 = 35;
const LUCKY_RARE: u32 = 60;
/// One, two or three coins, the fewer the likelier.
const COIN_STACKS: [u32; 7] = [1, 1, 1, 1, 2, 2, 3];
/// Percent of hits that shake a coin loose while greedy.
const GREEDY_PERCENT: u32 = 75;

impl World {
    /// Called when a player's swing breaks something.
    pub(crate) fn proc_pickaxe(&mut self, position: Vec2) {
        let lucky = self.has_buff(buff::LUCKY);
        let rare = |base| base + if lucky { LUCKY_RARE } else { 0 };
        let found = match self.tool() {
            "Forager.slimepickaxe" => self.rng.per_mille(JELLY).then_some(("Forager.jelly", 1)),
            "Forager.goldenpickaxe" => {
                if self.rng.per_mille(COINS) {
                    self.rng.pick(&COIN_STACKS).map(|count| (COIN, count))
                } else {
                    None
                }
            }
            "Forager.crystalpickaxe" => {
                let mut chance = GEM;

                if self.character.has(skill::PROSPECTING) {
                    chance += GEM_PROSPECTING;
                }

                if lucky {
                    chance += GEM_LUCKY;
                }

                if self.rng.per_mille(chance) {
                    self.rng.pick(&GEMS).map(|gem| (gem, 1))
                } else {
                    None
                }
            }
            "Forager.cosmicpickaxe" => self
                .rng
                .per_mille(rare(STAR))
                .then_some(("Forager.starfragment", 1)),
            "Forager.nuclearpickaxe" => self
                .rng
                .per_mille(rare(SLUDGE))
                .then_some(("Forager.toxicsludge", 1)),
            _ => None,
        };

        if let Some((item, count)) = found {
            self.drop_item(item.to_owned(), count, position);
        }
    }

    /// Called for every swing of a player that hits something.
    pub(crate) fn toss_greedy_coin(&mut self, position: Vec2) {
        if self.has_buff(buff::GREEDY) && self.rng.percent(GREEDY_PERCENT) {
            self.drop_item(COIN.to_owned(), 1, position);
        }
    }
}
