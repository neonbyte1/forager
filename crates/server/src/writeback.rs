//! Puts what changed in a world back into the save it was loaded from.
//!
//! Only values that differ are touched, so that everything this does not understand
//! stays as the original game wrote it.

use forager_save::{Field, SaveFile, Value};
use forager_sim::{
    Enemy, ICE, Inventory, Job, Kind, LANTERN_DOWN, NOTHING, Object, ROOM_OBJECTS, Species, Vec2,
    World, shows_state,
};

use self::progress::{bombs, deaths, droids, found, ritual};
use crate::slot::story::DROPS_CHEST;
use crate::slot::{
    CHARACTER, DIG_SPOTS, DOWN, GEAR, GLOBALS, LIGHT, MELT, NO_DROID, OBJECT_LISTS, PUSHED,
    PUZZLES, RUN_FINISHED, RUN_TIMER, SELECTED, SOCKETS, SlotError, TIMER, ZONE_DATA, clock, items,
    job, number, point, positive, records, riddle, stack, storage, string, ticks, upkeep, vitals,
};

mod automation;
mod lands;
mod options;
mod progress;
mod records;
mod story;

/// Where the game keeps what moves.
const ENEMY_LIST: &str = "Entities";

/// The two files of a slot.
#[derive(Clone)]
pub(crate) struct Original {
    pub(crate) game: SaveFile,
    pub(crate) overworld: SaveFile,
}

/// `original` must be the save the world was loaded from, not an earlier result.
/// `selected` is what the save's player has in hand, if somebody plays them.
pub(crate) fn written_back(
    original: &Original,
    world: &World,
    player: Vec2,
    selected: Option<u8>,
) -> Result<Original, SlotError> {
    let mut out = original.clone();

    // The game keeps the same place with the character and with the zone.
    position(&original.game, &mut out.game, CHARACTER, player)?;

    // Of a level of the Void nothing of the zone is kept.
    if !world.in_void() {
        position(&original.overworld, &mut out.overworld, ZONE_DATA, player)?;

        let deaths = progress::death_count(&original.game)?;

        objects(&original.overworld, &mut out.overworld, world, deaths)?;
        no_save(&original.overworld, &mut out.overworld, world)?;
        lands::terrain(&original.overworld, &mut out.overworld, world)?;
        lands::bridges(&original.overworld, &mut out.overworld, world)?;
        lands::floors(&original.overworld, &mut out.overworld, world)?;
        drops(&original.overworld, &mut out.overworld, world)?;
        bombs(&original.overworld, &mut out.overworld, world)?;
        automation::dirt(&original.overworld, &mut out.overworld, world)?;
    }

    lands::bought(&original.game, &mut out.game, world)?;
    ritual(&original.game, &mut out.game, world)?;
    puzzles(&original.game, &mut out.game, world)?;
    daytime(&original.game, &mut out.game, world)?;
    options::weather(&original.game, &mut out.game, world)?;
    options::pinned(&original.game, &mut out.game, world)?;
    gear(&original.game, &mut out.game, world)?;
    character(&original.game, &mut out.game, world, selected)?;
    inventory(&original.game, &mut out.game, world.inventory())?;
    coins(&original.game, &mut out.game, world.inventory().coins)?;
    living(&original.game, &mut out.game, world)?;
    automation::globals(&original.game, &mut out.game, world)?;
    deaths(&original.game, &mut out.game, world)?;
    found(&original.game, &mut out.game, world)?;
    droids(&original.game, &mut out.game, world)?;
    story::globals(&original.game, &mut out.game, world)?;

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
        && shows_state(&object.name)
        && frame != object.frame
        && let Some(value) = field_mut(original, record, "Image")
    {
        *value = Value::U8(object.frame);

        return true;
    }

    false
}

