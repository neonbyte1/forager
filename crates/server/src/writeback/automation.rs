//! What animals, banks, traps, markets and the rest of the automated world change
//! about their records.

use std::collections::BTreeSet;

use forager_save::{Field, SaveFile, Value};
use forager_sim::{Building, Object, World, registry};

use super::{counted, field_mut, place, replace, zone};
use crate::slot::{
    BANK_COINS, DIRT, DIRT_SPRITES, GLOBALS, MARKET_RESTOCK, NOTHING, PET_TYPE, SlotError, UNDYED,
    ZONE_DATA, dirt_cell, dirt_position, economy, keeps, number, point, string, whole,
};

const BANK: &str = "objBank";
const QUARRY: &str = "objQuarry";
const FISH_TRAP: &str = "objFishTrap";
const MARKET: &str = "objMarket";
const SIGNPOST: &str = "objSignpost";
/// Things whose picture the world draws from what stands beside them or how they
/// are turned.
const FRAMED: [&str; 3] = ["objFence", "objGate", "objLocomotive"];

fn put(original: &SaveFile, record: &mut [Field], name: &str, value: Value) -> bool {
    match field_mut(original, record, name) {
        Some(target) if *target != value => {
            *target = value;

            true
        }
        _ => false,
    }
}

fn put_number(original: &SaveFile, record: &mut [Field], name: &str, number: u32) -> bool {
    let Some(like) = original.value(record, name) else {
        return false;
    };
    let value = i32::try_from(number)
        .ok()
        .and_then(|number| counted(like, number));

    value.is_some_and(|value| put(original, record, name, value))
}

/// Writes back where a creature or a train got to, its picture and a changed look.
pub(super) fn position(original: &SaveFile, record: &mut [Field], object: &Object) -> bool {
    let mut changed = false;

    if original
        .value(record, "Position")
        .and_then(point)
        .is_some_and(|before| before != object.position)
    {
        changed |= put(original, record, "Position", place(object.position));
    }

    if FRAMED.contains(&object.name.as_str()) {
        changed |= put(original, record, "Image", Value::U8(object.frame));
    }

    if let Some(sprite) = &object.sprite
        && object.structure.is_some()
        && original
            .value(record, "Sprite")
            .and_then(string)
            .is_some_and(|before| before != *sprite && before != "<undefined>")
    {
        changed |= put(
            original,
            record,
            "Sprite",
            Value::Text(sprite.as_bytes().to_vec()),
        );
    }

    changed
}

/// Writes back what changed of the things every record may keep: produce, colour,
/// stored coins, work, catches, and a structure turned nuclear.
pub(super) fn upkeep(original: &SaveFile, record: &mut [Field], object: &Object) -> bool {
    let mut before = crate::slot::upkeep(original, record);

    keeps(original, record, &object.name, &mut before);

    let now = object.upkeep;
    let mut changed = false;

    if before.pet != now.pet {
        changed |= put_number(original, record, "Pet", now.pet);
    }

    if before.dye != now.dye {
        changed |= put_number(original, record, "Dye", now.dye.unwrap_or(UNDYED));
    }

    if before.rainbow != now.rainbow {
        changed |= put_number(original, record, "Rainbow", now.rainbow);
    }

    if before.sitting != now.sitting {
        changed |= put(
            original,
            record,
            "Sitting",
            Value::Bool(u8::from(now.sitting)),
        );
    }

    if object.name == BANK {
        if before.stored != now.stored {
            let coins = Value::Text(now.stored.to_string().into_bytes());

            changed |= put(original, record, "CraftCount", coins);
        }

        if before.work != now.work {
            changed |= put_number(original, record, "CraftTime", now.work);
        }
    }

    if object.name == QUARRY && before.work != now.work {
        changed |= put_number(original, record, "Count", now.work);
    }

    if object.name == FISH_TRAP && before.catch != now.catch {
        let item = now
            .catch
            .and_then(registry::item_number)
            .map_or(NOTHING, |item| item.key);

        changed |= put(
            original,
            record,
            "Catch",
            Value::Id(item.as_bytes().to_vec()),
        );
    }

    if before.nuclear != now.nuclear {
        changed |= put(
            original,
            record,
            "IsNuclear",
            Value::Bool(u8::from(now.nuclear)),
        );

        if let Some(structure) = object.structure.and_then(registry::structure_number) {
            let key = Value::Text(structure.key.as_bytes().to_vec());

            changed |= put(original, record, "Structure", key);
        }
    }

    changed
}

/// The words somebody wrote on a signpost they put down.
fn signpost(original: &SaveFile, record: &mut [Field], building: &Building) -> bool {
    let message = Value::Text(building.message.as_bytes().to_vec());
    let placed = Value::Bool(u8::from(building.placed));
    let words = put(original, record, "Message", message);

    put(original, record, "Placed", placed) || words
}

