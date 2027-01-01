//! Turns a save slot of the original game into a world. Reads only.

use std::path::Path;
use std::{fs, io};

use crate::store::Store;
use forager_save::{Field, SaveFile, Value};
use forager_sim::{
    Area, Character, DIG_SPOT, Inventory, Job, Kind, Map, Object, Station, Storage, Tile, Vec2,
    vec2,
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
/// The global list of puzzle progress, whose first entry counts the pillars.
pub(crate) const PUZZLES: &str = "Puzzles";
/// The object that stores items.
const VAULT: &str = "objVault";
/// The list of gear below the character.
pub(crate) const GEAR: &str = "GearData";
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
    /// Item, count and place of what lies on the ground.
    pub drops: Vec<(String, u32, Vec2)>,
    /// Every gear category and what is in it.
    pub gear: Vec<(String, String)>,
    pub character: Character,
    /// What lies in the graveyard tower's sockets.
    pub sockets: Vec<String>,
    /// Pillars of the four-pillar puzzle pushed in.
    pub pillars: u8,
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
    let sockets = match game.value(globals, SOCKETS) {
        Some(Value::Array { items, .. }) => items.iter().filter_map(string).collect(),
        _ => Vec::new(),
    };
    let pillars = match game.value(globals, PUZZLES) {
        Some(Value::Array { items, .. }) => match items.first() {
            Some(&Value::U8(pressed)) => pressed,
            _ => 0,
        },
        _ => 0,
    };

    let map = Map::overworld(tiles, &bridges, objects).ok_or(SlotError::Missing("TerrainData"))?;

    Ok(Slot {
        map,
        player,
        inventory,
        drops,
        gear,
        character,
        sockets,
        pillars,
        store: None,
    })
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

    if let Some(&Value::F32(ticks)) = game.value(fields, "AttackSpeed")
        && ticks.is_finite()
        && ticks > 0.0
    {
        character.attack_ticks = ticks;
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
        solid: false,
        job: None,
        storage: Storage::new(),
        door: None,
    })
}

/// What a station's record says it is doing.
pub(crate) fn job(save: &SaveFile, record: &[Field]) -> Option<Job> {
    let text = |name| save.value(record, name).and_then(string);
    let Some(&Value::I32(progress)) = save.value(record, "CraftTime") else {
        return None;
    };

    Some(Job {
        item: text("CraftItem")?,
        last: text("CraftOrig")?,
        remaining: number(save.value(record, "CraftCount")?)? as u32,
        progress: progress as f32,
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

fn dropped(save: &SaveFile, record: &[Field]) -> Option<(String, u32, Vec2)> {
    let item = save.value(record, "Item").and_then(string)?;
    let count = save.value(record, "Stack").and_then(number)?;
    let position = save.value(record, "Position").and_then(point)?;

    Some((item, count as u32, position))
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
    let frame = match save.value(record, "Image") {
        Some(&Value::U8(frame)) => frame,
        _ => 0,
    };

    let health = match save.value(record, "HP") {
        Some(&Value::F32(health)) if health.is_finite() => health,
        _ => PLANT_HEALTH,
    };

    let name = text("Name")?;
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
        door: None,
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

#[cfg(test)]
mod tests;