/// Updates what a puzzle object remembers.
fn memory(original: &SaveFile, record: &mut [Field], object: &Object) -> bool {
    let before = riddle(original, record);
    let now = &object.riddle;
    let mut values = Vec::new();

    if before.solved != now.solved {
        values.push(("Solved", Value::Bool(u8::from(now.solved))));
    }

    if before.socket != now.socket {
        let item = now.socket.as_deref().unwrap_or(NOTHING);

        values.push(("Socket", Value::Id(item.as_bytes().to_vec())));
    }

    if before.thawed != now.thawed {
        values.push((MELT, Value::F32(ICE - now.thawed)));
    }

    if PUSHED.contains(&object.name.as_str())
        && let Some(&Value::Bool(down)) = original.value(record, DOWN)
        && (down > 0) != (object.frame == LANTERN_DOWN)
    {
        values.push((DOWN, Value::Bool(u8::from(object.frame == LANTERN_DOWN))));
    }

    let mut changed = false;

    for (name, value) in values {
        if let Some(target) = field_mut(original, record, name) {
            *target = value;
            changed = true;
        }
    }

    changed
}

/// The time of day.
fn daytime(original: &SaveFile, out: &mut SaveFile, world: &World) -> Result<(), SlotError> {
    let fields = original
        .chunk(GLOBALS)
        .ok_or(SlotError::Missing("GLOB chunk"))?
        .fields();
    let before = clock(original, fields);
    let now = world.clock();

    if before.state() != now.state() && original.value(fields, LIGHT).is_some() {
        replace(original, out, GLOBALS, LIGHT, Value::U8(now.state()))?;
    }

    if before.timer() != now.timer() && original.value(fields, TIMER).is_some() {
        let timer = Value::U32(now.timer());

        replace(original, out, GLOBALS, TIMER, timer)?;
    }

    if before.run() != now.run() && original.value(fields, RUN_TIMER).is_some() {
        let run = Value::U32(now.run());

        replace(original, out, GLOBALS, RUN_TIMER, run)?;
    }

    if now.finished() && !before.finished() && original.value(fields, RUN_FINISHED).is_some() {
        replace(original, out, GLOBALS, RUN_FINISHED, Value::Bool(1))?;
    }

    Ok(())
}

