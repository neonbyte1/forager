//! Turns a save slot of the original game into a world. Reads only.

use std::path::Path;
use std::{fs, io};

use crate::store::Store;
use forager_save::{Field, SaveFile, Value};
use forager_sim::registry;
use forager_sim::{
    Area, BUFFS, Building, Character, Clock, FLOOR_KINDS, Finds, ICE, Inventory, Job, Kind,
    LANTERN_DOWN, Map, Object, PROGRESS, Person, Pin, Progress, Riddle, Station, Storage, TRADER,
    Tile, Toolbar, Vec2, Vitals, WEATHERS, vec2,
};

/// The slot's progress and character, below its folder.
pub(crate) const GAME_FILE: &str = "Data.cin";
/// The slot's overworld, below its folder.
pub(crate) const OVERWORLD_FILE: &str = "Zones/Forager.main.cin";
/// What GameMaker writes for a value that was never set.
const UNDEFINED: &str = "<undefined>";
pub(crate) const GLOBALS: [u8; 4] = *b"GLOB";
pub(crate) const CHARACTER: [u8; 4] = *b"CHAR";
/// An empty inventory slot.
pub(crate) const NOTHING: &str = ".";
/// Saves list dig spots apart from other objects, without a name.
pub(crate) const DIG_SPOTS: &str = "DigSpots";
pub(crate) const BOMBS: &str = "Bombs";
pub(crate) const SLIME_RITUAL: &str = "SlimeRitual";
/// The global list of puzzle progress.
pub(crate) const PUZZLES: &str = "Puzzles";
/// The global lists of the chests of rooms opened and the walls broken, by instance
/// id, and how many chests that were.
pub(crate) const CHESTS: &str = "Chests";
pub(crate) const SECRETS: &str = "Secrets";
pub(crate) const CHESTS_OPENED: &str = "ChestsOpened";
/// Ticks until the next spell of each kind of weather, in the order of
/// `forager_sim::SNOW` to `SMOKE`.
pub(crate) const WEATHER_TIMERS: [&str; WEATHERS] = [
    "WeatherSnowTimer",
    "WeatherDustTimer",
    "WeatherRainTimer",
    "WeatherSmokeTimer",
];
/// Ticks into the time of day, and which it is.
pub(crate) const TIMER: &str = "GameTimer";
pub(crate) const RUN_TIMER: &str = "SpeedrunTimer";
pub(crate) const RUN_FINISHED: &str = "SpeedrunFinished";
pub(crate) const LIGHT: &str = "LightState";
/// Whether a pillar that is pushed in stays so.
pub(crate) const DOWN: &str = "Down";
/// The ice left on a frozen chest.
pub(crate) const MELT: &str = "Melt";
/// The objects whose records say whether they are pushed in.
pub(crate) const PUSHED: [&str; 2] = ["objVolcanoPushDownPillar", "objRunicPillar"];
/// The object that stores items.
const VAULT: &str = "objVault";
/// The list of gear below the character.
pub(crate) const GEAR: &str = "GearData";
/// The place in the hotbar of what the character has in hand.
pub(crate) const SELECTED: &str = "ToolbarSelected";
pub(crate) const TOOLBAR: &str = "Toolbar";
pub(crate) const PIN_RECIPE: &str = "PinRecipe";
pub(crate) const PIN_TYPE: &str = "PinType";
pub(crate) const TOOLBAR_LOCKED: &str = "ToolbarLocked";
pub(crate) const TOOLBAR_GEAR: &str = "ToolbarGearWhitelist";
/// The looks of the droids that follow the players.
pub(crate) const DROIDS: &str = "Droids";
pub(crate) const ASSIGNED_DROIDS: &str = "AssignedDroids";
/// A structure without a droid.
pub(crate) const NO_DROID: i16 = -4;
/// The list of dug tiles.
pub(crate) const DIRT: &str = "Dirt";
/// The dirt sprite of a tile, without and with water.
pub(crate) const DIRT_SPRITES: [&str; 2] = ["sprDirt", "sprDirtIrrigated"];
/// Lists of the cells that have each kind of floor.
pub(crate) const FLOORS: [&str; FLOOR_KINDS as usize] = [
    "TilemapRoad",
    "TilemapRailroad",
    "TilemapBrick",
    "TilemapCosmic",
    "TilemapElectronic",
    "TilemapGlass",
    "TilemapIron",
    "TilemapPlastic",
    "TilemapRoyal",
    "TilemapSlime",
    "TilemapSteel",
    "TilemapStone",
    "TilemapVoid",
];
/// The global list of what lies in the graveyard tower's sockets.
pub(crate) const SOCKETS: &str = "SkullGalaxy";
pub(crate) const LANDS_OWNED: &str = "LandsOwned";
pub(crate) const TERRAIN: &str = "TerrainData";
pub(crate) const BRIDGES: &str = "Bridges";
pub(crate) const LANDS_POOL: &str = "LandsPool";
pub(crate) const POOL: &str = "Pool";
pub(crate) const SKILLS: &str = "SkillsUnlocked";
pub(crate) const SKILLS_LEARNED: &str = "SkillsLearned";
pub(crate) const STRUCTURE_UNLOCKS: &str = "StructureUnlocks";
pub(crate) const ITEM_UNLOCKS: &str = "ItemUnlocks";
pub(crate) const SCALING: &str = "StructureScaling";
const SPIKES: &str = "objSpikes";
const SPIKE_STRUCTURE: u8 = 42;
/// Built things whose record names no structure.
const UNNAMED: [(&str, u8); 2] = [("objDummy", 40), ("objLocomotive", 41)];
/// The colour of what was not dyed.
pub(crate) const UNDYED: u32 = 0x00FF_FFFF;
pub(crate) const MARKET_RESTOCK: &str = "MarketRestock";
pub(crate) const PET_TYPE: &str = "PetType";
pub(crate) const BANK_COINS: &str = "BankCoins";
const BANK: &str = "objBank";
const QUARRY: &str = "objQuarry";
/// Plants have no health of their own.
pub(crate) const PLANT_HEALTH: f32 = 1.0;
pub(crate) const ZONE_DATA: [u8; 4] = *b"DATA";
/// Lists of placed things that have an object name.
pub(crate) const OBJECT_LISTS: [&str; 3] = ["Instances", "Herbs", "Entities"];

