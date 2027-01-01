//! What resources, dig spots and chests give. Items, amounts and odds are those of
//! Forager 4.1.9.

use crate::gather::COIN;
use crate::map::Biome;
use crate::registry::{self, id};
use crate::rng::Rng;
use crate::stats::{Character, skill};
use crate::vitals::buff;

pub(crate) type Loot = Vec<(&'static str, u32)>;

/// What a stack of `rolled` items becomes: everything that makes gathering give
/// more multiplies here, and the result is rounded as the game does, halves to even.
pub(crate) fn drop_count(rolled: u32, multiplier: f32) -> u32 {
    (rolled as f32 * multiplier).round_ties_even() as u32
}

/// What a rock's frames stand for, two frames each.
const ROCK_ORES: [u16; 4] = [id::STONE, id::IRON_ORE, id::GOLD_ORE, id::COAL];
const VOLCANO_ORES: [u16; 4] = [id::IRON_ORE, id::GOLD_ORE, id::COAL, id::STONE];
/// A crop below this frame is still growing and gives nothing.
const GROWN: u8 = 2;
/// Item and the most one gives; the least is one.
const CROPS: [(&str, u16, u32); 7] = [
    ("objBeet", id::BEET, 1),
    ("objBush", id::BERRY, 4),
    ("objCotton", id::FIBER, 4),
    ("objFlower", id::FLOWER, 1),
    ("objHotPepper", id::HOT_PEPPER, 1),
    ("objPumpkin", id::PUMPKIN, 1),
    ("objWheat", id::WHEAT, 1),
];
const WILD: [(&str, u16, u32); 5] = [
    ("objCactus", id::CACTUS_FRUIT, 3),
    ("objCinderbloom", id::CINDERBLOOM, 1),
    ("objLavender", id::LAVENDER, 1),
    ("objNightshade", id::NIGHTSHADE, 1),
    ("objVoidRose", VOID_ROSE, 1),
];
const MINERALS: [&str; 7] = [
    "objRock",
    "objDesertRock",
    "objVolcanoRock",
    "objObsidianRock",
    "objCrystal",
    "objUraniumRock",
    "objVoidstoneRock",
];
const VOID_STONE: u16 = 212;
const VOID_ROSE: u16 = 216;
const URANIUM: u16 = 311;
const ONYX_RELIC: u16 = 313;
/// Percent of the dig spots of the Void that hold an onyx relic, and what
/// prospecting adds.
const ONYX_PERCENT: (u32, u32) = (10, 5);
/// Percent more gems while lucky.
const LUCKY_GEMS: u32 = 10;
const ROCK_GEM_LANDS: u32 = 3;
/// The chance of a gem from a fallen star, and what prospecting adds to any.
const STAR_GEM: u32 = 10;
const PROSPECTING_GEMS: u32 = 10;
const STARFALL: &str = "objStarfall";
pub(crate) const SPIKE_TRAP: &str = "objSpikes";
const SPIKE_TRAP_ITEM: u16 = 234;
const TREE: &str = "objTree";
const GRAVE: &str = "objGrave";
const GIANT_BEET: &str = "objGiantBeet";
const SMALLER_BEET: &str = "objGiantBeetSmaller";
const GIANT_BEET_YIELD: u32 = 30;
const SMALLER_BEET_YIELD: u32 = 15;

/// Whether breaking this object is something the rules know.
pub(crate) fn breaks(object: &str) -> bool {
    object == TREE
        || object == STARFALL
        || object == GRAVE
        || object == GIANT_BEET
        || object == SMALLER_BEET
        || MINERALS.contains(&object)
        || CROPS.iter().chain(&WILD).any(|&(name, ..)| name == object)
}

/// Whether breaking it would give something: a crop still growing does not.
pub(crate) fn ripe(object: &str, frame: u8) -> bool {
    !CROPS.iter().any(|&(name, ..)| name == object) || frame >= GROWN
}

/// The obelisk buff that raises what breaking an object teaches.
pub(crate) fn obelisk_of(object: &str) -> Option<usize> {
    if object == TREE {
        Some(buff::LUMBERJACKING)
    } else if object == GRAVE || object == STARFALL {
        None
    } else if MINERALS.contains(&object) {
        Some(buff::MINING)
    } else {
        Some(buff::FORAGING)
    }
}

/// What gear and buffs add to what is found.
#[derive(Clone, Copy)]
pub(crate) struct Luck {
    /// Multiplies stacks; it does not touch gems and citrus.
    pub multiplier: f32,
    /// Gems turn up more often.
    pub lucky: bool,
}

/// The percent that skill and buff add to the chance of a gem.
fn gem_bonus(character: &Character, lucky: bool) -> u32 {
    let skilled = if character.has(skill::PROSPECTING) {
        PROSPECTING_GEMS
    } else {
        0
    };

    skilled + if lucky { LUCKY_GEMS } else { 0 }
}

/// What a broken resource leaves behind.
pub(crate) fn resource(
    object: &str,
    frame: u8,
    character: &Character,
    luck: Luck,
    rng: &mut Rng,
) -> Loot {
    let Luck { multiplier, lucky } = luck;
    let ore = |ores: [u16; 4]| ores[usize::from(frame / 2) % ores.len()];
    let mut stack = |item, low, high| {
        (
            registry::key(item),
            drop_count(rng.range(low, high), multiplier),
        )
    };
    // Stacks of stone and ore before skills, and the chance of a gem in percent.
    let (mut stacks, gem): (Vec<(u16, u32, u32)>, u32) = match object {
        "objRock" => (vec![(ore(ROCK_ORES), 2, 4)], 5),
        "objDesertRock" => (vec![(ore(ROCK_ORES), 3, 4), (id::STONE, 1, 2)], 8),
        "objVolcanoRock" => (vec![(ore(VOLCANO_ORES), 4, 6), (id::STONE, 2, 3)], 10),
        "objObsidianRock" => (vec![(id::OBSIDIAN, 4, 6)], 10),
        "objCrystal" => (vec![(id::CRYSTAL, 1, 1)], 10),
        "objVoidstoneRock" => (vec![(VOID_STONE, 4, 6)], 10),
        "objUraniumRock" => (vec![(URANIUM, 4, 6)], 0),
        GRAVE => return vec![stack(id::STONE, 1, 3)],
        GIANT_BEET => return vec![stack(id::BEET, GIANT_BEET_YIELD, GIANT_BEET_YIELD)],
        SMALLER_BEET => return vec![stack(id::BEET, SMALLER_BEET_YIELD, SMALLER_BEET_YIELD)],
        STARFALL => {
            let mut loot = vec![stack(id::STAR_FRAGMENT, 1, 2)];

            if character.has(skill::COAL_MINING) {
                loot.push(stack(id::COAL, 1, 3));
            }

            if rng.percent(STAR_GEM + gem_bonus(character, lucky))
                && let Some(gem) = rng.pick(&id::GEMS)
            {
                loot.push((registry::key(gem), 1));
            }

            return loot;
        }
        SPIKE_TRAP => return vec![(registry::key(SPIKE_TRAP_ITEM), 1)],
        TREE => {
            let mut loot = vec![stack(id::WOOD, 2, 3)];

            if rng.percent(25) {
                loot.push((registry::key(id::CITRUS), 1));
            }

            return loot;
        }
        _ => {
            let grown = |&&(name, ..): &&(&str, u16, u32)| name == object && frame >= GROWN;

            return CROPS
                .iter()
                .find(grown)
                .or_else(|| WILD.iter().find(|&&(name, ..)| name == object))
                .map(|&(_, item, most)| vec![stack(item, 1, most)])
                .unwrap_or_default();
        }
    };

    if character.has(skill::COAL_MINING) {
        stacks.push((id::COAL, 1, 3));
    }

    let extra = u32::from(character.has(skill::MINING));
    let mut loot: Loot = stacks
        .into_iter()
        .map(|(item, low, high)| stack(item, low + extra, high + extra))
        .collect();

    // A stone besides, which no gear or skill multiplies.
    if object == "objUraniumRock" {
        loot.push((registry::key(id::STONE), 1));

        return loot;
    }

    let bonus = gem_bonus(character, lucky);

    // Plain rock holds no gems until there is some land, or a single island.
    let early =
        object == "objRock" && character.lands < ROCK_GEM_LANDS && !character.is_single_island();

    if !early
        && rng.percent(gem + bonus)
        && let Some(gem) = rng.pick(&id::GEMS)
    {
        loot.push((registry::key(gem), 1));
    }

    loot
}

/// What is dug up at a dig spot: sand, and an artifact of the biome, a gem or
/// something ordinary.
pub(crate) fn dig(
    biome: Biome,
    void: bool,
    character: &Character,
    luck: Luck,
    rng: &mut Rng,
) -> Loot {
    /// Artifacts only turn up once this many lands are owned.
    const ARTIFACT_LANDS: u32 = 4;
    let ordinary = [
        registry::key(id::BONE),
        registry::key(id::BONE),
        COIN,
        registry::key(id::ARROW),
    ];

    let prospecting = character.has(skill::PROSPECTING);
    let (artifact_chance, mut gem_chance) = if prospecting { (2, 40) } else { (1, 10) };

    if luck.lucky {
        gem_chance += LUCKY_GEMS;
    }

    let artifact = match biome {
        Biome::Grass => id::FOSSIL,
        Biome::Desert => id::SPHYNX,
        Biome::Graveyard => id::KAPALA,
        Biome::Snow => id::FROZEN_RELIC,
        Biome::Volcano => id::DINO_EGG,
    };
    // In the Void an onyx relic can take the place of what else was found, and
    // there are no artifacts.
    let onyx = if prospecting {
        ONYX_PERCENT.0 + ONYX_PERCENT.1
    } else {
        ONYX_PERCENT.0
    };
    // A single island has no lands to own, and gives the artifacts of every biome.
    let single = character.is_single_island();
    let find = if void && rng.percent(onyx) {
        Some(registry::key(ONYX_RELIC))
    } else if !void && rng.percent(artifact_chance) && (single || character.lands >= ARTIFACT_LANDS)
    {
        if single {
            rng.pick(&id::DUG_ARTIFACTS).map(registry::key)
        } else {
            Some(registry::key(artifact))
        }
    } else if rng.percent(gem_chance) {
        rng.pick(&id::GEMS).map(registry::key)
    } else {
        rng.pick(&ordinary)
    };

    let sand = drop_count(rng.range(1, 2), luck.multiplier);

    std::iter::once((registry::key(id::SAND), sand))
        .chain(find.map(|item| (item, 1)))
        .collect()
}

/// What one small treasure chest holds: coins by the lands owned, and a few gems.
pub(crate) fn small_chest(lands: u32, rng: &mut Rng) -> Loot {
    let coins = lands.saturating_mul(rng.range(5, 10));
    let mut loot = vec![(COIN, coins)];

    for _ in 0..rng.range(1, 3) {
        if let Some(gem) = rng.pick(&id::GEMS) {
            loot.push((registry::key(gem), 1));
        }
    }

    loot
}

/// Gear a big chest can hold, by item number, and its chance to be offered.
struct Cosmetic {
    item: u16,
    percent: u32,
    needs: Needs,
}

/// What has to be true for a piece of gear to be offered.
#[derive(Clone, Copy)]
enum Needs {
    Nothing,
    Bow,
    /// An object of this name somewhere in the world.
    Object(&'static str),
    Lands(u32),
}

const fn cosmetic(item: u16, percent: u32, needs: Needs) -> Cosmetic {
    Cosmetic {
        item,
        percent,
        needs,
    }
}

const GLASSES: u16 = 169;
const TOP_HAT: u16 = 170;
const LANTERN: u16 = 172;
const SHIELD: u16 = 178;
const QUIVER: u16 = 176;
const WINGS: u16 = 177;
const HALO: u16 = 180;
const MASK: u16 = 174;
const FISH_NET: u16 = 300;
const LUNAR_MEDALLION: u16 = 302;
const MERCHANT_MEDALLION: u16 = 301;

const COSMETICS: [Cosmetic; 11] = [
    cosmetic(GLASSES, 100, Needs::Nothing),
    cosmetic(TOP_HAT, 100, Needs::Nothing),
    cosmetic(LANTERN, 100, Needs::Nothing),
    cosmetic(SHIELD, 75, Needs::Nothing),
    cosmetic(QUIVER, 100, Needs::Bow),
    cosmetic(WINGS, 50, Needs::Nothing),
    cosmetic(HALO, 50, Needs::Object(GRAVE)),
    cosmetic(MASK, 75, Needs::Object(GRAVE)),
    cosmetic(FISH_NET, 75, Needs::Object("objFishTrap")),
    cosmetic(LUNAR_MEDALLION, 75, Needs::Lands(12)),
    cosmetic(MERCHANT_MEDALLION, 75, Needs::Lands(12)),
];

impl Cosmetic {
    /// Its category and item, as saves spell them.
    fn spelled(&self) -> Option<(&'static str, &'static str)> {
        let item = registry::item_number(self.item)?;
        let category = registry::category_of_item(item)?;

        Some((category.key, item.key))
    }
}

/// The piece of gear a big chest gives, or `None` if there is nothing new to give,
/// which is when it holds a spirit orb. `owned` takes a category, `stands` an
/// object name.
pub(crate) fn big_chest(
    owned: impl Fn(&str) -> bool,
    stands: impl Fn(&str) -> bool,
    lands: u32,
    rng: &mut Rng,
) -> Option<(&'static str, &'static str)> {
    let eligible: Vec<&Cosmetic> = COSMETICS
        .iter()
        .filter(|cosmetic| {
            cosmetic
                .spelled()
                .is_some_and(|(category, _)| !owned(category))
        })
        .collect();
    let offered: Vec<&Cosmetic> = eligible
        .iter()
        .copied()
        .filter(|cosmetic| match cosmetic.needs {
            Needs::Nothing => true,
            Needs::Bow => owned("Forager.Bow"),
            Needs::Object(name) => stands(name),
            Needs::Lands(needed) => lands >= needed,
        })
        .filter(|cosmetic| rng.percent(cosmetic.percent))
        .collect();
    let offered = if offered.is_empty() {
        eligible
    } else {
        offered
    };
    let index = rng.pick(&(0..offered.len()).collect::<Vec<_>>())?;

    offered.get(index).and_then(|cosmetic| cosmetic.spelled())
}
