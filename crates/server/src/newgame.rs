//! A save slot for a game nobody has played yet, written as Forager 4.1.9 writes
//! one, with its first island laid out.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use forager_assets::Assets;
use forager_save::{Field, SaveFile, Value};
use forager_sim::registry::{self, Category, Item};
use forager_sim::{
    BUFFS, Character, Finds, Layouts, MAP_TILES, Progress, Toolbar, Vec2, Vitals, vec2,
};

use crate::furnish::world_of;
use crate::slot::{CHARACTER, FLOORS, GAME_FILE, GLOBALS, OVERWORLD_FILE, ZONE_DATA, load_slot};
use crate::store::StoreError;
use crate::writeback::{Original, local_seconds, written_back};

/// Where a new character stands.
const START: Vec2 = vec2(672.0, 672.0);
const INFO: [u8; 4] = *b"INFO";
const MODS: [u8; 4] = *b"MODS";
const ZONE: [u8; 4] = *b"ZONE";
const VERSIONS: [(&str, &str); 3] = [
    ("GameVersion", "4.1.9"),
    ("SaveVersion", "2.30"),
    ("ModdingVersion", "1.0.1"),
];
const NOTHING: &str = ".";
const MAIN_ZONE: &str = "Forager.main";
const ZONES: [&str; 3] = [MAIN_ZONE, "Forager.void", "Forager.debug"];
const ZONE_FOLDER: &str = "Zones";
/// Slot folders the game offers.
const SLOTS: u32 = 200;
const SINGLE_ISLAND: u8 = 1;
/// The landfill recipe, which a single island does not have.
const LANDFILL: u16 = 186;
const DAY: u8 = 1;
/// The basic pickaxe, backpack and wallet.
const WORN: [u16; 3] = [114, 148, 154];
const LANDS: u16 = 49;
const SCALE: u8 = 2;
const MARKET_RESTOCK: u32 = 36_000;
/// Ticks the weather waits at most.
const WEATHER: u32 = 108_000;
const FEATS: u16 = 103;
const COSMETICS: u16 = 123;
const STARTING_COSMETICS: [u16; 5] = [0, 63, 82, 92, 93];
const OUTFIT: [&str; 4] = [
    "Forager.basichead",
    "Forager.basicbody",
    "Forager.basicbackpack",
    "Forager.nowings",
];
const BUNDLES: usize = 8;
const BUNDLE_ITEMS: usize = 10;
const HINTS: usize = 4;
const PUZZLES: [u8; 7] = [0, 0, 0, 0, 0, 1, 0];
const SOCKETS: usize = 4;
/// The room instances of the chests not yet opened.
const INVENTORY_PLACES: usize = 40;
const STARTING_SLOTS: u8 = 16;
/// Lists of a zone that start out empty.
const ZONE_LISTS: [&str; 10] = [
    "Instances",
    "Bridges",
    "Bombs",
    "NoSave",
    "Entities",
    "Dirt",
    "DigSpots",
    "Herbs",
    "Resources",
    "ModObjects",
];

/// What the player chooses for a new game.
#[derive(Clone, Copy, Debug, Default)]
pub struct NewGame {
    /// Classic, single island, speedrun or hard, as `GameMode` numbers them.
    pub mode: u8,
    pub cheats: bool,
}

/// The layouts of the lands and the words of their signposts, from the files beside
/// `data.win`.
pub fn layouts(assets: &Assets) -> Option<Layouts> {
    let text = assets.companion("data.txt").ok()?;
    let words = assets.companion("local/english.json").ok()?;
    let first = translation(&words, "signpost0")?;
    let second = translation(&words, "signpost1")?;

    Layouts::parse(&text, [&first, &second])
}

/// One entry of a file of translations, a flat object of strings.
fn translation(json: &str, key: &str) -> Option<String> {
    let after = &json[json.find(&format!("\"{key}\""))? + key.len() + 2..];
    let value = after.trim_start().strip_prefix(':')?.trim_start();
    let mut characters = value.strip_prefix('"')?.chars();
    let mut text = String::new();

    loop {
        match characters.next()? {
            '"' => return Some(text),
            '\\' => text.push(match characters.next()? {
                'n' => '\n',
                other => other,
            }),
            other => text.push(other),
        }
    }
}