pub use self::automation::Economy;
pub(crate) use self::automation::{economy, keeps, ticks, upkeep, whole};
pub(crate) use self::ground::{dirt_cell, dirt_position};
pub use self::story::Saga;

use self::ground::dig_marks;
use self::records::{building, dig_spot};

#[derive(Debug, thiserror::Error)]
pub enum SlotError {
    #[error("cannot read {0}")]
    Read(&'static str, #[source] io::Error),
    #[error("cannot parse {0}")]
    Parse(&'static str, #[source] forager_save::Error),
    #[error("the save has no usable {0}")]
    Missing(&'static str),
}

/// A loaded save slot.
pub struct Slot {
    pub map: Map,
    pub player: Vec2,
    pub inventory: Inventory,
    /// Item, count and place of what lies on the ground, and whether it comes to the
    /// players by itself.
    pub drops: Vec<(String, u32, Vec2, bool)>,
    /// Every gear category and what is in it.
    pub gear: Vec<(String, String)>,
    pub character: Character,
    pub toolbar: Toolbar,
    /// The recipe pinned to the screen.
    pub pin: Option<Pin>,
    /// The box "lock toolbar" of the save.
    pub toolbar_locked: bool,
    /// What lies in the graveyard tower's sockets.
    pub sockets: Vec<String>,
    /// The progress of the puzzles.
    pub puzzles: [u8; PROGRESS],
    /// What was found in dungeons and other rooms.
    pub finds: Finds,
    /// The time of day.
    pub clock: Clock,
    /// The countdowns to the weather the save holds.
    pub weather: [Option<f32>; WEATHERS],
    pub vitals: Vitals,
    /// The looks of the free droids, and how many tend structures.
    pub droids: (Vec<u16>, u16),
    /// Where bombs lie, which are armed again.
    pub bombs: Vec<Vec2>,
    /// Whether the slime portal was fed.
    pub slime_ritual: bool,
    /// Lands, skills and what may be built.
    pub progress: Progress,
    /// What is kept about each structure, by its object's id.
    pub buildings: Vec<(u32, Building)>,
    /// The plants that grow.
    pub sprouts: Vec<u32>,
    /// Ticks until the markets restock, the coins banks ever made and the pet.
    pub economy: Economy,
    /// Feats, cosmetics, the museum and the other things of the story.
    pub saga: Saga,
    /// What people are up to, by their object's id.
    pub people: Vec<(u32, Person)>,
    /// The traders, with what they offer.
    pub traders: Vec<(u32, Vec<(u16, u32)>)>,
    /// The enemies the last of which leaves a chest.
    pub bearers: Vec<u32>,
    /// The deaths each saved boss of a sigil has seen, by its id.
    pub bosses: Vec<(u32, u32)>,
    /// Where progress goes; without one nothing is written.
    pub store: Option<Store>,
}

pub fn read_slot(folder: &Path) -> Result<Slot, SlotError> {
    let parse = |file: &'static str| {
        let bytes = fs::read(folder.join(file)).map_err(|error| SlotError::Read(file, error))?;

        SaveFile::parse(&bytes).map_err(|error| SlotError::Parse(file, error))
    };

    load_slot(&parse(GAME_FILE)?, &parse(OVERWORLD_FILE)?)
}

pub fn load_slot(game: &SaveFile, overworld: &SaveFile) -> Result<Slot, SlotError> {
    let globals = game
        .chunk(GLOBALS)
        .ok_or(SlotError::Missing("GLOB chunk"))?
        .fields();
    let zone = overworld
        .chunk(ZONE_DATA)
        .ok_or(SlotError::Missing("DATA chunk"))?
        .fields();
    // Where the player stands. `GLOB.PlayerPosition` does not move with them.
    let player = game
        .chunk(CHARACTER)
        .ok_or(SlotError::Missing("CHAR chunk"))?
        .fields();
    let player = game
        .value(player, "Position")
        .and_then(point)
        .ok_or(SlotError::Missing("player position"))?;
    let tiles = items(overworld, zone, TERRAIN)?
        .iter()
        .map(tile)
        .collect::<Option<_>>()
        .ok_or(SlotError::Missing("TerrainData"))?;
    let bridges: Vec<Vec2> = records(overworld, zone, BRIDGES)?
        .iter()
        .map(|record| {
            overworld
                .value(record, "Position")
                .and_then(point)
                .ok_or(SlotError::Missing("bridge position"))
        })
        .collect::<Result<_, _>>()?;
    let mut objects = Vec::new();
    let mut buildings = Vec::new();
    let mut sprouts = Vec::new();
    let mut people = Vec::new();
    let mut traders = Vec::new();
    let mut bearers = Vec::new();
    let mut bosses = Vec::new();
    let deaths = death_count(game, globals);

    for list in OBJECT_LISTS {
        for record in records(overworld, zone, list)? {
            let mut object = object(overworld, record).ok_or(SlotError::Missing(list))?;

            object.id = u32::try_from(objects.len()).map_err(|_| SlotError::Missing(list))?;

            if object.structure.is_some() {
                buildings.push((object.id, building(overworld, record)));
            }

            if grows(overworld, record, &object) {
                sprouts.push(object.id);
            }

            if let Some(person) = story::person(overworld, record, &object.name) {
                people.push((object.id, person));
            }

            if object.name == TRADER {
                traders.push((object.id, story::offers(overworld, record)));
            }

            if matches!(
                overworld.value(record, story::DROPS_CHEST),
                Some(Value::Bool(1..))
            ) {
                bearers.push(object.id);
            }

            if let Some(&Value::U16(came)) = overworld.value(record, "Deaths") {
                bosses.push((object.id, deaths.saturating_sub(came.into())));
            }

            objects.push(object);
        }
    }

    for record in records(overworld, zone, DIG_SPOTS)? {
        let id = u32::try_from(objects.len()).map_err(|_| SlotError::Missing(DIG_SPOTS))?;

        objects.push(dig_spot(overworld, record, id).ok_or(SlotError::Missing(DIG_SPOTS))?);
    }

    let drops = records(overworld, zone, "Resources")?
        .iter()
        .map(|record| dropped(overworld, record).ok_or(SlotError::Missing("Resources")))
        .collect::<Result<_, _>>()?;
    let inventory = inventory(game, globals)?;
    let gear = gear(game)?;
    let character = character(game, globals)?;
    let toolbar = toolbar(game)?;
    let toolbar_locked = locked(game);
    let pin = pin(game, globals);
    let vitals = vitals(game, globals)?;
    let droids = droids(game, globals);
    let sockets = match game.value(globals, SOCKETS) {
        Some(Value::Array { items, .. }) => items.iter().filter_map(string).collect(),
        _ => Vec::new(),
    };
    let puzzles = puzzles(game, globals);
    let clock = clock(game, globals);
    let weather = weather(game, globals);
    let finds = finds(game, globals);

    let mut map =
        Map::overworld(tiles, &bridges, objects).ok_or(SlotError::Missing("TerrainData"))?;

    dig_marks(overworld, zone, &mut map)?;

    // A save that never held a bomb has no list of them.
    let bombs = records(overworld, zone, BOMBS)
        .unwrap_or_default()
        .iter()
        .map(|record| {
            overworld
                .value(record, "Position")
                .and_then(point)
                .ok_or(SlotError::Missing(BOMBS))
        })
        .collect::<Result<_, _>>()?;
    let slime_ritual = matches!(game.value(globals, SLIME_RITUAL), Some(Value::Bool(1..)));
    let progress = progress(game, globals)?;
    let economy = economy(game, globals);

    Ok(Slot {
        saga: story::saga(game, globals),
        people,
        traders,
        bearers,
        bosses,
        economy,
        map,
        progress,
        buildings,
        sprouts,
        bombs,
        slime_ritual,
        player,
        inventory,
        drops,
        gear,
        character,
        toolbar,
        toolbar_locked,
        pin,
        sockets,
        puzzles,
        finds,
        clock,
        weather,
        vitals,
        droids,
        store: None,
    })
}

/// Lands, skills and what may be built. A list the save lacks stays as in a new
/// game.
pub(crate) fn progress(game: &SaveFile, globals: &[Field]) -> Result<Progress, SlotError> {
    let character = game
        .chunk(CHARACTER)
        .ok_or(SlotError::Missing("CHAR chunk"))?
        .fields();
    let mut progress = Progress::default();

    if let Some(Value::Bits { len, bytes }) = game.value(globals, LANDS_OWNED) {
        progress.lands = set_bits(*len, bytes).fold(0, |lands, land| lands | 1 << (land % 64));
    }

    if let Some(Value::Records(pools)) = game.value(globals, LANDS_POOL) {
        for (pool, record) in progress.pool.iter_mut().zip(pools) {
            if let Some(Value::Array { items, .. }) = game.value(record, POOL) {
                *pool = items
                    .iter()
                    .filter_map(|item| match *item {
                        Value::U8(block) => Some(block),
                        _ => None,
                    })
                    .collect();
            }
        }
    }

    if let Some(Value::Array { items, .. }) = game.value(globals, SKILLS) {
        for (state, item) in progress.skills.iter_mut().zip(items) {
            if let Value::I8(saved) = *item {
                *state = saved;
            }
        }
    }

    if let Some(&Value::U8(learned)) = game.value(globals, SKILLS_LEARNED) {
        progress.learned = learned;
    }

    if let Some(Value::Bits { len, bytes }) = game.value(character, STRUCTURE_UNLOCKS) {
        progress.structures = set_bits(*len, bytes)
            .filter_map(|structure| u8::try_from(structure).ok())
            .collect();
    }

    if let Some(Value::Array { items, .. }) = game.value(character, SCALING) {
        for (scaling, item) in progress.scaling.iter_mut().zip(items) {
            if let Value::F32(saved) = *item
                && saved.is_finite()
                && saved >= 1.0
            {
                *scaling = saved.into();
            }
        }
    }

    Ok(progress)
}

/// The numbers of the bits that are set.
pub(crate) fn set_bits(len: u16, bytes: &[u8]) -> impl Iterator<Item = u16> {
    (0..len).filter(|&bit| {
        bytes
            .get(usize::from(bit / 8))
            .is_some_and(|byte| byte & (1 << (bit % 8)) != 0)
    })
}

/// Whether a plant's record, or its picture, says it still grows.
fn grows(save: &SaveFile, record: &[Field], object: &Object) -> bool {
    /// Plants that start to grow again if found less than grown.
    const REGROWING: [&str; 2] = ["objBush", "objFlower"];
    const GROWN: u8 = 2;

    matches!(save.value(record, "Grows"), Some(Value::Bool(1..)))
        || REGROWING.contains(&object.name.as_str()) && object.frame < GROWN
}

/// The progress of each puzzle; a save without the list has none.
fn puzzles(game: &SaveFile, globals: &[Field]) -> [u8; PROGRESS] {
    let mut progress = [0; PROGRESS];

    if let Some(Value::Array { items, .. }) = game.value(globals, PUZZLES) {
        for (entry, item) in progress.iter_mut().zip(items) {
            if let Value::U8(value) = *item {
                *entry = value;
            }
        }
    }

    progress
}

/// The chests opened and walls broken; a save without the lists has none.
pub(crate) fn finds(game: &SaveFile, globals: &[Field]) -> Finds {
    let list = |name, fresh: Vec<i32>| match game.value(globals, name) {
        Some(Value::Array { items, .. }) => items
            .iter()
            .filter_map(|item| match *item {
                Value::U32(instance) => i32::try_from(instance).ok(),
                _ => None,
            })
            .collect(),
        _ => fresh,
    };
    let fresh = Finds::default();

    Finds {
        chests: list(CHESTS, fresh.chests),
        secrets: list(SECRETS, fresh.secrets),
        chests_opened: match game.value(globals, CHESTS_OPENED) {
            Some(&Value::U8(count)) => count,
            _ => 0,
        },
    }
}

pub(crate) fn weather(game: &SaveFile, globals: &[Field]) -> [Option<f32>; WEATHERS] {
    WEATHER_TIMERS.map(|name| match game.value(globals, name) {
        Some(&Value::U32(ticks)) => Some(ticks as f32),
        Some(&Value::I32(ticks)) => Some(ticks as f32),
        Some(&Value::F32(ticks)) => Some(ticks),
        _ => None,
    })
}

pub(crate) fn death_count(game: &SaveFile, globals: &[Field]) -> u32 {
    match game.value(globals, "DeathCount") {
        Some(&Value::U16(count)) => count.into(),
        _ => 0,
    }
}

/// The time of day; a save without one is in daylight.
pub(crate) fn clock(game: &SaveFile, globals: &[Field]) -> Clock {
    let timer = match game.value(globals, TIMER) {
        Some(&Value::U32(timer)) => timer,
        _ => 0,
    };

    let run = match game.value(globals, RUN_TIMER) {
        Some(&Value::U32(run)) => run,
        _ => 0,
    };
    let finished = matches!(game.value(globals, RUN_FINISHED), Some(&Value::Bool(1)));

    match game.value(globals, LIGHT) {
        Some(&Value::U8(state)) => Clock::new(state, timer).unwrap_or_default(),
        _ => Clock::default(),
    }
    .with_run(run, finished)
}

/// What a puzzle object's record says it remembers.
pub(crate) fn riddle(save: &SaveFile, record: &[Field]) -> Riddle {
    Riddle {
        solved: matches!(save.value(record, "Solved"), Some(Value::Bool(1..))),
        socket: save
            .value(record, "Socket")
            .and_then(string)
            .filter(|item| item != NOTHING),
        thawed: match save.value(record, MELT) {
            Some(&Value::F32(left)) if left.is_finite() => (ICE - left).clamp(0.0, ICE),
            _ => 0.0,
        },
        burn: 0,
        frozen: 0,
    }
}

fn inventory(game: &SaveFile, globals: &[Field]) -> Result<Inventory, SlotError> {
    let character = game
        .chunk(CHARACTER)
        .ok_or(SlotError::Missing("CHAR chunk"))?
        .fields();
    let Some(&Value::U8(size)) = game.value(character, "InventorySize") else {
        return Err(SlotError::Missing("InventorySize"));
    };
    let ids = items(game, character, "InventoryData")?;
    let counts = items(game, character, "InventoryCounts")?;
    let coins = game
        .value(globals, "Coins")
        .and_then(number)
        .ok_or(SlotError::Missing("Coins"))?;
    let mut inventory = Inventory::empty(usize::from(size));

    for (index, slot) in inventory.slots.iter_mut().enumerate() {
        *slot = ids
            .get(index)
            .zip(counts.get(index))
            .and_then(|(id, count)| stack(id, count));
    }

    inventory.coins = coins;

    Ok(inventory)
}

fn gear(game: &SaveFile) -> Result<Vec<(String, String)>, SlotError> {
    let character = game
        .chunk(CHARACTER)
        .ok_or(SlotError::Missing("CHAR chunk"))?
        .fields();
    let text = |record, name| game.value(record, name).and_then(string);

    records(game, character, GEAR)?
        .iter()
        .map(|record| {
            text(record, "Category")
                .zip(text(record, "Item"))
                .ok_or(SlotError::Missing(GEAR))
        })
        .collect()
}

pub(crate) fn locked(game: &SaveFile) -> bool {
    game.chunk(CHARACTER).is_some_and(|character| {
        matches!(
            game.value(character.fields(), TOOLBAR_LOCKED),
            Some(Value::Bool(1..))
        )
    })
}

/// The pinned recipe. A structure is named with the letters of the item of the
/// same number.
pub(crate) fn pin(game: &SaveFile, globals: &[Field]) -> Option<Pin> {
    let name = game.value(globals, PIN_RECIPE).and_then(string)?;
    let number = registry::item_of(&name)?.number;

    match game.value(globals, PIN_TYPE).and_then(string)?.as_str() {
        "structure" => u8::try_from(number).ok().map(Pin::Structure),
        _ => Some(Pin::Item(number)),
    }
    .filter(|pin| pin.exists())
}

/// What the hotbar shows. A save without one of the lists shows nothing of that.
fn toolbar(game: &SaveFile) -> Result<Toolbar, SlotError> {
    let character = game
        .chunk(CHARACTER)
        .ok_or(SlotError::Missing("CHAR chunk"))?
        .fields();
    let list = |name| match game.value(character, name) {
        Some(Value::Array { items, .. }) => items.as_slice(),
        _ => &[],
    };
    // Numbers of gear categories, in the order they are shown.
    let shown = list(TOOLBAR_GEAR)
        .iter()
        .filter_map(|number| match *number {
            Value::U16(number) => u8::try_from(number).ok(),
            _ => None,
        })
        .filter_map(registry::category_number)
        .map(|category| category.key.to_owned())
        .collect();

    Ok(Toolbar {
        gear: shown,
        items: list(TOOLBAR).iter().filter_map(string).collect(),
        selected: match game.value(character, SELECTED) {
            Some(&Value::U8(selected)) => selected,
            _ => 0,
        },
    })
}

/// What of the character the rules read. A value the save lacks stays at that of a
/// new character.
fn character(game: &SaveFile, globals: &[Field]) -> Result<Character, SlotError> {
    /// A learned skill; others are locked or merely available.
    const LEARNED: i8 = 2;

    let fields = game
        .chunk(CHARACTER)
        .ok_or(SlotError::Missing("CHAR chunk"))?
        .fields();
    let mut character = Character::default();

    if let Some(&Value::F32(wrath)) = game.value(fields, "Wrath") {
        character.wrath = wrath;
    }

    character.mode = match game.value(globals, "GameMode") {
        Some(&Value::U8(mode)) => mode,
        Some(&Value::I32(mode)) => u8::try_from(mode).unwrap_or_default(),
        Some(&Value::U32(mode)) => u8::try_from(mode).unwrap_or_default(),
        _ => character.mode,
    };

    for (name, value) in [
        ("AttackSpeed", &mut character.attack_ticks),
        ("MaxSpeed", &mut character.max_speed),
        ("Acceleration", &mut character.acceleration),
        ("Friction", &mut character.friction),
    ] {
        if let Some(saved) = game.value(fields, name).and_then(positive) {
            *value = saved;
        }
    }

    if let Some(Value::Bits { len, bytes }) = game.value(fields, "ItemUnlocks") {
        character.locked = (0..*len)
            .filter(|&item| {
                bytes
                    .get(usize::from(item / 8))
                    .is_some_and(|byte| byte & (1 << (item % 8)) == 0)
            })
            .collect();
    }

    if let Some(Value::Array { items, .. }) = game.value(globals, "SkillsUnlocked") {
        character.skills = (0..)
            .zip(items)
            .filter(|&(_, state)| *state == Value::I8(LEARNED))
            .map(|(skill, _)| skill)
            .collect();
    }

    if let Some(Value::Bits { bytes, .. }) = game.value(globals, "LandsOwned") {
        character.lands = bytes.iter().map(|byte| byte.count_ones()).sum();
    }

    Ok(character)
}

/// Hearts, energy, experience and buffs. A value the save lacks stays at that of a
/// new character.
pub(crate) fn vitals(game: &SaveFile, globals: &[Field]) -> Result<Vitals, SlotError> {
    let fields = game
        .chunk(CHARACTER)
        .ok_or(SlotError::Missing("CHAR chunk"))?
        .fields();
    let mut vitals = Vitals::default();

    for (name, value) in [("HP", &mut vitals.hp), ("MaxHP", &mut vitals.max_hp)] {
        if let Some(&Value::U8(saved)) = game.value(fields, name) {
            *value = saved;
        }
    }

    for (name, value) in [
        ("Energy", &mut vitals.energy),
        ("MaxEnergy", &mut vitals.max_energy),
        ("EnergyGain", &mut vitals.energy_gain),
        // What the experience bar is still climbing to.
        ("ExperienceGain", &mut vitals.experience),
        ("ExperienceCap", &mut vitals.next_level),
    ] {
        if let Some(&Value::F32(saved)) = game.value(fields, name)
            && saved.is_finite()
        {
            *value = saved.max(0.0);
        }
    }

    vitals.next_level = vitals.next_level.max(1.0);

    if let Some(Value::Array { items, .. }) = game.value(fields, "Buffs") {
        for (left, item) in vitals.buffs.iter_mut().zip(items.iter().take(BUFFS)) {
            if let Value::U16(ticks) = *item {
                *left = ticks;
            }
        }
    }

    for (name, value) in [
        ("PlayerLevel", &mut vitals.level),
        ("PlayerPoints", &mut vitals.points),
    ] {
        if let Some(&Value::U32(saved)) = game.value(globals, name) {
            *value = saved;
        }
    }

    Ok(vitals)
}

/// The looks of the free droids, and how many tend structures.
fn droids(game: &SaveFile, globals: &[Field]) -> (Vec<u16>, u16) {
    let free = match game.value(globals, DROIDS) {
        Some(Value::Array { items, .. }) => items
            .iter()
            .filter_map(|item| match *item {
                Value::U16(skin) => Some(skin),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    let assigned = match game.value(globals, ASSIGNED_DROIDS) {
        Some(&Value::U16(assigned)) => assigned,
        _ => 0,
    };

    (free, assigned)
}

/// A stat as the save holds it, if it makes sense.
pub(crate) fn positive(value: &Value) -> Option<f32> {
    match *value {
        Value::F32(value) if value.is_finite() && value > 0.0 => Some(value),
        _ => None,
    }
}

/// What a station's record says it is doing.
pub(crate) fn job(save: &SaveFile, record: &[Field]) -> Option<Job> {
    let text = |name| save.value(record, name).and_then(string);
    let Some(&Value::U32(progress)) = save.value(record, "CraftTime") else {
        return None;
    };

    Some(Job {
        item: text("CraftItem")?,
        last: text("CraftOrig")?,
        remaining: number(save.value(record, "CraftCount")?)? as u32,
        progress: progress as f32,
        infinite: matches!(save.value(record, "CraftInf"), Some(Value::Bool(1..))),
    })
}

/// The slots of a vault.
pub(crate) fn storage(save: &SaveFile, record: &[Field]) -> Option<Storage> {
    let list = |name| match save.value(record, name) {
        Some(Value::Array { items, .. }) => Some(items),
        _ => None,
    };
    let (ids, counts) = (list("Items")?, list("Counts")?);

    Some(
        ids.iter()
            .zip(counts)
            .map(|(id, count)| stack(id, count))
            .collect(),
    )
}

/// The content of a slot, `None` if it is empty.
pub(crate) fn stack(id: &Value, count: &Value) -> Option<(String, u32)> {
    let id = string(id).filter(|id| id != NOTHING)?;
    let count = number(count).filter(|&count| count >= 1.0)?;

    Some((id, count as u32))
}

pub(crate) fn string(value: &Value) -> Option<String> {
    match value {
        Value::Text(bytes) | Value::Id(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
        _ => None,
    }
}

/// The game writes many numbers as text.
pub(crate) fn number(value: &Value) -> Option<f64> {
    string(value)?
        .parse()
        .ok()
        .filter(|number: &f64| number.is_finite())
}

fn dropped(save: &SaveFile, record: &[Field]) -> Option<(String, u32, Vec2, bool)> {
    let item = save.value(record, "Item").and_then(string)?;
    let count = save.value(record, "Stack").and_then(number)?;
    let position = save.value(record, "Position").and_then(point)?;

    let collect = matches!(save.value(record, "Collect"), Some(Value::Bool(1..)));

    Some((item, count as u32, position, collect))
}

pub(crate) fn items<'a>(
    save: &SaveFile,
    fields: &'a [Field],
    name: &'static str,
) -> Result<&'a [Value], SlotError> {
    match save.value(fields, name) {
        Some(Value::Array { items, .. }) => Ok(items),
        _ => Err(SlotError::Missing(name)),
    }
}

pub(crate) fn records<'a>(
    save: &SaveFile,
    fields: &'a [Field],
    name: &'static str,
) -> Result<&'a [Vec<Field>], SlotError> {
    match save.value(fields, name) {
        Some(Value::Records(records)) => Ok(records),
        _ => Err(SlotError::Missing(name)),
    }
}

pub(crate) fn point(value: &Value) -> Option<Vec2> {
    let Value::Array { items, .. } = value else {
        return None;
    };
    let [Value::F32(x), Value::F32(y)] = items[..] else {
        return None;
    };

    Some(vec2(x, y)).filter(|point| point.is_finite())
}

/// The low byte is the ground, the high byte its decoration.
fn tile(value: &Value) -> Option<Tile> {
    let Value::U16(packed) = *value else {
        return None;
    };
    let [ground, detail] = packed.to_le_bytes();

    Some(Tile { ground, detail })
}

fn object(save: &SaveFile, record: &[Field]) -> Option<Object> {
    let text = |name| match save.value(record, name) {
        Some(Value::Text(bytes)) => Some(String::from_utf8_lossy(bytes).into_owned()),
        _ => None,
    };
    let mut frame = match save.value(record, "Image") {
        Some(&Value::U8(frame)) => frame,
        _ => 0,
    };

    let mut kept = upkeep(save, record);
    let name = text("Name")?;

    keeps(save, record, &name, &mut kept);

    let health = match save.value(record, "HP") {
        Some(&Value::F32(health)) if health.is_finite() => health,
        _ => PLANT_HEALTH,
    };

    if PUSHED.contains(&name.as_str()) && matches!(save.value(record, DOWN), Some(Value::Bool(1..)))
    {
        frame = LANTERN_DOWN;
    }

    let job = Station::of(&name).and_then(|_| job(save, record));
    let storage = if name == VAULT {
        storage(save, record)?
    } else {
        Storage::new()
    };
    let locks = match save.value(record, "Locks") {
        Some(Value::Array { items, .. }) if name == VAULT => items
            .iter()
            .map(|item| string(item).filter(|item| item != NOTHING))
            .collect(),
        _ => Vec::new(),
    };
    let structure = text("Structure")
        .and_then(|key| registry::structure_of_key(&key))
        .map(|structure| structure.number)
        .or_else(|| {
            UNNAMED
                .iter()
                .find(|(built, _)| *built == name)
                .map(|&(_, number)| number)
        })
        // A spike trap somebody built is kept among the entities.
        .or_else(|| {
            let built = name == SPIKES && save.value(record, "Type") == Some(&Value::U8(1));

            built.then_some(SPIKE_STRUCTURE)
        });

    Some(Object {
        silhouette: None,
        id: 0,
        job,
        storage,
        locks,
        door: None,
        hidden: false,
        riddle: riddle(save, record),
        upkeep: kept,
        xp: ticks(save, record, "Experience"),
        max_health: match save.value(record, "MaxHP") {
            Some(&Value::F32(health)) if health >= 1.0 => health as u32,
            _ => 0,
        },
        structure,
        health,
        kind: Kind::Other,
        extent: Area::default(),
        solid: false,
        name,
        sprite: text("Sprite").filter(|sprite| sprite != UNDEFINED),
        frame,
        position: save.value(record, "Position").and_then(point)?,
    })
}

mod automation;
mod ground;
mod records;
pub(crate) mod story;
#[cfg(test)]
mod tests;
