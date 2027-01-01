//! What resources, dig spots and chests give. Items, amounts and odds are those of
//! Forager 4.1.9.

use crate::gather::COIN;
use crate::map::Biome;
use crate::rng::Rng;
use crate::stats::{Character, skill};

pub(crate) type Loot = Vec<(&'static str, u32)>;

const STONE: &str = "Forager.stone";
const COAL: &str = "Forager.coal";
const IRON: &str = "Forager.ironore";
const GOLD: &str = "Forager.goldore";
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
const CROPS: [(&str, &str); 7] = [
    ("objBeet", "Forager.beet"),
    ("objBush", "Forager.berry"),
    ("objCotton", "Forager.fiber"),
    ("objFlower", "Forager.flower"),
    ("objHotPepper", "Forager.hotpepper"),
    ("objPumpkin", "Forager.pumpkin"),
    ("objWheat", "Forager.wheat"),
];
const WILD: [(&str, &str); 4] = [
    ("objCactus", "Forager.cactusfruit"),
    ("objCinderbloom", "Forager.cinderbloom"),
    ("objLavender", "Forager.lavender"),
    ("objNightshade", "Forager.nightshade"),
];
const MINERALS: [&str; 5] = [
    "objRock",
    "objDesertRock",
    "objVolcanoRock",
    "objObsidianRock",
    "objCrystal",
];
const TREE: &str = "objTree";
const GRAVE: &str = "objGrave";

/// Whether breaking this object is something the rules know.
pub(crate) fn breaks(object: &str) -> bool {
    object == TREE
        || object == GRAVE
        || MINERALS.contains(&object)
        || CROPS.iter().chain(&WILD).any(|&(name, _)| name == object)
}

/// What a broken resource leaves behind.
pub(crate) fn resource(object: &str, frame: u8, character: &Character, rng: &mut Rng) -> Loot {
    let ore = |ores: [&'static str; 4]| ores[usize::from(frame / 2) % ores.len()];
    // Stacks of stone and ore, and the chance of a gem in percent.
    let (mut stacks, gem): (Loot, u32) = match object {
        "objRock" => (vec![(ore(ROCK_ORES), 2)], 5),
        "objDesertRock" => (vec![(ore(ROCK_ORES), 3), (STONE, 1)], 8),
        "objVolcanoRock" => (vec![(ore(VOLCANO_ORES), 4), (STONE, 2)], 10),
        "objObsidianRock" => (vec![("Forager.obsidian", 4)], 10),
        "objCrystal" => (vec![("Forager.crystal", 1)], 10),
        GRAVE => return vec![(STONE, 1)],
        TREE => {
            let mut loot = vec![("Forager.wood", 2)];

            if rng.percent(25) {
                loot.push(("Forager.citrus", 1));
            }

            return loot;
        }
        _ => {
            let grown = |&&(name, _): &&(&str, &str)| name == object && frame >= GROWN;

            return CROPS
                .iter()
                .find(grown)
                .or_else(|| WILD.iter().find(|&&(name, _)| name == object))
                .map(|&(_, item)| vec![(item, 1)])
                .unwrap_or_default();
        }
    };

    if character.has(skill::MINING) {
        for (_, count) in &mut stacks {
            *count += 1;
        }
    }

    if character.has(skill::COAL_MINING) {
        stacks.push((COAL, 1));
    }

    let bonus = if character.has(skill::PROSPECTING) {
        10
    } else {
        0
    };

    if rng.percent(gem + bonus)
        && let Some(gem) = rng.pick(&GEMS)
    {
        stacks.push((gem, 1));
    }

    stacks
}

/// What is dug up at a dig spot: sand, and an artifact of the biome, a gem or
/// something ordinary.
pub(crate) fn dig(biome: Biome, character: &Character, rng: &mut Rng) -> Loot {
    /// Artifacts only turn up once this many lands are owned.
    const ARTIFACT_LANDS: u32 = 4;
    const ORDINARY: [&str; 4] = ["Forager.bone", "Forager.bone", COIN, "Forager.arrow"];

    let prospecting = character.has(skill::PROSPECTING);
    let (artifact_chance, gem_chance) = if prospecting { (2, 40) } else { (1, 10) };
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

    std::iter::once("Forager.sand")
        .chain(find)
        .map(|item| (item, 1))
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
