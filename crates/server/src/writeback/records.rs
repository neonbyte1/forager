//! Whole records, as the game writes them for things that turned up since loading.

use forager_save::{Field, SaveFile, Value};
use forager_sim::{
    CHEST, CHEST_SMALL, DIG_SPOT, Enemy, ICE, Kind, Object, Species, TRADER, World, is_entity,
    registry,
};

use super::{place, story};
use crate::slot::{DIG_SPOTS, NO_DROID, NOTHING, SlotError, UNDYED};

/// What hides from the save where nothing may be saved.
const NO_SAVE: &str = "objDontSaveHere";
pub(super) const NO_SAVE_LIST: &str = "NoSave";
const SPIKES: &str = "objSpikes";
const SIGNPOST: &str = "objSignpost";
const VAULT: &str = "objVault";
const MARKET: &str = "objMarket";
const FISH_TRAP: &str = "objFishTrap";
const QUARRY: &str = "objQuarry";
const LOWERED: &str = "objVolcanoPushDownPillar";
const FROZEN_CHEST: &str = "objFrozenChest";
/// The structure of a signpost that was put down.
const PET: &str = "objPet";
const DUMMY: &str = "objDummy";
/// The enemy a training dummy is to the game.
const DUMMY_TAG: &str = "Forager.cinderbloom";
const LOCOMOTIVE: &str = "objLocomotive";
const SPIKE_STRUCTURE_TYPE: u8 = 1;
/// A sprite the object's data leaves open.
const UNDEFINED: &str = "<undefined>";
/// Objects whose picture moves by itself.
const ANIMATED: [&str; 11] = [
    "objEyeStatue",
    "objSignpost",
    "objCookpot",
    "objMiningRod",
    "objFishTrap",
    "objPictographMonolith",
    "objRainbow",
    "objBonePile",
    "objBloodAltar",
    "objShrine",
    "objGiantCrystal",
];

/// The list a spawned object belongs in, as the game sorts them.
pub(super) fn list_of(object: &Object) -> &'static str {
    let name = object.name.as_str();

    if name == DIG_SPOT {
        DIG_SPOTS
    } else if name == NO_SAVE {
        NO_SAVE_LIST
    } else if object.kind == Kind::Plant {
        "Herbs"
    } else if is_entity(name) || name == SPIKES {
        "Entities"
    } else if object.kind == Kind::Resource
        || object.solid
        || object.structure.is_some()
        || [CHEST, CHEST_SMALL].contains(&name)
    {
        "Instances"
    } else {
        "Entities"
    }
}

fn text(value: &str) -> Value {
    Value::Text(value.as_bytes().to_vec())
}

fn id(value: &str) -> Value {
    Value::Id(value.as_bytes().to_vec())
}

fn boolean(value: bool) -> Value {
    Value::Bool(u8::from(value))
}

fn array(kind: u8, items: Vec<Value>) -> Value {
    Value::Array { kind, items }
}