/// The progress of the puzzles and what lies in the tower's sockets.
fn puzzles(original: &SaveFile, out: &mut SaveFile, world: &World) -> Result<(), SlotError> {
    let fields = original
        .chunk(GLOBALS)
        .ok_or(SlotError::Missing(PUZZLES))?
        .fields();

    if let Some(Value::Array { kind, items }) = original.value(fields, PUZZLES) {
        let mut now = items.clone();

        for (item, progress) in now.iter_mut().zip(world.puzzles()) {
            if matches!(item, Value::U8(_)) {
                *item = Value::U8(progress);
            }
        }

        if now != *items {
            let value = Value::Array {
                kind: *kind,
                items: now,
            };

            replace(original, out, GLOBALS, PUZZLES, value)?;
        }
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

/// What gear changed about the character, and what they have in hand.
fn character(
    original: &SaveFile,
    out: &mut SaveFile,
    world: &World,
    selected: Option<u8>,
) -> Result<(), SlotError> {
    const SIZE: &str = "InventorySize";

    let fields = original
        .chunk(CHARACTER)
        .ok_or(SlotError::Missing("CHAR chunk"))?
        .fields();
    let stats = world.character();

    // Boons of the blood altar add to it.
    if let Some(&Value::F32(before)) = original.value(fields, "Wrath")
        && before != stats.wrath
    {
        replace(original, out, CHARACTER, "Wrath", Value::F32(stats.wrath))?;
    }

    for (name, now) in [
        ("AttackSpeed", stats.attack_ticks),
        ("MaxSpeed", stats.max_speed),
        ("Acceleration", stats.acceleration),
        ("Friction", stats.friction),
    ] {
        if original
            .value(fields, name)
            .and_then(positive)
            .is_some_and(|before| before != now)
        {
            replace(original, out, CHARACTER, name, Value::F32(now))?;
        }
    }

    options::bar(original, out, fields, world)?;
    options::flagged(original, out, fields, world)?;

    for (name, now) in [
        (SIZE, u8::try_from(world.inventory().slots.len()).ok()),
        (SELECTED, selected),
    ] {
        if let Some(now) = now
            && let Some(&Value::U8(before)) = original.value(fields, name)
            && before != now
        {
            replace(original, out, CHARACTER, name, Value::U8(now))?;
        }
    }

    Ok(())
}

/// Removes what was broken and updates the health of what was hit.
fn objects(
    original: &SaveFile,
    out: &mut SaveFile,
    world: &World,
    loaded_deaths: u32,
) -> Result<(), SlotError> {
    // Ids count through the lists in order, as loading assigns them.
    let mut id = 0;

    for list in OBJECT_LISTS {
        let mut changed = false;
        let mut kept = Vec::new();

        for record in records(original, zone(original)?, list)? {
            let object = world.map().objects().iter().find(|object| object.id == id);

            id += 1;

            let enemy = world.enemies().iter().find(|enemy| enemy.id == id - 1);

            if let Some(enemy) = enemy {
                let mut record = record.clone();

                changed |= foe(original, &mut record, enemy);
                kept.push(record);

                continue;
            }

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

            changed |= automation::position(original, &mut record, object);
            changed |= automation::upkeep(original, &mut record, object);
            changed |= automation::market(original, &mut record, object, world);
            changed |= story::record(original, &mut record, object, world);
            changed |= station(original, &mut record, object)?;
            changed |= structure(original, &mut record, object);
            changed |= switch(original, &mut record, object);
            changed |= plant(original, &mut record, object, world);
            changed |= memory(original, &mut record, object);
            changed |= vault(original, &mut record, object)?;
            kept.push(record);
        }

        for object in spawned(original, world, list)? {
            kept.push(records::new_record(out, world, list, object)?);
            changed = true;
        }

        if list == ENEMY_LIST {
            let loaded = loaded(original)?;
            let new = world.enemies().iter().filter(|enemy| {
                // The crystals of a boss are gone with the game.
                enemy.species != Species::ToxicCrystal
                    && enemy.instance.is_none()
                    && (loaded..ROOM_OBJECTS).contains(&enemy.id)
            });

            for enemy in new {
                let deaths = enemy
                    .species
                    .is_overlord()
                    .then(|| World::deaths_before(enemy, loaded_deaths));

                kept.push(records::new_enemy(out, enemy, deaths)?);
                changed = true;
            }
        }

        if changed {
            replace(original, out, ZONE_DATA, list, Value::Records(kept))?;
        }
    }

    // Numbered after the other lists, as loading does.
    let before = records(original, zone(original)?, DIG_SPOTS)?;
    let mut kept: Vec<Vec<Field>> = (id..)
        .zip(before)
        .filter(|&(id, _)| world.map().objects().iter().any(|object| object.id == id))
        .map(|(_, record)| record.clone())
        .collect();
    let mut changed = kept.len() != before.len();

    for object in spawned(original, world, DIG_SPOTS)? {
        kept.push(records::new_record(out, world, DIG_SPOTS, object)?);
        changed = true;
    }

    if changed {
        replace(original, out, ZONE_DATA, DIG_SPOTS, Value::Records(kept))?;
    }

    Ok(())
}

/// Places appeared where nothing may be saved; none ever goes.
fn no_save(original: &SaveFile, out: &mut SaveFile, world: &World) -> Result<(), SlotError> {
    let new: Vec<&Object> = spawned(original, world, records::NO_SAVE_LIST)?.collect();

    if new.is_empty() {
        return Ok(());
    }

    let mut kept = crate::slot::records(original, zone(original)?, records::NO_SAVE_LIST)?.to_vec();

    for object in new {
        kept.push(records::new_record(
            out,
            world,
            records::NO_SAVE_LIST,
            object,
        )?);
    }

    replace(
        original,
        out,
        ZONE_DATA,
        records::NO_SAVE_LIST,
        Value::Records(kept),
    )
}

/// Updates how far a plant has grown.
fn plant(original: &SaveFile, record: &mut [Field], object: &Object, world: &World) -> bool {
    if object.kind != Kind::Plant {
        return false;
    }

    let mut changed = false;

    for (name, now) in [
        ("Image", Value::U8(object.frame)),
        ("Grows", Value::Bool(u8::from(world.grows(object.id)))),
    ] {
        if original
            .value(record, name)
            .is_some_and(|before| *before != now)
            && let Some(value) = field_mut(original, record, name)
        {
            *value = now;
            changed = true;
        }
    }

    changed
}

/// What was spawned since loading and belongs in `list`: everything numbered past
/// the records of the save.
fn spawned<'a>(
    original: &SaveFile,
    world: &'a World,
    list: &'static str,
) -> Result<impl Iterator<Item = &'a Object>, SlotError> {
    let loaded = loaded(original)?;
    // What appeared in a room has no place in this save.
    let outside = world.map().overworld_size();

    Ok(world.map().objects().iter().filter(move |object| {
        (loaded..ROOM_OBJECTS).contains(&object.id)
            && object.position.cmplt(outside).all()
            && records::list_of(object) == list
    }))
}

