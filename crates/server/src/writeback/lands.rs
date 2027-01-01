//! What changes of the ground and of what was bought and learned: tiles, bridges,
//! floors, lands, skills and unlocks.

use std::collections::BTreeSet;

use forager_save::{Field, SaveFile, Value};
use forager_sim::{RAILROAD, TILE, Tile, World, cell, vec2};

use super::{place, replace, zone};
use crate::slot::{
    BRIDGES, CHARACTER, FLOORS, GLOBALS, ITEM_UNLOCKS, LANDS_OWNED, LANDS_POOL, POOL, SCALING,
    SKILLS, SKILLS_LEARNED, STRUCTURE_UNLOCKS, SlotError, TERRAIN, ZONE_DATA, point, progress,
    records,
};

pub(super) fn terrain(
    original: &SaveFile,
    out: &mut SaveFile,
    world: &World,
) -> Result<(), SlotError> {
    let zone = zone(original)?;
    let Some(Value::Array { kind, items }) = original.value(zone, TERRAIN) else {
        return Ok(());
    };
    let tiles = world.map().tiles();
    let now = |tile: &Tile| Value::U16(u16::from_le_bytes([tile.ground, tile.detail]));

    if tiles.len() != items.len()
        || tiles
            .iter()
            .zip(items)
            .all(|(tile, item)| now(tile) == *item)
    {
        return Ok(());
    }

    let value = Value::Array {
        kind: *kind,
        items: tiles.iter().map(now).collect(),
    };

    replace(original, out, ZONE_DATA, TERRAIN, value)
}

pub(super) fn bridges(
    original: &SaveFile,
    out: &mut SaveFile,
    world: &World,
) -> Result<(), SlotError> {
    let before = records(original, zone(original)?, BRIDGES)?;
    let at = |record: &[Field]| {
        original
            .value(record, "Position")
            .and_then(point)
            .map(|position| <(i32, i32)>::from(cell(position)))
    };
    let saved: BTreeSet<(i32, i32)> = before.iter().filter_map(|record| at(record)).collect();
    let now: BTreeSet<(i32, i32)> = world.map().bridges().map(Into::into).collect();

    if saved == now {
        return Ok(());
    }

    let mut after: Vec<Vec<Field>> = before
        .iter()
        .filter(|record| at(record).is_some_and(|at| now.contains(&at)))
        .cloned()
        .collect();

    for &(column, row) in now.difference(&saved) {
        let centre = (vec2(column as f32, row as f32) + 0.5) * TILE;
        let field = out
            .intern("Position", place(centre))
            .map_err(|_| SlotError::Missing(BRIDGES))?;

        after.push(vec![field]);
    }

    replace(original, out, ZONE_DATA, BRIDGES, Value::Records(after))
}

/// The shape of a rail by the rails beside it.
fn rail_shape(north: bool, east: bool, south: bool, west: bool) -> u8 {
    let (upright, level) = (north || south, east || west);

    match (north, east, south, west) {
        (true, true, false, false) => 3,
        (true, false, false, true) => 4,
        (false, false, true, true) => 6,
        (false, true, true, false) => 5,
        _ if upright && !level => 2,
        _ if level && !upright => 1,
        // Crossings go by the last of the corners that fits.
        _ if north && east => 3,
        _ if north && west => 4,
        _ if south && east => 5,
        _ if south && west => 6,
        _ => 1,
    }
}

fn floor_shape(cells: &BTreeSet<(i32, i32)>, (column, row): (i32, i32), kind: u8) -> u8 {
    let has = |across: i32, down: i32| cells.contains(&(column + across, row + down));
    let (north, east, south, west) = (has(0, -1), has(1, 0), has(0, 1), has(-1, 0));

    if kind == RAILROAD {
        rail_shape(north, east, south, west)
    } else {
        1 + u8::from(west) + 2 * u8::from(east) + 4 * u8::from(north) + 8 * u8::from(south)
    }
}

/// A floor's cell in the save: row, column and shape, a byte each.
fn unpack(value: &Value) -> Option<(i32, i32)> {
    let Value::U32(packed) = *value else {
        return None;
    };
    let [row, column, ..] = packed.to_le_bytes();

    Some((column.into(), row.into()))
}

