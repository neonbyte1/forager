//! What resources, dig spots and chests give. Items, amounts and odds are those of
//! Forager 4.1.9.

use crate::gather::COIN;
use crate::map::Biome;
use crate::rng::Rng;
use crate::stats::{Character, skill};
use crate::vitals::buff;

pub(crate) type Loot = Vec<(&'static str, u32)>;

/// What a stack of `rolled` items becomes: everything that makes gathering give
/// more multiplies here, and the result is rounded as the game does, halves to even.
pub(crate) fn drop_count(rolled: u32, multiplier: f32) -> u32 {
    (rolled as f32 * multiplier).round_ties_even() as u32
}

const STONE: &str = "Forager.stone";
const COAL: &str = "Forager.coal";
const IRON: &str = "Forager.ironore";
const GOLD: &str = "Forager.goldore";
const SAND: &str = "Forager.sand";
const GEMS: [&str; 4] = [
    "Forager.ruby",
    "Forager.emerald",
    "Forager.topaz",
    "Forager.amethyst",
];
/// What a rock's frames stand for, two frames each.
const ROCK_ORES: [&str; 4] = [STONE, IRON, GOLD, COAL];
const VOLCANO_ORES: [&str; 4] = [IRON, GOLD, COAL, STONE];
/// A crop below this frame is still growing and gives nothing.
const GROWN: u8 = 2;
/// Item and the most one gives; the least is one.
const CROPS: [(&str, &str, u32); 7] = [
    ("objBeet", "Forager.beet", 1),
    ("objBush", "Forager.berry", 4),
    ("objCotton", "Forager.fiber", 4),
    ("objFlower", "Forager.flower", 1),
    ("objHotPepper", "Forager.hotpepper", 1),
    ("objPumpkin", "Forager.pumpkin", 1),
    ("objWheat", "Forager.wheat", 1),
];
const WILD: [(&str, &str, u32); 4] = [
    ("objCactus", "Forager.cactusfruit", 3),
    ("objCinderbloom", "Forager.cinderbloom", 1),
    ("objLavender", "Forager.lavender", 1),
    ("objNightshade", "Forager.nightshade", 1),
];
const MINERALS: [&str; 5] = [
    "objRock",
    "objDesertRock",
    "objVolcanoRock",
    "objObsidianRock",
    "objCrystal",
];
/// Percent more gems while lucky.
const LUCKY_GEMS: u32 = 10;
const STARFALL: &str = "objStarfall";
const STAR: &str = "Forager.starfragment";
const TREE: &str = "objTree";
const GRAVE: &str = "objGrave";

/// Whether breaking this object is something the rules know.
pub(crate) fn breaks(object: &str) -> bool {
    object == TREE
        || object == STARFALL
        || object == GRAVE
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

/// What a broken resource leaves behind.
pub(crate) fn resource(
    object: &str,
    frame: u8,
    character: &Character,
    luck: Luck,
    rng: &mut Rng,
) -> Loot {
    let Luck { multiplier, lucky } = luck;
    let ore = |ores: [&'static str; 4]| ores[usize::from(frame / 2) % ores.len()];
    let mut stack = |item, low, high| (item, drop_count(rng.range(low, high), multiplier));
    // Stacks of stone and ore before skills, and the chance of a gem in percent.
    let (mut stacks, gem): (Vec<(&'static str, u32, u32)>, u32) = match object {
        "objRock" => (vec![(ore(ROCK_ORES), 2, 4)], 5),
        "objDesertRock" => (vec![(ore(ROCK_ORES), 3, 4), (STONE, 1, 2)], 8),
        "objVolcanoRock" => (vec![(ore(VOLCANO_ORES), 4, 6), (STONE, 2, 3)], 10),
        "objObsidianRock" => (vec![("Forager.obsidian", 4, 6)], 10),
        "objCrystal" => (vec![("Forager.crystal", 1, 1)], 10),
        GRAVE => return vec![stack(STONE, 1, 3)],
        STARFALL => {
            let mut loot = vec![stack(STAR, 1, 2)];

            if character.has(skill::COAL_MINING) {
                loot.push(stack(COAL, 1, 3));
            }

            return loot;
        }
        TREE => {
            let mut loot = vec![stack("Forager.wood", 2, 3)];

            if rng.percent(25) {
                loot.push(("Forager.citrus", 1));
            }

            return loot;
        }
        _ => {
            let grown = |&&(name, ..): &&(&str, &str, u32)| name == object && frame >= GROWN;

            return CROPS
                .iter()
                .find(grown)
                .or_else(|| WILD.iter().find(|&&(name, ..)| name == object))
                .map(|&(_, item, most)| vec![stack(item, 1, most)])
                .unwrap_or_default();
        }
    };

    if character.has(skill::COAL_MINING) {
        stacks.push((COAL, 1, 3));
    }

    let extra = u32::from(character.has(skill::MINING));
    let mut loot: Loot = stacks
        .into_iter()
        .map(|(item, low, high)| stack(item, low + extra, high + extra))
        .collect();
    let mut bonus = if character.has(skill::PROSPECTING) {
        10
    } else {
        0
    };

    if lucky {
        bonus += LUCKY_GEMS;
    }

    if rng.percent(gem + bonus)
        && let Some(gem) = rng.pick(&GEMS)
    {
        loot.push((gem, 1));
    }

    loot
}

/// What is dug up at a dig spot: sand, and an artifact of the biome, a gem or
/// something ordinary.
pub(crate) fn dig(biome: Biome, character: &Character, luck: Luck, rng: &mut Rng) -> Loot {
    /// Artifacts only turn up once this many lands are owned.
    const ARTIFACT_LANDS: u32 = 4;
    const ORDINARY: [&str; 4] = ["Forager.bone", "Forager.bone", COIN, "Forager.arrow"];

    let prospecting = character.has(skill::PROSPECTING);
    let (artifact_chance, mut gem_chance) = if prospecting { (2, 40) } else { (1, 10) };

    if luck.lucky {
        gem_chance += LUCKY_GEMS;
    }

    let artifact = match biome {
        Biome::Grass => "Forager.fossil",
        Biome::Desert => "Forager.sphynx",
        Biome::Graveyard => "Forager.kapala",
        Biome::Snow => "Forager.frozenrelic",
        Biome::Volcano => "Forager.dinoegg",
    };
    let find = if rng.percent(artifact_chance) && character.lands >= ARTIFACT_LANDS {
        Some(artifact)
    } else if rng.percent(gem_chance) {
        rng.pick(&GEMS)
    } else {
        rng.pick(&ORDINARY)
    };

    let sand = drop_count(rng.range(1, 2), luck.multiplier);

    std::iter::once((SAND, sand))
        .chain(find.map(|item| (item, 1)))
        .collect()
}

/// The coins in one small treasure chest.
pub(crate) const fn small_chest(lands: u32) -> (&'static str, u32) {
    (COIN, lands.saturating_mul(5))
}

/// Gear a big chest can hold: its category and item, and its chance to be offered.
struct Cosmetic {
    category: &'static str,
    item: &'static str,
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

const fn cosmetic(
    category: &'static str,
    item: &'static str,
    percent: u32,
    needs: Needs,
) -> Cosmetic {
    Cosmetic {
        category,
        item,
        percent,
        needs,
    }
}

const COSMETICS: [Cosmetic; 11] = [
    cosmetic(
        "Forager.Glasses",
        "Forager.nerdyglasses",
        100,
        Needs::Nothing,
    ),
    cosmetic("Forager.TopHat", "Forager.tophat", 100, Needs::Nothing),
    cosmetic("Forager.Lantern", "Forager.lantern", 100, Needs::Nothing),
    cosmetic("Forager.Shield", "Forager.shield", 75, Needs::Nothing),
    cosmetic("Forager.Quiver", "Forager.quiver", 100, Needs::Bow),
    cosmetic(
        "Forager.VampireWings",
        "Forager.vampyrwings",
        50,
        Needs::Nothing,
    ),
    cosmetic(
        "Forager.Halo",
        "Forager.holyrelic",
        50,
        Needs::Object(GRAVE),
    ),
    cosmetic(
        "Forager.SkeletonMask",
        "Forager.skeletonmask",
        75,
        Needs::Object(GRAVE),
    ),
    cosmetic(
        "Forager.FishNet",
        "Forager.fishnet",
        75,
        Needs::Object("objFishTrap"),
    ),
    cosmetic(
        "Forager.LunarMedallion",
        "Forager.lunarmedallion",
        75,
        Needs::Lands(12),
    ),
    cosmetic(
        "Forager.MerchantMedallion",
        "Forager.merchant'smedallion",
        75,
        Needs::Lands(12),
    ),
];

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
        .filter(|cosmetic| !owned(cosmetic.category))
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

    offered
        .get(index)
        .map(|cosmetic| (cosmetic.category, cosmetic.item))
}