/// How many ids the records of the save take.
fn loaded(original: &SaveFile) -> Result<u32, SlotError> {
    let mut loaded = 0;

    for name in OBJECT_LISTS.into_iter().chain([DIG_SPOTS]) {
        loaded += records(original, zone(original)?, name)?.len();
    }

    u32::try_from(loaded).map_err(|_| SlotError::Missing(DIG_SPOTS))
}

/// Updates where an enemy is and what health it has left.
fn foe(original: &SaveFile, record: &mut [Field], enemy: &Enemy) -> bool {
    let mut changed = false;

    if let Some(&Value::F32(health)) = original.value(record, "HP")
        && health.is_finite()
        && health != enemy.health
        && let Some(value) = field_mut(original, record, "HP")
    {
        *value = Value::F32(enemy.health);
        changed = true;
    }

    if let Some(&Value::Bool(bearer)) = original.value(record, DROPS_CHEST)
        && (bearer > 0) != enemy.drops_chest
        && let Some(value) = field_mut(original, record, DROPS_CHEST)
    {
        *value = Value::Bool(u8::from(enemy.drops_chest));
        changed = true;
    }

    if original
        .value(record, "Position")
        .and_then(point)
        .is_some_and(|before| before != enemy.position)
        && let Some(value) = field_mut(original, record, "Position")
    {
        *value = place(enemy.position);
        changed = true;
    }

    changed
}

fn place(position: Vec2) -> Value {
    Value::Array {
        kind: Value::F32(0.0).kind(),
        items: vec![Value::F32(position.x), Value::F32(position.y)],
    }
}

/// Writes a structure's droid, boost and rest back if they changed.
fn structure(original: &SaveFile, record: &mut [Field], object: &Object) -> bool {
    let before = upkeep(original, record);
    let now = object.upkeep;
    let mut changed = false;
    let droid = now
        .droid
        .and_then(|skin| i16::try_from(skin).ok())
        .unwrap_or(NO_DROID);

    if before.droid != now.droid
        && let Some(value) = field_mut(original, record, "Droid")
    {
        *value = Value::I16(droid);
        changed = true;
    }

    for (name, now) in [("Scroll", now.boost), ("Cooldown", now.cooldown)] {
        if ticks(original, record, name) != now
            && let Some(value) = field_mut(original, record, name)
        {
            *value = Value::U32(now);
            changed = true;
        }
    }

    for (name, before, now) in [
        (
            "FuelCells",
            i32::from(before.fuel_cells),
            i32::from(now.fuel_cells),
        ),
        ("FuelTimer", before.fuel_timer, now.fuel_timer),
    ] {
        if before != now
            && let Some(value) = field_mut(original, record, name)
            && let Some(counted) = counted(value, now)
        {
            *value = counted;
            changed = true;
        }
    }

    changed
}

/// `number` as a value of the same type as `like`, if it fits.
fn counted(like: &Value, number: i32) -> Option<Value> {
    match like {
        Value::U8(_) => u8::try_from(number).ok().map(Value::U8),
        Value::I16(_) => i16::try_from(number).ok().map(Value::I16),
        Value::U16(_) => u16::try_from(number).ok().map(Value::U16),
        Value::I32(_) => Some(Value::I32(number)),
        Value::U32(_) => u32::try_from(number).ok().map(Value::U32),
        _ => None,
    }
}