/// A folder below `progress` for a new game, whose number neither it nor the
/// original's `saves` uses.
pub fn new_progress_slot(saves: Option<&Path>, progress: &Path) -> Option<PathBuf> {
    (0..SLOTS)
        .find(|&number| unused(progress, number) && saves.is_none_or(|saves| unused(saves, number)))
        .map(|number| progress.join(format!("saveData{number}")))
}

fn unused(folder: &Path, number: u32) -> bool {
    !folder.join(format!("savefile{number}.txt")).exists()
        && !folder.join(format!("saveData{number}")).exists()
}

/// Writes a new game into `folder`, which must not hold one.
pub fn new_slot(folder: &Path, game: NewGame, assets: &Assets) -> Result<(), StoreError> {
    if folder.join(GAME_FILE).exists() {
        return Err(StoreError::Occupied);
    }

    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let blank = blank(game, local_seconds(), since.as_nanos() as u64)?;
    let slot = load_slot(&blank.game, &blank.overworld)?;
    let (mut world, _) = world_of(slot, assets);

    if !world.start_game() {
        return Err(StoreError::Layouts);
    }

    let out = written_back(&blank, &world, START, Some(0))?;
    let files = [
        (GAME_FILE, out.game.to_bytes()?),
        (OVERWORLD_FILE, out.overworld.to_bytes()?),
    ];

    fs::create_dir_all(folder.join(ZONE_FOLDER))?;

    for (file, bytes) in files {
        fs::write(folder.join(file), bytes)?;
    }

    Ok(())
}

fn text(value: &str) -> Value {
    Value::Text(value.as_bytes().to_vec())
}

fn id(value: &str) -> Value {
    Value::Id(value.as_bytes().to_vec())
}

fn boolean(value: bool) -> Value {
    Value::Bool(u8::from(value))
}

fn array(kind: Value, items: impl IntoIterator<Item = Value>) -> Value {
    Value::Array {
        kind: kind.kind(),
        items: items.into_iter().collect(),
    }
}

fn texts(items: &[&str]) -> Value {
    array(text(""), items.iter().map(|item| text(item)))
}

fn point(at: Vec2) -> Value {
    array(Value::F32(0.0), [Value::F32(at.x), Value::F32(at.y)])
}

fn numbers(items: &[i32]) -> Value {
    array(
        Value::U32(0),
        items.iter().map(|&item| Value::U32(item.unsigned_abs())),
    )
}

fn bits(len: u16, set: impl IntoIterator<Item = u16>) -> Value {
    let mut bytes = vec![0; usize::from(len.div_ceil(8))];

    for bit in set {
        bytes[usize::from(bit / 8)] |= 1 << (bit % 8);
    }

    Value::Bits { len, bytes }
}