/// An array of ids, and one of counts written as text, as the game keeps stacks.
fn stacks<'a>(
    stacks: impl Iterator<Item = (&'a str, u32)>,
    names: (&'static str, &'static str),
) -> [(&'static str, Value); 2] {
    let (ids, counts): (Vec<Value>, Vec<Value>) = stacks
        .map(|(item, count)| (id(item), text(&count.to_string())))
        .unzip();

    [
        (names.0, array(id("").kind(), ids)),
        (names.1, array(text("").kind(), counts)),
    ]
}

fn record(
    out: &mut SaveFile,
    values: impl IntoIterator<Item = (&'static str, Value)>,
) -> Result<Vec<Field>, SlotError> {
    values
        .into_iter()
        .map(|(name, value)| out.intern(name, value))
        .collect::<Result<_, _>>()
        .map_err(|_| SlotError::Missing("room for keys"))
}

fn key_of(item: u16) -> &'static str {
    registry::item_number(item).map_or(NOTHING, |item| item.key)
}

/// A whole record as the game writes one for a fresh object of this list.
pub(super) fn new_record(
    out: &mut SaveFile,
    world: &World,
    list: &'static str,
    object: &Object,
) -> Result<Vec<Field>, SlotError> {
    let name = ("Name", text(&object.name));
    let sprite = (
        "Sprite",
        text(object.sprite.as_deref().unwrap_or(UNDEFINED)),
    );
    let image = ("Image", Value::U8(object.frame));
    let position = ("Position", place(object.position));
    let experience = ("Experience", Value::U32(object.xp));
    let health = ("HP", Value::F32(object.health));
    let full = world
        .building(object.id)
        .map_or(object.max_health as f32, |building| building.max_health);
    let full = ("MaxHP", Value::F32(full));
    let dye = ("Dye", Value::U32(object.upkeep.dye.unwrap_or(UNDYED)));
    let rainbow = ("Rainbow", Value::U32(object.upkeep.rainbow));
    let mut values = match list {
        NO_SAVE_LIST => vec![position],
        DIG_SPOTS => vec![position, image, ("Puzzle", boolean(object.hidden))],
        "Herbs" => vec![
            name,
            position,
            image,
            ("Grows", boolean(world.grows(object.id))),
        ],
        "Entities" => vec![
            name,
            sprite,
            image,
            position,
            rainbow,
            experience,
            health,
            full,
            ("Pet", Value::U32(object.upkeep.pet)),
            dye,
        ],
        _ => vec![
            name,
            sprite,
            image,
            (
                "Speed",
                Value::F32(if ANIMATED.contains(&object.name.as_str()) {
                    1.0
                } else {
                    0.0
                }),
            ),
            position,
            rainbow,
            experience,
            health,
            full,
            ("Killed", boolean(false)),
            ("CraftItem", id(NOTHING)),
            ("CraftOrig", id(NOTHING)),
            ("CraftCount", text(&object.upkeep.stored.to_string())),
            (
                "CraftTime",
                Value::U32(if object.name == QUARRY {
                    0
                } else {
                    object.upkeep.work
                }),
            ),
            ("CraftInf", boolean(false)),
            ("Scroll", Value::U32(0)),
            ("Solved", boolean(object.riddle.solved)),
            (
                "Socket",
                id(object.riddle.socket.as_deref().unwrap_or(NOTHING)),
            ),
            ("Cooldown", Value::U32(0)),
            ("Droid", Value::I16(NO_DROID)),
            dye,
        ],
    };

    if list == "Entities" {
        if let Some(person) = world.person(object) {
            values.extend(story::fields(&object.name, &person));
        }

        creature_extras(&object.name, false, false, false, &mut values);
    }

    if object.name == TRADER {
        let stock = world
            .building(object.id)
            .map_or(&[][..], |building| building.stock.as_slice());
        let offered = stock
            .iter()
            .map(|&(item, count, _)| id(if count == 0 { NOTHING } else { key_of(item) }))
            .collect();
        let prices = stock
            .iter()
            .map(|&(_, _, price)| Value::U32(price))
            .collect();

        values.extend([
            ("Items", array(id("").kind(), offered)),
            ("Values", array(Value::U32(0).kind(), prices)),
        ]);
    }

    if object.name == PET {
        values.push(("Sitting", boolean(object.upkeep.sitting)));
    }

    if object.name == DUMMY {
        values.push(("Enemy", text(DUMMY_TAG)));
    }

    if list == "Instances" {
        // A locomotive is no structure to the game.
        if object.name != LOCOMOTIVE {
            structure_extras(world, object, &mut values);
        }

        object_extras(object, &mut values);
    }

    if object.name == SPIKES && object.structure.is_some() {
        values.push(("Enemy", text(Species::Spikes.save_tag())));
        values.push(("Type", Value::U8(SPIKE_STRUCTURE_TYPE)));
    }

    record(out, values)
}

fn creature_extras(
    name: &str,
    survives_day: bool,
    big: bool,
    drops_chest: bool,
    values: &mut Vec<(&'static str, Value)>,
) {
    if name == Species::Skeleton.object_name() || name == Species::Archer.object_name() {
        if name == Species::Skeleton.object_name() {
            values.extend([
                ("SurviveDay", boolean(survives_day)),
                ("DropsChest", boolean(drops_chest)),
                ("BigSkeleton", boolean(big)),
            ]);
        }
    } else if name == Species::Wizrob.object_name() {
        values.push(("DropsChest", boolean(drops_chest)));
    }
}

/// What a structure's record holds after what every object's does.
fn structure_extras(world: &World, object: &Object, values: &mut Vec<(&'static str, Value)>) {
    let Some(structure) = object.structure.and_then(registry::structure_number) else {
        return;
    };
    let building = world.building(object.id).cloned().unwrap_or_default();

    values.extend([
        ("Structure", text(structure.key)),
        ("Type", Value::U8(structure.material)),
        ("Face", Value::I8(building.face)),
        ("IsNuclear", boolean(object.upkeep.nuclear)),
        ("FuelCells", Value::I32(object.upkeep.fuel_cells.into())),
        ("FuelTimer", Value::I16(0)),
    ]);
    values.extend(stacks(
        building
            .paid
            .iter()
            .map(|&(item, count)| (key_of(item), count)),
        ("MatItems", "MatCounts"),
    ));

    let stored = |slot: &'_ Option<(String, u32)>| -> (String, u32) {
        slot.clone().unwrap_or_else(|| (NOTHING.to_owned(), 0))
    };

    match object.name.as_str() {
        FISH_TRAP => values.extend([
            (
                "Fish",
                Value::U16(u16::try_from(building.fish).unwrap_or(u16::MAX)),
            ),
            ("Catch", id(object.upkeep.catch.map_or(NOTHING, key_of))),
        ]),
        QUARRY => values.push(("Count", Value::U32(object.upkeep.work))),
        SIGNPOST => values.extend([
            ("Message", text(&building.message)),
            ("Placed", boolean(building.placed)),
        ]),
        VAULT => {
            let slots: Vec<(String, u32)> = object.storage.iter().map(stored).collect();

            values.extend(stacks(
                slots.iter().map(|(item, count)| (item.as_str(), *count)),
                ("Items", "Counts"),
            ));

            let locks = (0..object.storage.len())
                .map(|slot| {
                    id(object
                        .locks
                        .get(slot)
                        .and_then(Option::as_deref)
                        .unwrap_or(NOTHING))
                })
                .collect();

            values.push(("Locks", array(id("").kind(), locks)));
        }
        MARKET => {
            values.extend(stacks(
                // A sold out slot names nothing, whatever it held before.
                building.stock.iter().map(|&(item, count, _)| {
                    (if count == 0 { NOTHING } else { key_of(item) }, count)
                }),
                ("Items", "Counts"),
            ));

            let prices = building
                .stock
                .iter()
                .map(|&(_, _, price)| Value::U32(price))
                .collect();

            values.push(("Values", array(Value::U32(0).kind(), prices)));
        }
        _ => {}
    }
}

/// What some objects that are not structures say about themselves.
fn object_extras(object: &Object, values: &mut Vec<(&'static str, Value)>) {
    match object.name.as_str() {
        CHEST => values.extend([("Spawn", boolean(false)), ("Reward", id(NOTHING))]),
        CHEST_SMALL => values.push(("Boss", boolean(false))),
        LOWERED => values.push(("Down", boolean(false))),
        FROZEN_CHEST => values.push(("Melt", Value::F32(ICE - object.riddle.thawed))),
        _ => {}
    }
}

/// A record for an enemy that turned up since loading.
pub(super) fn new_enemy(
    out: &mut SaveFile,
    enemy: &Enemy,
    deaths: Option<u32>,
) -> Result<Vec<Field>, SlotError> {
    let name = enemy.species.object_name();
    let mut values = vec![
        ("Name", text(name)),
        ("Sprite", text(enemy.species.sprite())),
        ("Image", Value::U8(0)),
        ("Position", place(enemy.position)),
        ("Rainbow", Value::U32(0)),
        ("Experience", Value::U32(enemy.xp)),
        ("HP", Value::F32(enemy.health)),
        ("MaxHP", Value::F32(enemy.max_health)),
        ("Pet", Value::U32(0)),
        ("Dye", Value::U32(UNDYED)),
        ("Enemy", text(enemy.species.save_tag())),
    ];

    creature_extras(
        name,
        enemy.survives_day(),
        enemy.big,
        enemy.drops_chest,
        &mut values,
    );

    // A boss of a sigil keeps the death count it came at.
    if let Some(deaths) = deaths {
        let deaths = u16::try_from(deaths).unwrap_or(u16::MAX);

        values.push(("Deaths", Value::U16(deaths)));
    }

    if enemy.species == Species::Spikes {
        values.push(("Type", Value::U8(0)));
    }

    record(out, values)
}