/// Hearts, energy, buffs and experience that differ from what was loaded.
fn living(original: &SaveFile, out: &mut SaveFile, world: &World) -> Result<(), SlotError> {
    let globals = original
        .chunk(GLOBALS)
        .ok_or(SlotError::Missing("GLOB chunk"))?
        .fields();
    let before = vitals(original, globals)?;
    let now = world.vitals();
    let mut character = Vec::new();

    // A character saved while dead comes back whole, as after the respawn.
    let hp = if now.hp == 0 { now.max_hp } else { now.hp };

    if hp != before.hp {
        character.push(("HP", Value::U8(hp)));
    }

    if now.max_hp != before.max_hp {
        character.push(("MaxHP", Value::U8(now.max_hp)));
    }

    if now.max_energy != before.max_energy {
        character.push(("MaxEnergy", Value::F32(now.max_energy)));
    }

    if now.energy != before.energy {
        character.push(("Energy", Value::F32(now.energy)));
        // Only what the bar is drawn from while it drains.
        character.push(("EnergyDrain", Value::F32(now.energy)));
    }

    if now.energy_gain != before.energy_gain {
        character.push(("EnergyGain", Value::F32(now.energy_gain)));
    }

    if now.experience != before.experience || now.next_level != before.next_level {
        character.push(("Experience", Value::F32(now.experience)));
        character.push(("ExperienceGain", Value::F32(now.experience)));
        character.push(("ExperienceCap", Value::F32(now.next_level)));
    }

    if now.buffs != before.buffs {
        character.push((
            "Buffs",
            Value::Array {
                kind: Value::U16(0).kind(),
                items: now.buffs.iter().map(|&left| Value::U16(left)).collect(),
            },
        ));
    }

    for (name, value) in character {
        replace(original, out, CHARACTER, name, value)?;
    }

    for (name, now, before) in [
        ("PlayerLevel", now.level, before.level),
        ("PlayerPoints", now.points, before.points),
    ] {
        if now != before {
            replace(original, out, GLOBALS, name, Value::U32(now))?;
        }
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
        ("CraftTime", Value::U32(now.progress as u32)),
        ("CraftInf", Value::Bool(u8::from(now.infinite))),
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

    let mut locked = false;

    if let Some(Value::Array { items, .. }) = field_mut(original, record, "Locks") {
        while items.len() < object.storage.len() {
            items.push(Value::Id(NOTHING.as_bytes().to_vec()));
        }

        for (slot, item) in items.iter_mut().enumerate() {
            let now = object.locks.get(slot).and_then(Option::as_deref);
            let before = string(item).filter(|item| item != NOTHING);

            if before.as_deref() != now {
                *item = Value::Id(now.unwrap_or(NOTHING).as_bytes().to_vec());
                locked = true;
            }
        }
    }

    Ok(locked || !changed.is_empty())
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
        // The architecture skill gives a vault more slots than its record has.
        while items.len() <= index {
            items.push(value(&None));
        }

        items[index] = value(slot);
    }

    Ok(())
}

/// Keeps the records of what still lies there and adds one for each new drop.
fn drops(original: &SaveFile, out: &mut SaveFile, world: &World) -> Result<(), SlotError> {
    const LIST: &str = "Resources";

    let before = records(original, zone(original)?, LIST)?;
    let mut after: Vec<Vec<Field>> = (0..)
        .zip(before)
        .filter_map(|(id, record)| {
            let drop = world.drops().iter().find(|drop| drop.id == id)?;
            let mut record = record.clone();

            // Others of its item may have joined it.
            if original.value(&record, "Stack").and_then(number) != Some(f64::from(drop.count))
                && let Some(value) = field_mut(original, &mut record, "Stack")
            {
                *value = Value::Text(drop.count.to_string().into_bytes());
            }

            Some(record)
        })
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
            ("Collect", Value::Bool(u8::from(drop.collect))),
        ]
        .into_iter()
        .map(|(name, value)| out.intern(name, value))
        .collect::<Result<_, _>>()
        .map_err(|_| SlotError::Missing("keys of a dropped item"))?;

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

    // The gathering skill can give more slots than a save has room for.
    while ids.len() < inventory.slots.len() {
        ids.push(Value::Id(NOTHING.as_bytes().to_vec()));
        counts.push(Value::Text(b"0".to_vec()));
        changed = true;
    }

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

/// `UnixTimestamp`: the seconds since 1970 as the local clock shows the time,
/// which is what GameMaker counts.
pub(crate) fn local_seconds() -> u64 {
    u64::try_from(chrono::Local::now().naive_local().and_utc().timestamp()).unwrap_or_default()
}

/// Notes when a save was written, which the menu of the original sorts by. One
/// without the field is left without.
pub(crate) fn stamp(original: &SaveFile, out: &mut SaveFile) {
    let now = u32::try_from(local_seconds()).unwrap_or(u32::MAX);
    let Some(fields) = out.chunk_mut(GLOBALS).map(|chunk| chunk.fields_mut()) else {
        return;
    };

    if let Some(target) = field_mut(original, fields, "Timestamp") {
        *target = Value::U32(now);
    }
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
