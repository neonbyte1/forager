//! What of the menus' choices and the countdowns to the weather is written back.

use forager_save::{Field, SaveFile, Value};
use forager_sim::{Pin, World, registry};

use super::replace;
use crate::slot::{
    CHARACTER, GLOBALS, NOTHING, PIN_RECIPE, PIN_TYPE, SlotError, TOOLBAR, TOOLBAR_GEAR,
    TOOLBAR_LOCKED, WEATHER_TIMERS, pin as saved_pin, string, weather as saved_weather,
};

/// The countdowns to the weather, each in the kind of number it is kept in.
pub(super) fn weather(
    original: &SaveFile,
    out: &mut SaveFile,
    world: &World,
) -> Result<(), SlotError> {
    let fields = original
        .chunk(GLOBALS)
        .ok_or(SlotError::Missing("GLOB chunk"))?
        .fields();
    let before = saved_weather(original, fields);

    for ((name, before), now) in WEATHER_TIMERS
        .into_iter()
        .zip(before)
        .zip(world.weather_timers())
    {
        if before.is_none_or(|before| before == now) {
            continue;
        }

        let value = match original.value(fields, name) {
            Some(Value::U32(_)) => Value::U32(now as u32),
            Some(Value::I32(_)) => Value::I32(now as i32),
            Some(Value::F32(_)) => Value::F32(now),
            _ => continue,
        };

        replace(original, out, GLOBALS, name, value)?;
    }

    Ok(())
}

/// The items that take a place of the hotbar while carried.
/// The pinned recipe, which "." names when there is none.
pub(super) fn pinned(
    original: &SaveFile,
    out: &mut SaveFile,
    world: &World,
) -> Result<(), SlotError> {
    let fields = original
        .chunk(GLOBALS)
        .ok_or(SlotError::Missing("GLOB chunk"))?
        .fields();

    if saved_pin(original, fields) == world.pin()
        || original.value(fields, PIN_RECIPE).is_none()
        || original.value(fields, PIN_TYPE).is_none()
    {
        return Ok(());
    }

    let (number, kind) = match world.pin() {
        Some(Pin::Item(number)) => (Some(number), "item"),
        Some(Pin::Structure(number)) => (Some(number.into()), "structure"),
        None => (None, "item"),
    };
    let name = number
        .and_then(registry::item_number)
        .map_or(NOTHING, |item| item.key);

    replace(
        original,
        out,
        GLOBALS,
        PIN_RECIPE,
        Value::Id(name.as_bytes().to_vec()),
    )?;

    replace(
        original,
        out,
        GLOBALS,
        PIN_TYPE,
        Value::Text(kind.as_bytes().to_vec()),
    )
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
