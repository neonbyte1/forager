//! What turns up by itself, and when: the 48 spawn entries of Forager 4.1.9. A kind
//! is drawn with the weight of the terms that hold.

use crate::map::Biome;

#[derive(Debug, PartialEq, Eq)]
pub struct Spawn {
    pub number: u8,
    pub object: &'static str,
    /// Empty for what never turns up by itself.
    pub terms: &'static [Term],
}

#[derive(Debug, PartialEq, Eq)]
pub struct Term {
    pub weight: u32,
    /// All have to hold.
    pub when: &'static [Cond],
}

/// A limit on how many of something there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    Number(u32),
    Lands,
    HalfLands,
    /// One and a half for each land.
    LandsAndHalf,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Cond {
    In(Biome),
    NotIn(Biome),
    /// `random(0, 100) <= percent`.
    Chance(u32),
    /// A chance in percent that a skill or a piece of gear raises.
    ChanceWith {
        percent: u32,
        skill: (u16, u32),
        gear: (u16, u32),
    },
    /// A chance in percent equal to the player's level.
    ChanceOfLevel,
    CoinFlip,
    /// More lands than this, or a single island.
    LandsAboveOrSingle(u32),
    LandsAtLeast(u32),
    LandsAbove(u32),
    LevelAtLeast(u32),
    /// A level of `level` or `lands` lands.
    LevelOrLands {
        level: u32,
        lands: u32,
    },
    Single,
    Classic,
    Hard,
    Night,
    Skill(u16),
    /// A chance in percent, or this gear worn.
    ChanceOrGear(u32, u16),
    /// Fewer of the listed objects than the cap, counted together.
    Fewer(&'static [&'static str], Cap),
    /// At most this many of an item in stock.
    StockAtMost(u16, u32),
    /// No more than this percent of energy left.
    EnergyAtMost(u32),
    /// A starfall is armed for tonight.
    StarfallArmed,
    /// Any one of these lists holds entirely.
    Any(&'static [&'static [Cond]]),
}

const fn entry(number: u8, object: &'static str, terms: &'static [Term]) -> Spawn {
    Spawn {
        number,
        object,
        terms,
    }
}

const fn when(when: &'static [Cond]) -> Term {
    Term { weight: 1, when }
}

use Biome::{Desert, Grass, Graveyard, Snow, Volcano};
use Cond::{
    Any, Chance, ChanceOfLevel, ChanceOrGear, ChanceWith, Classic, CoinFlip, EnergyAtMost, Fewer,
    Hard, In, LandsAbove, LandsAboveOrSingle, LandsAtLeast, LevelAtLeast, LevelOrLands, Night,
    NotIn, Single, Skill, StarfallArmed, StockAtMost,
};

const FARMING: u16 = 32;
const ASTROLOGY: u16 = 63;
const BERRY: u16 = 54;
const PINK_BOW: u16 = 171;
const LUNAR_MEDALLION: u16 = 302;

/// Cotton and flowers grow on grass past the first land, and anywhere with farming.
const GARDEN: &[Term] = &[when(&[Any(&[
    &[In(Grass), LandsAboveOrSingle(1), Chance(25)],
    &[Skill(FARMING), Chance(30)],
])])];
/// Cows and chickens share a cap.
const LIVESTOCK: &[Term] = &[when(&[
    In(Grass),
    CoinFlip,
    LandsAboveOrSingle(2),
    ChanceOrGear(15, PINK_BOW),
    Fewer(&["objCow", "objChicken"], Cap::Lands),
])];
/// Undead boars and skeleton archers come on hard nights.
const UNDEAD_BOARS: &[Term] = &[when(&[Night, Hard, Chance(50), LandsAtLeast(5)])];
const ARCHERS: &[Term] = &[when(&[Night, Hard, Chance(50), LandsAtLeast(3)])];

