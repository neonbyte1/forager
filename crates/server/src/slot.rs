//! Turns a save slot of the original game into a world. Reads only.

use std::path::Path;
use std::{fs, io};

use forager_save::{Field, SaveFile, Value};
use forager_sim::{Map, Object, Tile, Vec2, vec2};

/// The slot's progress and character, below its folder.
const GAME_FILE: &str = "Data.cin";
/// The slot's overworld, below its folder.
const OVERWORLD_FILE: &str = "Zones/Forager.main.cin";
/// What GameMaker writes for a value that was never set.
const UNDEFINED: &str = "<undefined>";
const GLOBALS: [u8; 4] = *b"GLOB";
const ZONE_DATA: [u8; 4] = *b"DATA";
/// Lists of placed things that have an object name.
const OBJECT_LISTS: [&str; 3] = ["Instances", "Herbs", "Entities"];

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
    let player = game
        .value(globals, "PlayerPosition")
        .and_then(point)
        .ok_or(SlotError::Missing("PlayerPosition"))?;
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
            objects.push(object(overworld, record).ok_or(SlotError::Missing(list))?);
        }
    }

    let map = Map::overworld(tiles, &bridges, objects).ok_or(SlotError::Missing("TerrainData"))?;

    Ok(Slot { map, player })
}

fn items<'a>(
    save: &SaveFile,
    fields: &'a [Field],
    name: &'static str,
) -> Result<&'a [Value], SlotError> {
    match save.value(fields, name) {
        Some(Value::Array { items, .. }) => Ok(items),
        _ => Err(SlotError::Missing(name)),
    }
}

fn records<'a>(
    save: &SaveFile,
    fields: &'a [Field],
    name: &'static str,
) -> Result<&'a [Vec<Field>], SlotError> {
    match save.value(fields, name) {
        Some(Value::Records(records)) => Ok(records),
        _ => Err(SlotError::Missing(name)),
    }
}

fn point(value: &Value) -> Option<Vec2> {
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

    Some(Object {
        name: text("Name")?,
        sprite: text("Sprite").filter(|sprite| sprite != UNDEFINED),
        frame,
        position: save.value(record, "Position").and_then(point)?,
    })
}

#[cfg(test)]
mod tests;
