//! The records of placed things that are more than an object: structures and dig
//! spots.

use forager_save::{Field, SaveFile, Value};
use forager_sim::{Area, Building, DIG_SPOT, Kind, Object, Storage, Upkeep, registry};

use super::{PLANT_HEALTH, number, point, positive, string};

/// What a structure's record holds beyond what every object has.
pub(super) fn building(save: &SaveFile, record: &[Field]) -> Building {
    let list = |name| match save.value(record, name) {
        Some(Value::Array { items, .. }) => items.as_slice(),
        _ => &[],
    };
    let item = |value: &Value| {
        string(value)
            .and_then(|key| registry::item_of(&key))
            .map(|item| item.number)
    };
    let paid = list("MatItems")
        .iter()
        .zip(list("MatCounts"))
        .filter_map(|(id, count)| Some((item(id)?, number(count)? as u32)))
        .collect();
    let stock = list("Items")
        .iter()
        .zip(list("Counts"))
        .zip(list("Values"))
        // Sold out places stay, with nothing in them.
        .map(|((id, count), price)| {
            let price = match *price {
                Value::U32(price) => price,
                _ => 0,
            };
            let held = item(id).zip(number(count));

            held.map_or((0, 0, price), |(item, count)| (item, count as u32, price))
        })
        .collect();

    Building {
        max_health: save
            .value(record, "MaxHP")
            .and_then(positive)
            .unwrap_or(1.0),
        paid,
        face: match save.value(record, "Face") {
            Some(&Value::I8(face)) => face,
            _ => 1,
        },
        message: save
            .value(record, "Message")
            .and_then(string)
            .unwrap_or_default(),
        fish: match save.value(record, "Fish") {
            Some(&Value::U16(fish)) => fish.into(),
            _ => 0,
        },
        stock,
        harmed: 0,
        placed: matches!(save.value(record, "Placed"), Some(Value::Bool(1..))),
    }
}

pub(super) fn dig_spot(save: &SaveFile, record: &[Field], id: u32) -> Option<Object> {
    let frame = match save.value(record, "Image") {
        Some(&Value::U8(frame)) => frame,
        _ => 0,
    };

    Some(Object {
        silhouette: None,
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