#[rustfmt::skip]
pub(super) static SPAWNS: [Spawn; 48] = [
    entry(0, "objTree", &[when(&[NotIn(Volcano)])]),
    entry(1, "objRock", &[when(&[In(Grass)])]),
    entry(2, "objBush", &[
        when(&[In(Grass), StockAtMost(BERRY, 20), Chance(50)]),
        when(&[In(Grass), EnergyAtMost(20), Fewer(&["objBush"], Cap::Number(4))]),
    ]),
    entry(3, "objCotton", GARDEN),
    entry(4, "objFlower", GARDEN),
    entry(5, "objBeet", &[when(&[In(Grass), Skill(FARMING), Chance(25)])]),
    entry(6, "objWheat", &[when(&[In(Grass), Skill(FARMING), Chance(25)])]),
    entry(7, "objFairy", &[when(&[In(Grass), Chance(5), Fewer(&["objFairy"], Cap::Lands)])]),
    entry(8, "objSlime", &[when(&[In(Grass), LandsAboveOrSingle(1), Chance(40)])]),
    entry(9, "objCow", LIVESTOCK),
    entry(10, "objChicken", LIVESTOCK),
    entry(11, "objBoar", &[when(&[In(Grass), LandsAboveOrSingle(3), Chance(25)])]),
    entry(12, "objDemon", &[
        when(&[In(Grass), Single, Night, LevelAtLeast(15), Chance(15)]),
        when(&[In(Volcano), Chance(50), Fewer(&["objDemon"], Cap::LandsAndHalf)]),
    ]),
    entry(13, "objSkeleton", &[
        when(&[In(Grass), Night, Classic, LevelOrLands { level: 8, lands: 6 }, ChanceOfLevel]),
        when(&[In(Grass), Night, Single, Chance(33)]),
        when(&[Night, Hard, Chance(50)]),
    ]),
    entry(14, "objDesertRock", &[when(&[In(Desert)])]),
    entry(15, "objCactus", &[when(&[In(Desert), Chance(50)])]),
    entry(16, "objHotPepper", &[when(&[In(Desert), Chance(25)])]),
    entry(17, "objBeetle", &[when(&[In(Desert), Chance(25), Fewer(&["objBeetle"], Cap::Lands)])]),
    entry(18, "objWatcher", &[when(&[In(Desert), LandsAbove(5), Chance(15)])]),
    entry(19, "objGrave", &[when(&[In(Graveyard)])]),
    entry(20, "objNightshade", &[when(&[In(Graveyard), Chance(25)])]),
    entry(21, "objPumpkin", &[when(&[In(Graveyard), Chance(25)])]),
    entry(22, "objCrystal", &[when(&[In(Snow)])]),
    entry(23, "objLavender", &[when(&[In(Snow), Chance(25)])]),
    entry(24, "objButterfly", &[when(&[In(Snow), Chance(25), Fewer(&["objButterfly"], Cap::Lands)])]),
    entry(25, "objSheep", &[when(&[In(Snow), ChanceOrGear(30, PINK_BOW), Fewer(&["objSheep"], Cap::Lands)])]),
    entry(26, "objWizrob", &[when(&[In(Snow), LandsAbove(5), Chance(20)])]),
    entry(27, "objVolcanoRock", &[when(&[In(Volcano)])]),
    entry(28, "objVolcanoRockBig", &[when(&[In(Volcano)])]),
    entry(29, "objObsidianRock", &[when(&[In(Volcano)])]),
    entry(30, "objCinderbloom", &[when(&[In(Volcano), Chance(50)])]),
    entry(31, "objDeathMoth", &[when(&[In(Volcano), Chance(25), Fewer(&["objDeathMoth"], Cap::Lands)])]),
    entry(32, "objDigSpot", &[when(&[Fewer(&["objDigSpot"], Cap::HalfLands)])]),
    entry(33, "objTorchBug", &[when(&[Night, Fewer(&["objTorchBug"], Cap::HalfLands)])]),
    entry(34, "objStarfallSpawner", &[when(&[
        StarfallArmed,
        Night,
        LandsAboveOrSingle(9),
        ChanceWith { percent: 10, skill: (ASTROLOGY, 1), gear: (LUNAR_MEDALLION, 1) },
    ])]),
    entry(35, "objUndeadBoar", UNDEAD_BOARS),
    entry(36, "objSkeletonArcher", ARCHERS),
    entry(37, "objVoidRose", &[]),
    entry(38, "objVoidstoneRock", &[]),
    entry(39, "objThunderSpirit", &[]),
    entry(40, "objThunderSpiritBoss", &[]),
    entry(41, "objWizrobBoss", &[]),
    entry(42, "objSlimeKing", &[]),
    entry(43, "objSkeletonKing", &[]),
    entry(44, "objDarkBeet", &[]),
    entry(45, "objDemonBoss", &[]),
    entry(46, "objTrader", &[]),
    entry(47, "objUraniumRock", &[]),
];
