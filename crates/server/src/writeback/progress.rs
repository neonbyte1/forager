//! What of the world's progress is counted or listed in the save's globals: deaths,
//! droids and what was found in rooms.

use forager_save::{SaveFile, Value};
use forager_sim::{Vec2, World};

use super::{place, replace, zone};
use crate::slot::{
    ASSIGNED_DROIDS, BOMBS, CHESTS, CHESTS_OPENED, DROIDS, GLOBALS, SECRETS, SLIME_RITUAL,
    SlotError, ZONE_DATA, finds, point,
};

/// The deaths the save counted when it was loaded.
pub(super) fn death_count(original: &SaveFile) -> Result<u32, SlotError> {
    let fields = original
        .chunk(GLOBALS)
        .ok_or(SlotError::Missing("GLOB chunk"))?
        .fields();

    Ok(crate::slot::death_count(original, fields))
}

/// Counts the deaths since loading onto those of the save.
pub(super) fn deaths(
    original: &SaveFile,
    out: &mut SaveFile,
    world: &World,
) -> Result<(), SlotError> {
    const NAME: &str = "DeathCount";

    let fields = original
        .chunk(GLOBALS)
        .ok_or(SlotError::Missing("GLOB chunk"))?
        .fields();

    if world.deaths() > 0
        && let Some(&Value::U16(before)) = original.value(fields, NAME)
    {
        let after = u32::from(before).saturating_add(world.deaths());
        let value = Value::U16(u16::try_from(after).unwrap_or(u16::MAX));

        replace(original, out, GLOBALS, NAME, value)?;
    }

    Ok(())
}

/// Adds the chests opened and walls broken since loading to the lists of the save.
pub(super) fn found(
    original: &SaveFile,
    out: &mut SaveFile,
    world: &World,
) -> Result<(), SlotError> {
    let fields = original
        .chunk(GLOBALS)
        .ok_or(SlotError::Missing("GLOB chunk"))?
        .fields();
    let before = finds(original, fields);
    let now = world.finds();

    for (name, now, before) in [
        (CHESTS, &now.chests, &before.chests),
        (SECRETS, &now.secrets, &before.secrets),
    ] {
        if now != before
            && let Some(Value::Array { kind, .. }) = original.value(fields, name)
        {
            let items = now
                .iter()
                .filter_map(|&instance| u32::try_from(instance).ok())
                .map(Value::U32)
                .collect();
            // An empty list does not say what it holds.
            let kind = if before.is_empty() {
                Value::U32(0).kind()
            } else {
                *kind
            };

            replace(original, out, GLOBALS, name, Value::Array { kind, items })?;
        }
    }

    if now.chests_opened != before.chests_opened && original.value(fields, CHESTS_OPENED).is_some()
    {
        let value = Value::U8(now.chests_opened);

        replace(original, out, GLOBALS, CHESTS_OPENED, value)?;
    }

    Ok(())
}

/// The looks of the free droids and the count of those in structures.
pub(super) fn droids(
    original: &SaveFile,
    out: &mut SaveFile,
    world: &World,
) -> Result<(), SlotError> {
    let fields = original
        .chunk(GLOBALS)
        .ok_or(SlotError::Missing("GLOB chunk"))?
        .fields();

    if let Some(Value::Array { kind, items }) = original.value(fields, DROIDS) {
        let now: Vec<Value> = world
            .droids()
            .iter()
            .map(|droid| Value::U16(droid.skin))
            .collect();

        if now != *items {
            let value = Value::Array {
                kind: *kind,
                items: now,
            };

            replace(original, out, GLOBALS, DROIDS, value)?;
        }
    }

    if let Some(&Value::U16(before)) = original.value(fields, ASSIGNED_DROIDS)
        && before != world.assigned_droids()
    {
        let value = Value::U16(world.assigned_droids());

        replace(original, out, GLOBALS, ASSIGNED_DROIDS, value)?;
    }

    Ok(())
}

/// The bombs that lie about, which are armed again on loading.
pub(super) fn bombs(
    original: &SaveFile,
    out: &mut SaveFile,
    world: &World,
) -> Result<(), SlotError> {
    let zone = zone(original)?;
    // A save that never held a bomb has no list for them.
    let Some(Value::Records(before)) = original.value(zone, BOMBS) else {
        return Ok(());
    };
    let outside = world.map().overworld_size();
    let now: Vec<Vec2> = world.bombs().filter(|at| at.cmplt(outside).all()).collect();
    let same = before
        .iter()
        .filter_map(|record| original.value(record, "Position").and_then(point))
        .eq(now.iter().copied());

    if same {
        return Ok(());
    }

    let records = now
        .into_iter()
        .map(|at| {
            original
                .field("Position", place(at))
                .map(|field| vec![field])
                .ok_or(SlotError::Missing("keys of a bomb"))
        })
        .collect::<Result<_, _>>()?;

    replace(original, out, ZONE_DATA, BOMBS, Value::Records(records))
}

/// Notes that the slime portal was fed.
pub(super) fn ritual(
    original: &SaveFile,
    out: &mut SaveFile,
    world: &World,
) -> Result<(), SlotError> {
    let fields = original
        .chunk(GLOBALS)
        .ok_or(SlotError::Missing("GLOB chunk"))?
        .fields();

    if world.slime_ritual() && original.value(fields, SLIME_RITUAL) == Some(&Value::Bool(0)) {
        replace(original, out, GLOBALS, SLIME_RITUAL, Value::Bool(1))?;
    }

    Ok(())
}