pub(super) fn floors(
    original: &SaveFile,
    out: &mut SaveFile,
    world: &World,
) -> Result<(), SlotError> {
    let zone = zone(original)?;

    for (kind, list) in (0..).zip(FLOORS) {
        let Some(Value::Array { items, .. }) = original.value(zone, list) else {
            continue;
        };
        let saved: BTreeSet<(i32, i32)> = items.iter().filter_map(unpack).collect();
        let now: BTreeSet<(i32, i32)> = world
            .map()
            .floors()
            .filter(|&(_, laid)| laid == kind)
            .map(|(at, _)| at.into())
            .collect();

        if saved == now {
            continue;
        }

        // A cell keeps its shape unless it or one beside it changed.
        let stale = |(column, row): (i32, i32)| {
            [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .map(|&(across, down)| (column + across, row + down))
                .any(|at| saved.contains(&at) != now.contains(&at))
        };
        let packed = |(column, row): (i32, i32)| {
            let shape = floor_shape(&now, (column, row), kind);
            let byte = |value: i32| u8::try_from(value).unwrap_or_default();

            Value::U32(u32::from_le_bytes([byte(row), byte(column), shape, 0]))
        };
        let mut after: Vec<Value> = items
            .iter()
            .filter_map(|item| {
                let at = unpack(item).filter(|at| now.contains(at))?;

                Some(if stale(at) { packed(at) } else { item.clone() })
            })
            .collect();

        after.extend(now.difference(&saved).map(|&at| packed(at)));

        let value = Value::Array {
            kind: Value::U32(0).kind(),
            items: after,
        };

        replace(original, out, ZONE_DATA, list, value)?;
    }

    Ok(())
}

/// Sets bits of a bit list, which never clears one.
fn with_bits(
    original: &SaveFile,
    out: &mut SaveFile,
    chunk: [u8; 4],
    name: &'static str,
    set: impl Iterator<Item = u16>,
) -> Result<(), SlotError> {
    let fields = original
        .chunk(chunk)
        .ok_or(SlotError::Missing(name))?
        .fields();
    let Some(Value::Bits { len, bytes }) = original.value(fields, name) else {
        return Ok(());
    };
    let mut after = bytes.clone();

    for bit in set.filter(|bit| bit < len) {
        if let Some(byte) = after.get_mut(usize::from(bit / 8)) {
            *byte |= 1 << (bit % 8);
        }
    }

    if after != *bytes {
        let value = Value::Bits {
            len: *len,
            bytes: after,
        };

        replace(original, out, chunk, name, value)?;
    }

    Ok(())
}

/// Lands, skills, and what may be built and crafted.
pub(super) fn bought(
    original: &SaveFile,
    out: &mut SaveFile,
    world: &World,
) -> Result<(), SlotError> {
    let globals = original
        .chunk(GLOBALS)
        .ok_or(SlotError::Missing("GLOB chunk"))?
        .fields();
    let before = progress(original, globals)?;
    let now = world.progress();

    // A world that was not set up from a save knows of no land.
    if now.lands != 0
        && now.lands != before.lands
        && let Some(Value::Bits { len, .. }) = original.value(globals, LANDS_OWNED)
    {
        let value = Value::Bits {
            len: *len,
            bytes: now
                .lands
                .to_le_bytes()
                .into_iter()
                .take(usize::from(len.div_ceil(8)))
                .collect(),
        };

        replace(original, out, GLOBALS, LANDS_OWNED, value)?;
    }

    if now.pool != before.pool
        && let Some(Value::Records(pools)) = original.value(globals, LANDS_POOL)
    {
        let mut pools = pools.clone();

        for (record, pool) in pools.iter_mut().zip(&now.pool) {
            let blocks = pool.iter().map(|&block| Value::U8(block)).collect();

            if let Some(value) = super::field_mut(original, record, POOL) {
                *value = Value::Array {
                    kind: Value::U8(0).kind(),
                    items: blocks,
                };
            }
        }

        replace(original, out, GLOBALS, LANDS_POOL, Value::Records(pools))?;
    }

    if now.skills != before.skills && original.value(globals, SKILLS).is_some() {
        let value = Value::Array {
            kind: Value::I8(0).kind(),
            items: now.skills.iter().map(|&state| Value::I8(state)).collect(),
        };

        replace(original, out, GLOBALS, SKILLS, value)?;
    }

    if now.learned != before.learned && original.value(globals, SKILLS_LEARNED).is_some() {
        replace(
            original,
            out,
            GLOBALS,
            SKILLS_LEARNED,
            Value::U8(now.learned),
        )?;
    }

    with_bits(
        original,
        out,
        CHARACTER,
        STRUCTURE_UNLOCKS,
        now.structures.iter().map(|&structure| structure.into()),
    )?;
    with_bits(
        original,
        out,
        CHARACTER,
        ITEM_UNLOCKS,
        world.unlocked_items(),
    )?;

    scaling(original, out, world)
}

/// Only what building or demolishing changed; the rest the original works out
/// itself.
fn scaling(original: &SaveFile, out: &mut SaveFile, world: &World) -> Result<(), SlotError> {
    let character = original
        .chunk(CHARACTER)
        .ok_or(SlotError::Missing("CHAR chunk"))?
        .fields();
    let Some(Value::Array { kind, items }) = original.value(character, SCALING) else {
        return Ok(());
    };
    let mut after = items.clone();

    for number in world.rescaled() {
        if let Some((item, &now)) = after
            .get_mut(usize::from(number))
            .zip(world.progress().scaling.get(usize::from(number)))
        {
            *item = Value::F32(now as f32);
        }
    }

    if after != *items {
        let value = Value::Array {
            kind: *kind,
            items: after,
        };

        replace(original, out, CHARACTER, SCALING, value)?;
    }

    Ok(())
}
