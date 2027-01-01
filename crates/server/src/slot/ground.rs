//! What was dug into the ground and laid on it.

use forager_save::{Field, SaveFile, Value};
use forager_sim::{Dirt, IVec2, MAP_TILES, Map};

use super::{DIRT, DIRT_SPRITES, FLOORS, SlotError, string};

/// Dug tiles and floors. A save without one of the lists has none of that.
pub(super) fn dig_marks(save: &SaveFile, zone: &[Field], map: &mut Map) -> Result<(), SlotError> {
    if let Some(Value::Records(records)) = save.value(zone, DIRT) {
        for record in records {
            let at = save
                .value(record, "Position")
                .and_then(dirt_cell)
                .ok_or(SlotError::Missing(DIRT))?;
            let irrigated =
                save.value(record, "Sprite").and_then(string).as_deref() == Some(DIRT_SPRITES[1]);
            let frame = match save.value(record, "Image") {
                Some(&Value::U8(frame)) => frame,
                _ => 0,
            };

            map.set_dirt(at, Dirt { irrigated, frame });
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

/// A dug tile's place is one number, unlike every other: the row in the low byte
/// and the column above it.
pub(crate) fn dirt_cell(value: &Value) -> Option<IVec2> {
    let Value::U16(packed) = *value else {
        return None;
    };
    let [row, column] = packed.to_le_bytes();

    (usize::from(row.max(column)) < MAP_TILES).then(|| IVec2::new(column.into(), row.into()))
}

pub(crate) fn dirt_position(at: IVec2) -> Value {
    let byte = |value: i32| u8::try_from(value).unwrap_or_default();

    Value::U16(u16::from_le_bytes([byte(at.y), byte(at.x)]))
}
