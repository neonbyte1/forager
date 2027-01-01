//! What of the menus' choices and the countdowns to the weather is written back.

use forager_save::{Field, SaveFile, Value};
use forager_sim::{World, registry};

use super::replace;
use crate::slot::{CHARACTER, SlotError, TOOLBAR, TOOLBAR_GEAR, TOOLBAR_LOCKED, string};

/// The countdowns to the weather, each in the kind of number it is kept in.
pub(super) fn weather() -> Result<(), SlotError> {
    Ok(())
}

/// The box "lock toolbar" and the gear categories the hotbar shows.
pub(super) fn bar(
    original: &SaveFile,
    out: &mut SaveFile,
    fields: &[Field],
    world: &World,
) -> Result<(), SlotError> {
    let locked = matches!(
        original.value(fields, TOOLBAR_LOCKED),
        Some(Value::Bool(1..))
    );

    if locked != world.toolbar_locked() && original.value(fields, TOOLBAR_LOCKED).is_some() {
        let value = Value::Bool(u8::from(world.toolbar_locked()));

        replace(original, out, CHARACTER, TOOLBAR_LOCKED, value)?;
    }

    let Some(Value::Array { kind, items }) = original.value(fields, TOOLBAR_GEAR) else {
        return Ok(());
    };
    let before: Vec<u16> = items
        .iter()
        .filter_map(|item| match *item {
            Value::U16(number) => Some(number),
            _ => None,
        })
        .collect();
    let now: Vec<u16> = world
        .toolbar()
        .gear
        .iter()
        .filter_map(|key| {
            (0..=u8::MAX)
                .map_while(registry::category_number)
                .find(|category| category.key == key)
                .map(|category| category.number.into())
        })
        .collect();

    if before != now {
        let value = Value::Array {
            kind: *kind,
            items: now.into_iter().map(Value::U16).collect(),
        };

        replace(original, out, CHARACTER, TOOLBAR_GEAR, value)?;
    }

    Ok(())
}

pub(super) fn flagged(
    original: &SaveFile,
    out: &mut SaveFile,
    fields: &[Field],
    world: &World,
) -> Result<(), SlotError> {
    let Some(Value::Array { kind, items }) = original.value(fields, TOOLBAR) else {
        return Ok(());
    };
    let now = &world.toolbar().items;
    let before: Vec<String> = items.iter().filter_map(string).collect();

    if before == *now {
        return Ok(());
    }

    let items = now
        .iter()
        .map(|item| Value::Id(item.as_bytes().to_vec()))
        .collect();
    let value = Value::Array { kind: *kind, items };

    replace(original, out, CHARACTER, TOOLBAR, value)
}