/// A fish trap's timer and a market's stock.
pub(super) fn market(
    original: &SaveFile,
    record: &mut [Field],
    object: &Object,
    world: &World,
) -> bool {
    let Some(building) = world.building(object.id) else {
        return false;
    };

    if object.name == FISH_TRAP {
        let before = original.value(record, "Fish").and_then(whole);
        let now = i32::try_from(building.fish).unwrap_or(i32::MAX);

        return before.is_some_and(|before| before != now)
            && put_number(original, record, "Fish", building.fish.min(u16::MAX.into()));
    }

    if object.name == SIGNPOST {
        return signpost(original, record, building);
    }

    if object.name != MARKET {
        return false;
    }

    let list = |name| match original.value(record, name) {
        Some(Value::Array { kind, items }) => Some((*kind, items.clone())),
        _ => None,
    };
    let (Some(ids), Some(counts), Some(prices)) = (list("Items"), list("Counts"), list("Values"))
    else {
        return false;
    };
    let mut columns = [ids, counts, prices];
    let slots = building.stock.len().max(columns[0].1.len());
    let mut changed = false;

    for slot in 0..slots {
        let (item, count, price) = building.stock.get(slot).copied().unwrap_or_default();
        let held = building.stock.get(slot).is_some() && count > 0;
        let key = registry::item_number(item)
            .filter(|_| held)
            .map_or(NOTHING, |item| item.key);
        let before = columns[0]
            .1
            .get(slot)
            .and_then(string)
            .filter(|before| before != NOTHING);
        let same = before.as_deref() == (held).then_some(key)
            && (!held
                || columns[1].1.get(slot).and_then(number) == Some(f64::from(count))
                    && columns[2].1.get(slot) == Some(&Value::U32(price)));

        if same {
            continue;
        }

        let values = [
            Value::Id(key.as_bytes().to_vec()),
            Value::Text(count.to_string().into_bytes()),
            Value::U32(price),
        ];

        for ((_, items), value) in columns.iter_mut().zip(values) {
            if slot < items.len() {
                items[slot] = value;
            } else {
                items.push(value);
            }
        }

        changed = true;
    }

    if changed {
        for (name, (kind, items)) in ["Items", "Counts", "Values"].into_iter().zip(columns) {
            put(original, record, name, Value::Array { kind, items });
        }
    }

    changed
}

/// The restock timer, banked coins and the pet.
pub(super) fn globals(
    original: &SaveFile,
    out: &mut SaveFile,
    world: &World,
) -> Result<(), SlotError> {
    let fields = original
        .chunk(GLOBALS)
        .ok_or(SlotError::Missing("GLOB chunk"))?
        .fields();
    let before = economy(original, fields);
    let restock = world.market_restock().ceil();

    if before.market_restock != restock
        && let Some(like) = original.value(fields, MARKET_RESTOCK)
        && let Some(value) = counted(like, restock as i32)
    {
        replace(original, out, GLOBALS, MARKET_RESTOCK, value)?;
    }

    if before.bank_coins != world.bank_coins() && original.value(fields, BANK_COINS).is_some() {
        let coins = Value::Text(world.bank_coins().to_string().into_bytes());

        replace(original, out, GLOBALS, BANK_COINS, coins)?;
    }

    if before.pet_type != world.pet_type()
        && let Some(like) = original.value(fields, PET_TYPE)
    {
        let kind = match like {
            Value::U8(_) => Value::U8(world.pet_type()),
            _ => counted(like, world.pet_type().into()).ok_or(SlotError::Missing(PET_TYPE))?,
        };

        replace(original, out, GLOBALS, PET_TYPE, kind)?;
    }

    Ok(())
}

/// Keeps the records of the dirt still there, and adds one for each tile dug
/// since loading.
pub(super) fn dirt(
    original: &SaveFile,
    out: &mut SaveFile,
    world: &World,
) -> Result<(), SlotError> {
    let zone = zone(original)?;
    let before = match original.value(zone, DIRT) {
        Some(Value::Records(records)) => records.as_slice(),
        _ => &[],
    };
    let mut saved = BTreeSet::new();
    let mut after = Vec::new();

    for record in before {
        let mut record = record.clone();

        if let Some(at) = original.value(&record, "Position").and_then(dirt_cell) {
            let Some(dirt) = world.map().dirt_at(at) else {
                continue;
            };
            let sprite = DIRT_SPRITES[usize::from(dirt.irrigated)];

            saved.insert((at.x, at.y));

            if original
                .value(&record, "Sprite")
                .and_then(string)
                .as_deref()
                != Some(sprite)
                && let Some(value) = field_mut(original, &mut record, "Sprite")
            {
                *value = Value::Text(sprite.as_bytes().to_vec());
            }
        }

        after.push(record);
    }

    for (at, dirt) in world.map().dirt() {
        if saved.contains(&(at.x, at.y)) {
            continue;
        }

        let sprite = DIRT_SPRITES[usize::from(dirt.irrigated)];
        let record = [
            ("Position", dirt_position(at)),
            ("Sprite", Value::Text(sprite.as_bytes().to_vec())),
            ("Image", Value::U8(dirt.frame)),
        ]
        .into_iter()
        .map(|(name, value)| out.intern(name, value))
        .collect::<Result<_, _>>()
        .map_err(|_| SlotError::Missing("keys of a dug tile"))?;

        after.push(record);
    }

    if after != before {
        replace(original, out, ZONE_DATA, DIRT, Value::Records(after))?;
    }

    Ok(())
}

#[cfg(test)]
mod tests;
