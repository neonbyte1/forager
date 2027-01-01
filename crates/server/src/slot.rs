//! Turns a save slot of the original game into a world. Reads only.

use std::path::Path;
use std::{fs, io};

use crate::store::Store;
use forager_save::{Field, SaveFile, Value};
use forager_sim::{
    Area, BUFFS, Character, Clock, DIG_SPOT, Dirt, Finds, ICE, Inventory, Job, Kind, LANTERN_DOWN,
    MAP_TILES, Map, Object, PROGRESS, Riddle, Species, Station, Storage, Tile, Toolbar, Upkeep,
    Vec2, Vitals, cell, vec2,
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
/// The global list of puzzle progress.
pub(crate) const PUZZLES: &str = "Puzzles";
/// The global lists of the chests of rooms opened and the walls broken, by instance
/// id, and how many chests that were.
pub(crate) const CHESTS: &str = "Chests";
pub(crate) const SECRETS: &str = "Secrets";
pub(crate) const CHESTS_OPENED: &str = "ChestsOpened";
/// Ticks into the time of day, and which it is.
pub(crate) const TIMER: &str = "GameTimer";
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
const FLOORS: [&str; 13] = [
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
/// Plants have no health of their own.
pub(crate) const PLANT_HEALTH: f32 = 1.0;
pub(crate) const ZONE_DATA: [u8; 4] = *b"DATA";
/// Lists of placed things that have an object name.
pub(crate) const OBJECT_LISTS: [&str; 3] = ["Instances", "Herbs", "Entities"];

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
    /// What lies in the graveyard tower's sockets.
    pub sockets: Vec<String>,
    /// The progress of the puzzles.
    pub puzzles: [u8; PROGRESS],
    /// What was found in dungeons and other rooms.
    pub finds: Finds,
    /// The time of day.
    pub clock: Clock,
    pub vitals: Vitals,
    /// The looks of the free droids, and how many tend structures.
    pub droids: (Vec<u16>, u16),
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
    let tiles = items(overworld, zone, "TerrainData")?
        .iter()
        .map(tile)
        .collect::<Option<_>>()
        .ok_or(SlotError::Missing("TerrainData"))?;
    let bridges: Vec<Vec2> = records(overworld, zone, "Bridges")?
        .iter()
        .map(|record| {
            overworld
                .value(record, "Position")
                .and_then(point)
                .ok_or(SlotError::Missing("bridge position"))
        })
        .collect::<Result<_, _>>()?;
    let mut objects = Vec::new();

    for list in OBJECT_LISTS {
        for record in records(overworld, zone, list)? {
            let mut object = object(overworld, record).ok_or(SlotError::Missing(list))?;

            object.id = u32::try_from(objects.len()).map_err(|_| SlotError::Missing(list))?;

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
    let vitals = vitals(game, globals)?;
    let droids = droids(game, globals);
    let sockets = match game.value(globals, SOCKETS) {
        Some(Value::Array { items, .. }) => items.iter().filter_map(string).collect(),
        _ => Vec::new(),
    };
    let puzzles = puzzles(game, globals);
    let clock = clock(game, globals);
    let finds = finds(game, globals);

    let mut map =
        Map::overworld(tiles, &bridges, objects).ok_or(SlotError::Missing("TerrainData"))?;

    dig_marks(overworld, zone, &mut map)?;

    Ok(Slot {
        map,
        player,
        inventory,
        drops,
        gear,
        character,
        toolbar,
        sockets,
        puzzles,
        finds,
        clock,
        vitals,
        droids,
        store: None,
    })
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
    let list = |name| match game.value(globals, name) {
        Some(Value::Array { items, .. }) => items
            .iter()
            .filter_map(|item| match *item {
                Value::U32(instance) => i32::try_from(instance).ok(),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };

    Finds {
        chests: list(CHESTS),
        secrets: list(SECRETS),
        chests_opened: match game.value(globals, CHESTS_OPENED) {
            Some(&Value::U8(count)) => count,
            _ => 0,
        },
    }
}

/// The time of day; a save without one is in daylight.
pub(crate) fn clock(game: &SaveFile, globals: &[Field]) -> Clock {
    let timer = match game.value(globals, TIMER) {
        Some(&Value::U32(timer)) => timer,
        _ => 0,
    };

    match game.value(globals, LIGHT) {
        Some(&Value::U8(state)) => Clock::new(state, timer).unwrap_or_default(),
        _ => Clock::default(),
    }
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

/// Dug tiles and floors. A save without one of the lists has none of that.
fn dig_marks(save: &SaveFile, zone: &[Field], map: &mut Map) -> Result<(), SlotError> {
    if let Some(Value::Records(records)) = save.value(zone, DIRT) {
        for record in records {
            let position = save
                .value(record, "Position")
                .and_then(point)
                .ok_or(SlotError::Missing(DIRT))?;
            let irrigated =
                save.value(record, "Sprite").and_then(string).as_deref() == Some(DIRT_SPRITES[1]);
            let frame = match save.value(record, "Image") {
                Some(&Value::U8(frame)) => frame,
                _ => 0,
            };

            map.set_dirt(cell(position), Dirt { irrigated, frame });
        }
    }

    for (kind, list) in (0..).zip(FLOORS) {
        let Some(Value::Array { items, .. }) = save.value(zone, list) else {
            continue;
        };

        for item in items {
            // Row, column and shape, a byte each.
            if let Value::U32(packed) = *item {
                let [row, column, ..] = packed.to_le_bytes();

                if usize::from(row.max(column)) < MAP_TILES {
                    map.set_floor((i32::from(column), i32::from(row)).into(), Some(kind));
                }
            }
        }
    }

    Ok(())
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
    let gear = records(game, character, GEAR)?;
    // Gear records are in the order of the category numbers the list holds.
    let shown = list("ToolbarGearWhitelist")
        .iter()
        .filter_map(|number| match *number {
            Value::U16(number) => gear.get(usize::from(number)),
            _ => None,
        })
        .filter(|record| {
            matches!(
                game.value(record, "Toolbar"),
                Some(Value::Bool(1..) | Value::U8(1..))
            )
        })
        .filter_map(|record| game.value(record, "Category").and_then(string))
        .collect();

    Ok(Toolbar {
        gear: shown,
        items: list("Toolbar").iter().filter_map(string).collect(),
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

/// A count of ticks as a structure's record holds it.
pub(crate) fn ticks(save: &SaveFile, record: &[Field], name: &str) -> u32 {
    match save.value(record, name) {
        Some(&Value::U32(ticks)) => ticks,
        _ => 0,
    }
}

/// The droid, boost and rest of a structure.
pub(crate) fn upkeep(save: &SaveFile, record: &[Field]) -> Upkeep {
    Upkeep {
        droid: match save.value(record, "Droid") {
            Some(&Value::I16(skin)) => u16::try_from(skin).ok(),
            _ => None,
        },
        boost: ticks(save, record, "Scroll"),
        cooldown: ticks(save, record, "Cooldown"),
        offer: None,
        ..Upkeep::default()
    }
}

/// A stat as the save holds it, if it makes sense.
pub(crate) fn positive(value: &Value) -> Option<f32> {
    match *value {
        Value::F32(value) if value.is_finite() && value > 0.0 => Some(value),
        _ => None,
    }
}

fn dig_spot(save: &SaveFile, record: &[Field], id: u32) -> Option<Object> {
    let frame = match save.value(record, "Image") {
        Some(&Value::U8(frame)) => frame,
        _ => 0,
    };

    Some(Object {
        id,
        name: DIG_SPOT.to_owned(),
        sprite: None,
        frame,
        position: save.value(record, "Position").and_then(point)?,
        health: PLANT_HEALTH,
        kind: Kind::Other,
        extent: Area::default(),
        silhouette: None,
        solid: false,
        job: None,
        storage: Storage::new(),
        locks: Vec::new(),
        door: None,
        hidden: matches!(save.value(record, "Puzzle"), Some(Value::Bool(1..))),
        riddle: Default::default(),
        upkeep: Upkeep::default(),
        xp: 0,
        max_health: 0,
        structure: None,
    })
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
        infinite: false,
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

    let health = match save.value(record, "HP") {
        Some(&Value::F32(health)) if health.is_finite() => health,
        _ => PLANT_HEALTH,
    };

    let name = text("Name")?;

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

    Some(Object {
        id: 0,
        job,
        storage,
        locks: Vec::new(),
        door: None,
        hidden: false,
        riddle: riddle(save, record),
        upkeep: upkeep(save, record),
        xp: ticks(save, record, "Experience"),
        // Only enemies need to know how much they can have.
        max_health: match save.value(record, "MaxHP") {
            Some(&Value::F32(health)) if health >= 1.0 && Species::of(&name).is_some() => {
                health as u32
            }
            _ => 0,
        },
        structure: None,
        health,
        kind: Kind::Other,
        extent: Area::default(),
        silhouette: None,
        solid: false,
        name,
        sprite: text("Sprite").filter(|sprite| sprite != UNDEFINED),
        frame,
        position: save.value(record, "Position").and_then(point)?,
    })
}

#[cfg(test)]
mod tests;
