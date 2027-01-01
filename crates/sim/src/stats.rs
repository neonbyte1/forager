//! What the players' skills and character change about the rules.

use std::collections::BTreeSet;

/// A swing of a character without skills, in ticks.
const ATTACK_TICKS: f32 = 27.0;

/// The skills that change something here, by their number in the skill grid.
pub(crate) mod skill {
    /// A tenth of what stations make comes out twice.
    pub const DOUBLE_CRAFT: u16 = 3;
    /// Each of these makes furnaces and forges a quarter faster.
    pub const SMELTING: [u16; 2] = [9, 14];
    /// One more of every stone and ore.
    pub const MINING: u16 = 38;
    /// Rocks also give coal.
    pub const COAL_MINING: u16 = 39;
    /// Gems, artifacts and dig finds turn up more often.
    pub const PROSPECTING: u16 = 43;
    /// One more damage per swing.
    pub const STRENGTH: u16 = 52;
}

/// The part of the save's character and progress that the rules read.
#[derive(Clone, Debug, PartialEq)]
pub struct Character {
    /// Damage added to the tool's.
    pub wrath: f32,
    /// Ticks a swing takes.
    pub attack_ticks: f32,
    /// The skills that were learned.
    pub skills: BTreeSet<u16>,
    /// Lands bought.
    pub lands: u32,
}

impl Default for Character {
    fn default() -> Self {
        Self {
            wrath: 0.0,
            attack_ticks: ATTACK_TICKS,
            skills: BTreeSet::new(),
            lands: 1,
        }
    }
}

impl Character {
    pub fn has(&self, skill: u16) -> bool {
        self.skills.contains(&skill)
    }

    /// Work a furnace or forge does per tick.
    pub fn craft_speed(&self) -> f32 {
        const PER_SKILL: f32 = 0.25;

        skill::SMELTING
            .iter()
            .filter(|&&smelting| self.has(smelting))
            .fold(1.0, |speed, _| speed + PER_SKILL)
    }
}
