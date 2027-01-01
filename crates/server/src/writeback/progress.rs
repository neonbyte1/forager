//! What of the world's progress is counted or listed in the save's globals: deaths,
//! droids and what was found in rooms.

use forager_save::{SaveFile, Value};
use forager_sim::World;

use super::replace;
use crate::slot::{
    ASSIGNED_DROIDS, CHESTS, CHESTS_OPENED, DROIDS, GLOBALS, SECRETS, SlotError, finds,
};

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
                .map(|&instance| Value::U32(instance as u32))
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
