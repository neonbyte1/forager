//! Puts what changed in a world back into the save it was loaded from.
//!
//! Only values that differ are touched, so that everything this does not understand
//! stays as the original game wrote it.

use forager_save::{Field, SaveFile, Value};
use forager_sim::{Inventory, Vec2, World};

use crate::slot::{
    CHARACTER, GLOBALS, NOTHING, OBJECT_LISTS, SlotError, ZONE_DATA, items, number, point, records,
    stack,
};

/// The two files of a slot.
#[derive(Clone)]
pub(crate) struct Original {
    pub(crate) game: SaveFile,
    pub(crate) overworld: SaveFile,
}

/// `original` must be the save the world was loaded from, not an earlier result.
pub(crate) fn written_back(
    original: &Original,
    world: &World,
    player: Vec2,
) -> Result<Original, SlotError> {
    let mut out = original.clone();

    // The game keeps the same place with the character and with the zone.
    position(&original.game, &mut out.game, CHARACTER, player)?;
    position(&original.overworld, &mut out.overworld, ZONE_DATA, player)?;

    objects(&original.overworld, &mut out.overworld, world)?;
    drops(&original.overworld, &mut out.overworld, world)?;
    inventory(&original.game, &mut out.game, world.inventory())?;
    coins(&original.game, &mut out.game, world.inventory().coins)?;

    Ok(out)
}

fn position(
    original: &SaveFile,
    out: &mut SaveFile,
    chunk: [u8; 4],
    player: Vec2,
) -> Result<(), SlotError> {
    const NAME: &str = "Position";

    let fields = original
        .chunk(chunk)
        .ok_or(SlotError::Missing(NAME))?
        .fields();

    if original.value(fields, NAME).and_then(point) == Some(player) {
        return Ok(());
    }

    let value = Value::Array {
        kind: Value::F32(0.0).kind(),
        items: vec![Value::F32(player.x), Value::F32(player.y)],
    };

    replace(original, out, chunk, NAME, value)
}

/// Removes what was broken and updates the health of what was hit.
fn objects(original: &SaveFile, out: &mut SaveFile, world: &World) -> Result<(), SlotError> {
    // Ids count through the lists in order, as loading assigns them.
    let mut id = 0;

    for list in OBJECT_LISTS {
        let mut changed = false;
        let mut kept = Vec::new();

        for record in records(original, zone(original)?, list)? {
            let object = world.map().objects().iter().find(|object| object.id == id);

            id += 1;

            let Some(object) = object else {
                changed = true;

                continue;
            };
            let mut record = record.clone();

            if let Some(&Value::F32(health)) = original.value(&record, "HP")
                && health.is_finite()
                && health != object.health
                && let Some(value) = field_mut(original, &mut record, "HP")
            {
                *value = Value::F32(object.health);
                changed = true;
            }

            kept.push(record);
        }

        if changed {
            replace(original, out, ZONE_DATA, list, Value::Records(kept))?;
        }
    }

    Ok(())
}

/// Keeps the records of what still lies there and adds one for each new drop.
fn drops(original: &SaveFile, out: &mut SaveFile, world: &World) -> Result<(), SlotError> {
    const LIST: &str = "Resources";

    let before = records(original, zone(original)?, LIST)?;
    let mut after: Vec<Vec<Field>> = (0..)
        .zip(before)
        .filter(|&(id, _)| world.drops().iter().any(|drop| drop.id == id))
        .map(|(_, record)| record.clone())
        .collect();
    let loaded = u32::try_from(before.len()).map_err(|_| SlotError::Missing(LIST))?;
    let new = world.drops().iter().filter(|drop| drop.id >= loaded);

    for drop in new {
        let position = Value::Array {
            kind: Value::F32(0.0).kind(),
            items: vec![Value::F32(drop.position.x), Value::F32(drop.position.y)],
        };
        let record = [
            ("Position", position),
            ("Item", Value::Id(drop.item.clone().into_bytes())),
            ("Stack", Value::Text(drop.count.to_string().into_bytes())),
            ("Collect", Value::Bool(0)),
        ]
        .into_iter()
        .map(|(name, value)| original.field(name, value))
        .collect::<Option<_>>()
        .ok_or(SlotError::Missing("keys of a dropped item"))?;

        after.push(record);
    }

    if after != before {
        replace(original, out, ZONE_DATA, LIST, Value::Records(after))?;
    }

    Ok(())
}

fn inventory(
    original: &SaveFile,
    out: &mut SaveFile,
    inventory: &Inventory,
) -> Result<(), SlotError> {
    const IDS: &str = "InventoryData";
    const COUNTS: &str = "InventoryCounts";

    let character = original
        .chunk(CHARACTER)
        .ok_or(SlotError::Missing("CHAR chunk"))?
        .fields();
    let mut ids = items(original, character, IDS)?.to_vec();
    let mut counts = items(original, character, COUNTS)?.to_vec();
    let mut changed = false;

    for (index, slot) in inventory.slots.iter().enumerate() {
        let (Some(id), Some(count)) = (ids.get_mut(index), counts.get_mut(index)) else {
            return Err(SlotError::Missing(IDS));
        };

        if stack(id, count) == *slot {
            continue;
        }

        let (item, amount) = slot
            .as_ref()
            .map_or((NOTHING, 0), |(item, amount)| (item.as_str(), *amount));

        *id = Value::Id(item.as_bytes().to_vec());
        *count = Value::Text(amount.to_string().into_bytes());
        changed = true;
    }

    if changed {
        for (name, items) in [(IDS, ids), (COUNTS, counts)] {
            let kind = items.first().map_or(0, Value::kind);

            replace(original, out, CHARACTER, name, Value::Array { kind, items })?;
        }
    }

    Ok(())
}

fn coins(original: &SaveFile, out: &mut SaveFile, coins: f64) -> Result<(), SlotError> {
    const NAME: &str = "Coins";

    let globals = original
        .chunk(GLOBALS)
        .ok_or(SlotError::Missing("GLOB chunk"))?
        .fields();

    if original.value(globals, NAME).and_then(number) == Some(coins) {
        return Ok(());
    }

    let value = Value::Text(coins.to_string().into_bytes());

    replace(original, out, GLOBALS, NAME, value)
}

fn zone(save: &SaveFile) -> Result<&[Field], SlotError> {
    save.chunk(ZONE_DATA)
        .map(forager_save::Chunk::fields)
        .ok_or(SlotError::Missing("DATA chunk"))
}

/// The value of an existing field. Names are looked up in `save`, whose key table
/// the fields belong to.
fn field_mut<'a>(save: &SaveFile, fields: &'a mut [Field], name: &str) -> Option<&'a mut Value> {
    let kind = save.value(fields, name)?.kind();
    let key = save.key(name, kind)?;

    fields
        .iter_mut()
        .find(|field| field.key == key)
        .map(|field| &mut field.value)
}

fn replace(
    original: &SaveFile,
    out: &mut SaveFile,
    chunk: [u8; 4],
    name: &'static str,
    value: Value,
) -> Result<(), SlotError> {
    let fields = out
        .chunk_mut(chunk)
        .ok_or(SlotError::Missing(name))?
        .fields_mut();
    let target = field_mut(original, fields, name).ok_or(SlotError::Missing(name))?;

    *target = value;

    Ok(())
}
