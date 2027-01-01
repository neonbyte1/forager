//! Writes the story back: people and traders into their records, and what is global.

use forager_save::{Field, SaveFile, Value};
use forager_sim::{HOP_FROG, Object, Person, TRADER, World, registry};

use super::{field_mut, replace};
use crate::slot::story::{
    BUNDLES, COLLECTED, COMPLETE, COSMETIC_DATA, COSMETIC_UNLOCKS, COUNTS, FEATS_COMPLETED,
    FEATS_PROGRESS, FEATS_UNLOCKED, HINTS, NOBODY, PLAYTIME, QUEST, REQUIREMENT, SCROLL_TIMER,
    SPOKEN, STATE, offers, person, saga,
};
use crate::slot::{GLOBALS, NOTHING, SlotError};

/// How a person's fields are written.
pub(super) fn fields(name: &str, person: &Person) -> [(&'static str, Value); 4] {
    let text = |value: &Option<String>| {
        Value::Text(value.as_deref().unwrap_or(NOBODY).as_bytes().to_vec())
    };
    let quest = if name == HOP_FROG {
        Value::U8(person.round)
    } else {
        text(&person.quest)
    };
    let requirement = person.requirement.map_or_else(Vec::new, |(item, count)| {
        vec![Value::U32(item.into()), Value::U32(count)]
    });

    [
        (QUEST, quest),
        (SPOKEN, Value::Bool(u8::from(person.spoken))),
        (STATE, text(&person.state)),
        (
            REQUIREMENT,
            Value::Array {
                kind: Value::U32(0).kind(),
                items: requirement,
            },
        ),
    ]
}

/// Updates what a person's or trader's record says, if the world has it otherwise.
pub(super) fn record(
    original: &SaveFile,
    record: &mut [Field],
    object: &Object,
    world: &World,
) -> bool {
    let mut changed = false;

    if let Some(before) = person(original, record, &object.name)
        && let Some(mut now) = world.person(object)
    {
        now.listener = None;

        if before != now {
            for (name, value) in fields(&object.name, &now) {
                if let Some(target) = field_mut(original, record, name)
                    && *target != value
                {
                    *target = value;
                    changed = true;
                }
            }
        }
    }

    if object.name == TRADER {
        changed |= trader(original, record, object, world);
    }

    changed
}

fn trader(original: &SaveFile, record: &mut [Field], object: &Object, world: &World) -> bool {
    let Some(building) = world.building(object.id) else {
        return false;
    };
    // A sold out place keeps nothing.
    let now: Vec<(u16, u32)> = building
        .stock
        .iter()
        .map(|&(item, count, price)| (if count == 0 { 0 } else { item }, price))
        .collect();

    if offers(original, record) == now {
        return false;
    }

    let items = now
        .iter()
        .map(|&(item, _)| {
            let key = registry::item_number(item)
                .filter(|_| item != 0)
                .map_or(NOTHING, |item| item.key);

            Value::Id(key.as_bytes().to_vec())
        })
        .collect();
    let prices = now.iter().map(|&(_, price)| Value::U32(price)).collect();
    let mut changed = false;

    for (name, items) in [("Items", items), ("Values", prices)] {
        if let Some(Value::Array { items: target, .. }) = field_mut(original, record, name) {
            *target = items;
            changed = true;
        }
    }

    changed
}

/// Feats, cosmetics, bundles and the rest of the story's globals, where they differ.
pub(super) fn globals(
    original: &SaveFile,
    out: &mut SaveFile,
    world: &World,
) -> Result<(), SlotError> {
    let fields = original
        .chunk(GLOBALS)
        .ok_or(SlotError::Missing("GLOB chunk"))?
        .fields();
    let before = saga(original, fields);
    let feats = world.feats();
    let mut values: Vec<(&'static str, Value)> = Vec::new();

    if before.feats.unlocked != feats.unlocked {
        let unlocked = (0_u16..)
            .zip(feats.unlocked)
            .filter_map(|(number, unlocked)| unlocked.then_some(number));

        if let Some(value) = bits(original, fields, FEATS_UNLOCKED, unlocked) {
            values.push((FEATS_UNLOCKED, value));
        }

        values.push((FEATS_COMPLETED, Value::U8(feats.completed())));

        // What the new feats give; flags are only ever added, never lost.
        let flags = (0_u8..)
            .zip(registry::cosmetics())
            .map(|(number, _)| number)
            .filter(|&number| {
                before.outfit.found.contains(&number) || world.cosmetic_unlocked(number)
            })
            .map(u16::from);

        if let Some(value) = bits(original, fields, COSMETIC_UNLOCKS, flags) {
            values.push((COSMETIC_UNLOCKS, value));
        }
    }

    if let Some(Value::Array { kind, items }) = original.value(fields, FEATS_PROGRESS) {
        let now: Vec<Value> = items
            .iter()
            .zip(feats.progress)
            .map(|(item, progress)| match *item {
                Value::F32(_) => Value::F32(progress as f32),
                _ => item.clone(),
            })
            .collect();

        if now != *items {
            values.push((
                FEATS_PROGRESS,
                Value::Array {
                    kind: *kind,
                    items: now,
                },
            ));
        }
    }

    let outfit = world.outfit();

    if before.outfit.worn != outfit.worn
        && let Some(Value::Array { kind, items }) = original.value(fields, COSMETIC_DATA)
    {
        let mut now = items.clone();

        for ((item, &number), &was) in now.iter_mut().zip(&outfit.worn).zip(&before.outfit.worn) {
            if number != was
                && let Some(cosmetic) = registry::cosmetics().get(usize::from(number))
            {
                *item = Value::Text(cosmetic.key.as_bytes().to_vec());
            }
        }

        values.push((
            COSMETIC_DATA,
            Value::Array {
                kind: *kind,
                items: now,
            },
        ));
    }

    if before.bundles != *world.bundles()
        && let Some(value) = bundles(original, fields, world)
    {
        values.push((BUNDLES, value));
    }

    if before.scroll_timer != world.scroll_timer() {
        values.push((SCROLL_TIMER, Value::U16(world.scroll_timer())));
    }

    if before.hints != world.hints()
        && let Some(Value::Array { kind, items }) = original.value(fields, HINTS)
    {
        let mut now = items.clone();

        for (item, hint) in now.iter_mut().zip(world.hints()) {
            *item = Value::Bool(u8::from(hint));
        }

        values.push((
            HINTS,
            Value::Array {
                kind: *kind,
                items: now,
            },
        ));
    }

    if before.playtime != world.playtime() {
        values.push((PLAYTIME, Value::U32(world.playtime())));
    }

    for (name, value) in values {
        // A save without the field stays without it.
        if original
            .value(fields, name)
            .is_some_and(|before| before.kind() == value.kind() && *before != value)
        {
            replace(original, out, GLOBALS, name, value)?;
        }
    }

    Ok(())
}

/// The flags `set`, as long as the list the save has.
fn bits(
    original: &SaveFile,
    fields: &[Field],
    name: &str,
    set: impl IntoIterator<Item = u16>,
) -> Option<Value> {
    let Some(Value::Bits { len, bytes }) = original.value(fields, name) else {
        return None;
    };
    let mut now = vec![0; bytes.len()];

    for number in set.into_iter().filter(|number| number < len) {
        if let Some(byte) = now.get_mut(usize::from(number / 8)) {
            *byte |= 1 << (number % 8);
        }
    }

    Some(Value::Bits {
        len: *len,
        bytes: now,
    })
}

fn bundles(original: &SaveFile, fields: &[Field], world: &World) -> Option<Value> {
    let Some(Value::Records(records)) = original.value(fields, BUNDLES) else {
        return None;
    };
    let mut records = records.clone();

    for (record, bundle) in records.iter_mut().zip(world.bundles()) {
        if let Some(Value::Array { items, .. }) = field_mut(original, record, COUNTS) {
            for (item, &count) in items.iter_mut().zip(&bundle.counts) {
                if matches!(item, Value::U8(_)) {
                    *item = Value::U8(count);
                }
            }
        }

        for (name, flag) in [(COMPLETE, bundle.complete), (COLLECTED, bundle.collected)] {
            if let Some(value) = field_mut(original, record, name) {
                *value = Value::Bool(u8::from(flag));
            }
        }
    }

    Some(Value::Records(records))
}