fn put(
    save: &mut SaveFile,
    chunk: [u8; 4],
    fields: impl IntoIterator<Item = (&'static str, Value)>,
) -> Result<(), StoreError> {
    for (name, value) in fields {
        save.push(chunk, name, value)?;
    }

    Ok(())
}

fn record(
    save: &mut SaveFile,
    fields: impl IntoIterator<Item = (&'static str, Value)>,
) -> Result<Vec<Field>, StoreError> {
    fields
        .into_iter()
        .map(|(name, value)| save.intern(name, value).map_err(StoreError::from))
        .collect()
}

/// The two files of a game before its first island.
fn blank(game: NewGame, seconds: u64, seed: u64) -> Result<Original, StoreError> {
    let mut data = SaveFile::new(&[
        (INFO, false),
        (GLOBALS, true),
        (CHARACTER, true),
        (MODS, true),
        (ZONE, false),
    ]);

    put(
        &mut data,
        INFO,
        VERSIONS.map(|(name, version)| (name, text(version))),
    )?;
    globals(&mut data, game, seconds, seed)?;
    character(&mut data, game)?;
    put(
        &mut data,
        ZONE,
        [
            ("ZoneCurrent", text(MAIN_ZONE)),
            ("ZoneMapping", texts(&ZONES)),
        ],
    )?;

    let mut overworld = SaveFile::new(&[(ZONE_DATA, true)]);

    put(&mut overworld, ZONE_DATA, [("Position", point(START))])?;

    for list in ZONE_LISTS {
        put(
            &mut overworld,
            ZONE_DATA,
            [(list, Value::Records(Vec::new()))],
        )?;
    }

    let water = (0..MAP_TILES * MAP_TILES).map(|_| Value::U16(0));

    put(
        &mut overworld,
        ZONE_DATA,
        [("TerrainData", array(Value::U16(0), water))],
    )?;

    for list in FLOORS {
        put(&mut overworld, ZONE_DATA, [(list, numbers(&[]))])?;
    }

    Ok(Original {
        game: data,
        overworld,
    })
}

fn globals(save: &mut SaveFile, game: NewGame, seconds: u64, seed: u64) -> Result<(), StoreError> {
    let fresh = Progress::default();
    let mut state = seed;
    let mut weather = || {
        // A step of a linear congruential generator; only the spread matters.
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);

        (state >> 33) as u32 % (WEATHER + 1)
    };
    let pools = fresh
        .pool
        .iter()
        .map(|pool| {
            let blocks = pool.iter().map(|&block| Value::U8(block));

            record(save, [("Pool", array(Value::U8(0), blocks))])
        })
        .collect::<Result<_, _>>()?;
    let bundles = (0..BUNDLES)
        .map(|_| {
            let counts = (0..BUNDLE_ITEMS).map(|_| Value::U8(0));

            record(
                save,
                [
                    ("Counts", array(Value::U8(0), counts)),
                    ("Complete", boolean(false)),
                    ("Collected", boolean(false)),
                ],
            )
        })
        .collect::<Result<_, _>>()?;

    put(
        save,
        GLOBALS,
        [
            ("GameMode", Value::U8(game.mode)),
            ("GameTimer", Value::U32(0)),
            ("SpeedrunTimer", Value::U32(0)),
            ("SpeedrunFinished", boolean(false)),
            ("WeatherSnowTimer", Value::U32(weather())),
            ("WeatherSmokeTimer", Value::U32(weather())),
            ("WeatherDustTimer", Value::F32(weather() as f32)),
            ("WeatherRainTimer", Value::F32(weather() as f32)),
            ("LightState", Value::U8(DAY)),
            ("PinRecipe", id(NOTHING)),
            ("PinType", text("item")),
            ("BankCoins", text("0")),
            ("DeathCount", Value::U16(0)),
            ("Scale", Value::U8(SCALE)),
            ("Playtime", Value::U32(0)),
            (
                "Timestamp",
                Value::U32(u32::try_from(seconds).unwrap_or(u32::MAX)),
            ),
            ("PlayerLevel", Value::U32(1)),
            ("PlayerPoints", Value::U32(0)),
            ("PlayerPosition", point(START)),
            ("Coins", text("0")),
            ("ChestsOpened", Value::U8(0)),
            ("ScrollTimer", Value::U16(0)),
            (
                "SkullGalaxy",
                array(id(""), (0..SOCKETS).map(|_| id(NOTHING))),
            ),
            ("MarketRestock", Value::U32(MARKET_RESTOCK)),
            ("SlimeRitual", boolean(false)),
            ("SnailRitual", boolean(false)),
            ("AssignedDroids", Value::U16(0)),
            ("PetType", Value::U8(0)),
            ("CheatsEnabled", boolean(game.cheats)),
            (
                "Hints",
                array(boolean(false), (0..HINTS).map(|_| boolean(false))),
            ),
            ("Pure", boolean(true)),
            ("Puzzles", array(Value::U8(0), PUZZLES.map(Value::U8))),
            ("SkillsLearned", Value::U8(0)),
            (
                "SkillsUnlocked",
                array(
                    Value::I8(0),
                    fresh.skills.iter().map(|&state| Value::I8(state)),
                ),
            ),
            ("FeatsCompleted", Value::U8(0)),
            ("FeatsUnlocked", bits(FEATS, [])),
            (
                "FeatsProgress",
                array(Value::F32(0.0), (0..FEATS).map(|_| Value::F32(0.0))),
            ),
            ("CosmeticData", texts(&OUTFIT)),
            ("CosmeticUnlocks", bits(COSMETICS, STARTING_COSMETICS)),
            ("ModCosmeticUnlocks", Value::Records(Vec::new())),
            ("LandsOwned", bits(LANDS, [])),
            ("LandsPool", Value::Records(pools)),
            ("Chests", numbers(&Finds::default().chests)),
            ("Secrets", numbers(&Finds::default().secrets)),
            ("Droids", array(Value::U16(0), [])),
            ("Bundles", Value::Records(bundles)),
            ("ActiveModIDs", texts(&[])),
        ],
    )
}

fn character(save: &mut SaveFile, game: NewGame) -> Result<(), StoreError> {
    let stats = Character::default();
    let vitals = Vitals::default();
    let fresh = Progress::default();
    let toolbar = Toolbar::default();
    let worn = |category: &Category| {
        category
            .items
            .first()
            .and_then(|&number| registry::item_number(number))
            .filter(|item| WORN.contains(&item.number))
            .map_or(NOTHING, |item| item.key)
    };
    let gear = registry::categories()
        .iter()
        .map(|category| {
            record(
                save,
                [
                    ("Category", text(category.key)),
                    ("Item", id(worn(category))),
                    ("Toolbar", boolean(category.hotbar)),
                ],
            )
        })
        .collect::<Result<_, _>>()?;
    let shown = registry::categories()
        .iter()
        .filter(|category| category.hotbar)
        .map(|category| Value::U16(category.number.into()));
    let unlocked = registry::items()
        .iter()
        .filter(|item: &&Item| {
            item.unlocked && !(game.mode == SINGLE_ISLAND && item.number == LANDFILL)
        })
        .map(|item| item.number);
    let items = u16::try_from(registry::items().len()).unwrap_or(u16::MAX);
    let structures = u16::try_from(registry::structures().len()).unwrap_or(u16::MAX);

    put(
        save,
        CHARACTER,
        [
            ("Position", point(START)),
            ("Direction", Value::I8(1)),
            ("HP", Value::U8(vitals.hp)),
            ("MaxHP", Value::U8(vitals.max_hp)),
            ("Energy", Value::F32(vitals.energy)),
            ("MaxEnergy", Value::F32(vitals.max_energy)),
            ("EnergyDrain", Value::F32(vitals.energy)),
            ("EnergyGain", Value::F32(-1.0)),
            ("Experience", Value::F32(0.0)),
            ("ExperienceGain", Value::F32(0.0)),
            ("ExperienceCap", Value::F32(vitals.next_level)),
            ("AttackSpeed", Value::F32(stats.attack_ticks)),
            ("Friction", Value::F32(stats.friction)),
            ("Acceleration", Value::F32(stats.acceleration)),
            ("MaxSpeed", Value::F32(stats.max_speed)),
            ("Wrath", Value::F32(0.0)),
            (
                "Buffs",
                array(Value::U16(0), (0..BUFFS).map(|_| Value::U16(0))),
            ),
            (
                "Toolbar",
                array(id(""), toolbar.items.iter().map(|item| id(item))),
            ),
            ("ToolbarLocked", boolean(false)),
            ("ToolbarGearWhitelist", array(Value::U16(0), shown)),
            ("ToolbarSelected", Value::U8(0)),
            ("GearData", Value::Records(gear)),
            ("InventorySize", Value::U8(STARTING_SLOTS)),
            (
                "InventoryData",
                array(id(""), (0..INVENTORY_PLACES).map(|_| id(NOTHING))),
            ),
            (
                "InventoryCounts",
                array(text(""), (0..INVENTORY_PLACES).map(|_| text("0"))),
            ),
            ("ItemUnlocks", bits(items, unlocked)),
            ("ModItemUnlocks", Value::Records(Vec::new())),
            (
                "StructureUnlocks",
                bits(
                    structures,
                    fresh.structures.iter().map(|&number| number.into()),
                ),
            ),
            (
                "StructureScaling",
                array(
                    Value::F32(0.0),
                    fresh
                        .scaling
                        .iter()
                        .map(|&scaling| Value::F32(scaling as f32)),
                ),
            ),
        ],
    )
}

#[cfg(test)]
mod tests;
