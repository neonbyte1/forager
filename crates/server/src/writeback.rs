//! Puts what changed in a world back into the save it was loaded from.
//!
//! Only values that differ are touched, so that everything this does not understand
//! stays as the original game wrote it.

use forager_save::{Field, SaveFile, Value};
use forager_sim::{Inventory, Job, NOTHING, Object, Vec2, World, usable};

use crate::slot::{
    CHARACTER, DIG_SPOTS, GEAR, GLOBALS, OBJECT_LISTS, PUZZLES, SOCKETS, SlotError, ZONE_DATA,
    items, job, number, point, records, stack, storage, string,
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
    puzzles(&original.game, &mut out.game, world)?;
    gear(&original.game, &mut out.game, world)?;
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

/// Updates the frame a switch shows.
fn switch(original: &SaveFile, record: &mut [Field], object: &Object) -> bool {
    if let Some(&Value::U8(frame)) = original.value(record, "Image")
        && usable(object)
        && frame != object.frame
        && let Some(value) = field_mut(original, record, "Image")
    {
        *value = Value::U8(object.frame);

        return true;
    }

    false
}

/// The count of pushed pillars and what lies in the sockets.
fn puzzles(original: &SaveFile, out: &mut SaveFile, world: &World) -> Result<(), SlotError> {
    let fields = original
        .chunk(GLOBALS)
        .ok_or(SlotError::Missing(PUZZLES))?
        .fields();

    if let Some(Value::Array { kind, items }) = original.value(fields, PUZZLES)
        && items
            .first()
            .is_some_and(|first| *first != Value::U8(world.pillars()))
    {
        let mut items = items.clone();

        items[0] = Value::U8(world.pillars());
        replace(
            original,
            out,
            GLOBALS,
            PUZZLES,
            Value::Array { kind: *kind, items },
        )?;
    }

    if let Some(Value::Array { kind, items }) = original.value(fields, SOCKETS) {
        let filled: Vec<Value> = items
            .iter()
            .zip(world.sockets())
            .map(|(_, item)| Value::Id(item.as_bytes().to_vec()))
            .collect();

        if filled.len() == items.len() && filled != *items {
            let value = Value::Array {
                kind: *kind,
                items: filled,
            };

            replace(original, out, GLOBALS, SOCKETS, value)?;
        }
    }

    Ok(())
}

/// Puts into each gear slot what the world has there.
fn gear(original: &SaveFile, out: &mut SaveFile, world: &World) -> Result<(), SlotError> {
    let fields = original
        .chunk(CHARACTER)
        .ok_or(SlotError::Missing(GEAR))?
        .fields();
    let mut gear = records(original, fields, GEAR)?.to_vec();
    let mut changed = false;

    for record in &mut gear {
        let Some(category) = original.value(record, "Category").and_then(string) else {
            continue;
        };
        let Some(held) = original.value(record, "Item").and_then(string) else {
            continue;
        };
        let Some((_, item)) = world.gear().find(|&(name, _)| name == category) else {
            continue;
        };

        if held != item
            && let Some(value) = field_mut(original, record, "Item")
        {
            *value = match value {
                Value::Id(_) => Value::Id(item.as_bytes().to_vec()),
                _ => Value::Text(item.as_bytes().to_vec()),
            };
            changed = true;
        }
    }

    if changed {
        replace(original, out, CHARACTER, GEAR, Value::Records(gear))?;
    }

    Ok(())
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

            changed |= station(original, &mut record, object)?;
            changed |= switch(original, &mut record, object);
            changed |= vault(original, &mut record, object)?;
            kept.push(record);
        }

        if changed {
            replace(original, out, ZONE_DATA, list, Value::Records(kept))?;
        }
    }

    // Numbered after the other lists, as loading does.
    let before = records(original, zone(original)?, DIG_SPOTS)?;
    let kept: Vec<Vec<Field>> = (id..)
        .zip(before)
        .filter(|&(id, _)| world.map().objects().iter().any(|object| object.id == id))
        .map(|(_, record)| record.clone())
        .collect();

    if kept.len() != before.len() {
        replace(original, out, ZONE_DATA, DIG_SPOTS, Value::Records(kept))?;
    }

    Ok(())
}

/// Writes a station's job back if it moved on.
fn station(original: &SaveFile, record: &mut [Field], object: &Object) -> Result<bool, SlotError> {
    let Some(now) = &object.job else {
        return Ok(false);
    };
    // The save counts whole units.
    let whole = |job: &Job| Job {
        progress: job.progress.floor(),
        ..job.clone()
    };

    if job(original, record).is_none_or(|before| before == whole(now)) {
        return Ok(false);
    }

    for (name, value) in [
        ("CraftItem", Value::Id(now.item.clone().into_bytes())),
        ("CraftOrig", Value::Id(now.last.clone().into_bytes())),
        (
            "CraftCount",
            Value::Text(now.remaining.to_string().into_bytes()),
        ),
        ("CraftTime", Value::I32(now.progress as i32)),
    ] {
        *field_mut(original, record, name).ok_or(SlotError::Missing("station field"))? = value;
    }

    Ok(true)
}

/// Writes the slots of a vault that differ, leaving the others as they were.
fn vault(original: &SaveFile, record: &mut [Field], object: &Object) -> Result<bool, SlotError> {
    const IDS: &str = "Items";
    const COUNTS: &str = "Counts";

    let Some(before) = storage(original, record).filter(|_| !object.storage.is_empty()) else {
        return Ok(false);
    };
    let changed: Vec<(usize, &Option<(String, u32)>)> = object
        .storage
        .iter()
        .enumerate()
        .filter(|&(index, slot)| before.get(index) != Some(slot))
        .collect();

    set_slots(original, record, IDS, &changed, |slot| {
        let item = slot.as_ref().map_or(NOTHING, |(item, _)| item.as_str());

        Value::Id(item.as_bytes().to_vec())
    })?;
    set_slots(original, record, COUNTS, &changed, |slot| {
        let count = slot.as_ref().map_or(0, |&(_, count)| count);

        Value::Text(count.to_string().into_bytes())
    })?;

    Ok(!changed.is_empty())
}

fn set_slots(
    original: &SaveFile,
    record: &mut [Field],
    name: &'static str,
    changed: &[(usize, &Option<(String, u32)>)],
    value: impl Fn(&Option<(String, u32)>) -> Value,
) -> Result<(), SlotError> {
    let Some(Value::Array { items, .. }) = field_mut(original, record, name) else {
        return Err(SlotError::Missing(name));
    };

    for &(index, slot) in changed {
        *items.get_mut(index).ok_or(SlotError::Missing(name))? = value(slot);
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
    // What lies in a room has no place in this save.
    let outside = world.map().overworld_size();
    let new = world
        .drops()
        .iter()
        .filter(|drop| drop.id >= loaded && drop.position.cmplt(outside).all());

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
