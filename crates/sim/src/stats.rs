//! What the players' skills and character change about the rules.

use std::collections::BTreeSet;

/// A swing of a character without skills, in ticks.
const ATTACK_TICKS: f32 = 27.0;
/// World pixels a new character walks per tick.
const MAX_SPEED: f32 = 1.005;
/// How fast a new character speeds up and slows down.
const GRIP: f32 = 0.15;

/// The skills that change something here, by their number in the skill grid.
pub(crate) mod skill {
    /// Building teaches something.
    pub const BUILDING: u16 = 0;
    /// Structures are cheaper and sturdier, and vaults hold more.
    pub const ARCHITECTURE: u16 = 23;
    pub const BARGAIN: u16 = 24;
    /// Structures mend by themselves.
    pub const AUTOREPAIR: u16 = 27;
    /// Markets offer twice as much.
    pub const SUPPLY: u16 = 28;
    /// A bank beside another works half as fast again.
    pub const BANKING: u16 = 26;
    /// Lands are cheaper.
    pub const COLONIZATION: u16 = 30;
    /// Fish traps catch sooner.
    pub const FISHING: u16 = 37;
    /// A tenth of what stations make comes out twice.
    pub const DOUBLE_CRAFT: u16 = 3;
    /// Digging also turns up coal.
    pub const DIG_COAL: u16 = 7;
    /// Furnaces and forges work a quarter faster.
    pub const SMELTING: u16 = 9;
    /// Sewing stations work a quarter faster.
    pub const SEWING: u16 = 4;
    /// Each of these makes the structures of its group a quarter faster.
    pub const ENGINEERING: u16 = 14;
    pub const PROWESS: u16 = 46;
    pub const CONJURATION: u16 = 59;
    /// Power plants and lighthouses reach further.
    pub const LOGISTICS: u16 = 31;
    /// What stations make is gathered without walking over it.
    pub const AUTOMATION: u16 = 11;
    /// One more of every stone and ore.
    pub const MINING: u16 = 38;
    /// Rocks also give coal.
    pub const COAL_MINING: u16 = 39;
    /// Gems, artifacts and dig finds turn up more often.
    pub const PROSPECTING: u16 = 43;
    /// Enemies drop coins.
    pub const HUNTING: u16 = 36;
    /// Bosses leave half as much again.
    pub const BOSS_LOOT: u16 = 44;
    /// Blows take a quarter more from bosses.
    pub const BOSS_SLAYER: u16 = 60;
    /// Arrows fly in threes.
    pub const ARCHERY: u16 = 40;
    /// A kill gives back energy.
    pub const BLOODLUST: u16 = 56;
    /// One more damage per swing.
    pub const STRENGTH: u16 = 52;
    /// Droids hit twice as hard.
    pub const DROID_POWER: u16 = 15;
    /// Forges strike more coins.
    pub const MINTING: u16 = 16;
    /// A quarter more experience from plants.
    pub const HARVEST: u16 = 33;
    /// Minerals can be eaten.
    pub const EDIBLE_MINERALS: u16 = 42;
    /// Food gives more energy, and experience.
    pub const GLUTTONY: u16 = 45;
    /// More of all experience.
    pub const EXPERIENCE: u16 = 48;
    /// A better chance to dodge.
    pub const DODGE: u16 = 53;
    /// Buffs last longer and potions teach something.
    pub const SPELLBIND: u16 = 57;
    /// Shrines rest half as long.
    pub const DEVOTION: u16 = 62;
}

/// The part of the save's character and progress that the rules read.
#[derive(Clone, Debug, PartialEq)]
pub struct Character {
    /// Damage added to the tool's.
    pub wrath: f32,
    /// Ticks a swing takes.
    pub attack_ticks: f32,
    /// World pixels walked per tick.
    pub max_speed: f32,
    /// How fast walking speeds up and slows down, per tick.
    pub acceleration: f32,
    pub friction: f32,
    /// Items, by their number in the game's list, that cannot be crafted yet.
    pub locked: BTreeSet<u16>,
    /// The skills that were learned.
    pub skills: BTreeSet<u16>,
    /// Lands bought.
    pub lands: u32,
    /// The kind of game: classic, a single island or hard among them.
    pub mode: u8,
}

/// The kinds of game, as `GameMode` numbers them.
const CLASSIC: u8 = 0;
const SPEED_RUN: u8 = 2;
const SINGLE_ISLAND: u8 = 1;
const HARD: u8 = 3;

impl Default for Character {
    fn default() -> Self {
        Self {
            wrath: 0.0,
            attack_ticks: ATTACK_TICKS,
            max_speed: MAX_SPEED,
            acceleration: GRIP,
            friction: GRIP,
            locked: BTreeSet::new(),
            skills: BTreeSet::new(),
            lands: 1,
            mode: CLASSIC,
        }
    }
}

impl Character {
    pub fn has(&self, skill: u16) -> bool {
        self.skills.contains(&skill)
    }

    pub const fn is_classic(&self) -> bool {
        self.mode == CLASSIC
    }

    pub const fn is_speed_run(&self) -> bool {
        self.mode == SPEED_RUN
    }

    pub const fn is_single_island(&self) -> bool {
        self.mode == SINGLE_ISLAND
    }

    pub const fn is_hard(&self) -> bool {
        self.mode == HARD
    }
}
