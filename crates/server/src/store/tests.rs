//! A small invented slot with one tree, one item on the ground and two inventory
//! slots.

use std::fs;
use std::path::{Path, PathBuf};

use forager_save::{Field, SaveFile, Value};
use forager_sim::{
    Area, BRAZIER, CHEST, CHEST_SMALL, Change, Clock, Command, DIG_SPOT, Dirt, Finds, ICE,
    Inventory, Kind, Object, PICKAXE, Pin, PlayerId, RAIN, ROOM_OBJECTS, Room, Species, Toolbar,
    Vec2, World, vec2,
};

use super::{KEPT_BACKUPS, StoreError, check_slot, open_slot};
use crate::furnish::stocked;
use crate::slot::{CHARACTER, GAME_FILE, GLOBALS, OVERWORLD_FILE, Slot, ZONE_DATA};

pub(crate) const START: Vec2 = vec2(100.0, 100.0);
const MOVED: Vec2 = vec2(120.0, 90.0);
const MAP_TILES: usize = 84 * 84;
const ARRAY: u8 = 0x10;
const RECORDS: u8 = 0x11;
const KEYS: [(&str, u8); 66] = [
    ("Coins", 0x0b),
    ("InventorySize", 0x01),
    ("InventoryData", ARRAY),
    ("InventoryCounts", ARRAY),
    ("TerrainData", ARRAY),
    ("Bridges", RECORDS),
    ("Instances", RECORDS),
    ("Herbs", RECORDS),
    ("Entities", RECORDS),
    ("Resources", RECORDS),
    ("Position", ARRAY),
    ("Name", 0x0b),
    ("HP", 0x08),
    ("Item", 0x12),
    ("Stack", 0x0b),
    ("Collect", 0x0a),
    ("GearData", RECORDS),
    ("CraftItem", 0x12),
    ("CraftOrig", 0x12),
    ("CraftCount", 0x0b),
    ("CraftTime", 0x05),
    ("Items", ARRAY),
    ("Counts", ARRAY),
    ("DigSpots", RECORDS),
    ("Category", 0x0b),
    ("Puzzles", ARRAY),
    ("Item", 0x0b),
    ("Dirt", RECORDS),
    ("Sprite", 0x0b),
    ("Image", 0x01),
    ("AttackSpeed", 0x08),
    ("MaxSpeed", 0x08),
    ("ToolbarSelected", 0x01),
    ("HP", 0x01),
    ("Energy", 0x08),
    ("EnergyDrain", 0x08),
    ("Buffs", ARRAY),
    ("Droids", ARRAY),
    ("AssignedDroids", 0x03),
    ("Droid", 0x04),
    ("MaxHP", 0x08),
    ("Experience", 0x05),
    ("Rainbow", 0x05),
    ("Pet", 0x05),
    ("Dye", 0x05),
    ("Enemy", 0x0b),
    ("DeathCount", 0x03),
    ("MaxHP", 0x01),
    ("Experience", 0x08),
    ("ExperienceGain", 0x08),
    ("ExperienceCap", 0x08),
    ("Solved", 0x0a),
    ("Socket", 0x12),
    ("Melt", 0x08),
    ("Down", 0x0a),
    ("Puzzle", 0x0a),
    ("GameTimer", 0x05),
    ("LightState", 0x01),
    ("Speed", 0x08),
    ("Killed", 0x0a),
    ("CraftInf", 0x0a),
    ("Scroll", 0x05),
    ("Cooldown", 0x05),
    ("Chests", ARRAY),
    ("Secrets", ARRAY),
    ("ChestsOpened", 0x01),
];

/// An uncompressed file with the key table and empty chunks.
pub(crate) fn blank(chunks: &[[u8; 4]]) -> SaveFile {
    let mut keys = (KEYS.len() as u32).to_le_bytes().to_vec();

    for (name, kind) in KEYS {
        keys.extend(name.as_bytes());
        keys.extend([0, kind]);
    }

    let names: Vec<[u8; 4]> = [*b"KEYS"].iter().chain(chunks).copied().collect();
    let mut offset = 10 + names.len() * 12;
    let mut out = b"cndr\x03\x00".to_vec();

    out.extend((names.len() as u32).to_le_bytes());

    for (index, name) in names.iter().enumerate() {
        let length = if index == 0 { keys.len() } else { 0 };

        out.extend(name);
        out.extend((length as u32).to_le_bytes());
        out.extend((offset as u32).to_le_bytes());
        offset += length;
    }

    out.extend(keys);

    SaveFile::parse(&out).unwrap()
}

pub(crate) fn text(value: &str) -> Value {
    Value::Text(value.as_bytes().to_vec())
}

pub(crate) fn array(items: Vec<Value>) -> Value {
    Value::Array {
        kind: items.first().map_or(0x08, Value::kind),
        items,
    }
}

pub(crate) fn point(x: f32, y: f32) -> Value {
    array(vec![Value::F32(x), Value::F32(y)])
}

fn fields(save: &SaveFile, values: Vec<(&str, Value)>) -> Vec<Field> {
    values
        .into_iter()
        .map(|(name, value)| save.field(name, value).unwrap())
        .collect()
}

fn fill(save: &mut SaveFile, chunk: [u8; 4], values: Vec<(&str, Value)>) {
    let filled = fields(save, values);

    *save.chunk_mut(chunk).unwrap().fields_mut() = filled;
}

/// Writes the slot into a new folder below the system's temporary one.
pub(crate) fn slot_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("forager-store-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    let mut game = blank(&[GLOBALS, CHARACTER]);
    let mut overworld = blank(&[ZONE_DATA]);

    fill(
        &mut game,
        GLOBALS,
        vec![
            ("Coins", text("5.5")),
            (
                "Puzzles",
                array([1, 0, 6, 0, 0, 1, 0].map(Value::U8).to_vec()),
            ),
            ("GameTimer", Value::U32(100)),
            ("LightState", Value::U8(3)),
            ("Droids", array(vec![Value::U16(3)])),
            ("AssignedDroids", Value::U16(0)),
            ("DeathCount", Value::U16(2)),
            ("Chests", array(vec![Value::U32(100_261)])),
            ("Secrets", array(Vec::new())),
            ("ChestsOpened", Value::U8(1)),
        ],
    );

    let pickaxe = fields(
        &game,
        vec![
            ("Category", text("Forager.Pickaxe")),
            ("Item", text("Forager.goldenpickaxe")),
        ],
    );
    let ids = vec![
        Value::Id(b"Forager.stone".to_vec()),
        Value::Id(b".".to_vec()),
    ];

    fill(
        &mut game,
        CHARACTER,
        vec![
            ("Position", point(START.x, START.y)),
            ("InventorySize", Value::U8(2)),
            ("HP", Value::U8(2)),
            ("Experience", Value::F32(0.0)),
            ("ExperienceGain", Value::F32(0.0)),
            ("ExperienceCap", Value::F32(80.0)),
            ("Energy", Value::F32(30.0)),
            ("EnergyDrain", Value::F32(30.0)),
            ("Buffs", array(vec![Value::U16(0); 21])),
            ("AttackSpeed", Value::F32(27.0)),
            ("MaxSpeed", Value::F32(1.005)),
            ("ToolbarSelected", Value::U8(0)),
            ("GearData", Value::Records(vec![pickaxe])),
            ("InventoryData", array(ids)),
            ("InventoryCounts", array(vec![text("4"), text("0")])),
        ],
    );

    let tree = fields(
        &overworld,
        vec![
            ("Name", text("objTree")),
            ("Position", point(40.0, 40.0)),
            ("HP", Value::F32(9.0)),
        ],
    );
    let lying = fields(
        &overworld,
        vec![
            ("Position", point(200.0, 200.0)),
            ("Item", Value::Id(b"Forager.coal".to_vec())),
            ("Stack", text("2")),
            ("Collect", Value::Bool(0)),
        ],
    );

    let id = |name: &str| Value::Id(name.as_bytes().to_vec());
    let furnace = fields(
        &overworld,
        vec![
            ("Name", text("objFurnace")),
            ("Position", point(96.0, 96.0)),
            ("CraftItem", id(".")),
            ("CraftOrig", id(".")),
            ("CraftCount", text("0")),
            ("CraftTime", Value::U32(0)),
            ("CraftInf", Value::Bool(0)),
            ("Droid", Value::I16(-4)),
        ],
    );
    let vault = fields(
        &overworld,
        vec![
            ("Name", text("objVault")),
            ("Position", point(300.0, 300.0)),
            ("Items", array(vec![id("Forager.wood"), id(".")])),
            ("Counts", array(vec![text("9"), text("0")])),
        ],
    );

    fill(
        &mut overworld,
        ZONE_DATA,
        vec![
            ("Position", point(START.x, START.y)),
            ("TerrainData", array(vec![Value::U16(1); MAP_TILES])),
            ("Bridges", Value::Records(Vec::new())),
            ("Instances", Value::Records(vec![tree, furnace, vault])),
            ("Herbs", Value::Records(Vec::new())),
            ("Entities", Value::Records(Vec::new())),
            ("DigSpots", Value::Records(Vec::new())),
            ("Dirt", Value::Records(Vec::new())),
            ("Resources", Value::Records(vec![lying])),
        ],
    );

    let source = folder.join("source");

    fs::create_dir_all(source.join("Zones")).unwrap();
    fs::write(source.join(GAME_FILE), game.to_bytes().unwrap()).unwrap();
    fs::write(source.join(OVERWORLD_FILE), overworld.to_bytes().unwrap()).unwrap();

    folder
}

fn files(slot: &Path) -> [Vec<u8>; 2] {
    [GAME_FILE, OVERWORLD_FILE].map(|file| fs::read(slot.join(file)).unwrap())
}

fn world_of(slot: Slot) -> (World, super::Store) {
    let mut slot = slot;
    let store = slot.store.take().unwrap();

    (stocked(slot), store)
}

#[test]
fn saving_an_untouched_world_changes_nothing() {
    let folder = slot_folder("untouched");

    check_slot(&folder.join("source")).unwrap();
}

#[test]
fn progress_is_found_again_and_the_source_is_left_alone() {
    let folder = slot_folder("progress");
    let (source, destination) = (folder.join("source"), folder.join("played"));
    let before = files(&source);
    let (mut world, mut store) = world_of(open_slot(&source, Some(&destination)).unwrap());
    let mut inventory = world.inventory().clone();

    assert!(inventory.add("Forager.wood", 3));
    inventory.coins += 1.0;
    world.set_inventory(inventory.clone());
    world.apply(Change::Removed(0));
    world.apply(Change::Taken(0));
    world.lay("Forager.fiber".to_owned(), 7, vec2(8.0, 9.0), false);
    store.save(&world, MOVED, None).unwrap();

    let slot = open_slot(&source, Some(&destination)).unwrap();

    assert_eq!(slot.player, MOVED);

    let (again, _) = world_of(slot);

    assert_eq!(again.map().objects().len(), 2);
    assert_eq!(again.inventory(), &inventory);
    assert_eq!(again.drops().len(), 1);
    assert_eq!(again.drops()[0].item, "Forager.fiber");
    assert_eq!(again.drops()[0].count, 7);
    assert_eq!(files(&source), before);
}

#[test]
fn earlier_states_are_kept_up_to_a_limit() {
    let folder = slot_folder("backups");
    let (source, destination) = (folder.join("source"), folder.join("played"));

    for run in 0..=KEPT_BACKUPS + 2 {
        let (mut world, mut store) = world_of(open_slot(&source, Some(&destination)).unwrap());
        let mut inventory = world.inventory().clone();

        inventory.coins = f64::from(run);
        world.set_inventory(inventory);
        // Twice in one run makes one backup.
        store.save(&world, START, None).unwrap();
        store.save(&world, START, None).unwrap();
    }

    let coins = |folder: &Path| {
        let (world, _) = world_of(open_slot(folder, Some(&folder.join("x"))).unwrap());

        world.inventory().coins
    };
    let backups = destination.join("backup");

    assert_eq!(coins(&backups.join("1")), f64::from(KEPT_BACKUPS + 1));
    assert_eq!(coins(&backups.join(KEPT_BACKUPS.to_string())), 2.0);
    assert!(!backups.join((KEPT_BACKUPS + 1).to_string()).exists());
}

#[test]
fn refuses_to_write_where_it_loads_from() {
    let folder = slot_folder("same");
    let source = folder.join("source");

    for destination in [source.clone(), source.join("../source")] {
        let refused = open_slot(&source, Some(&destination));

        assert!(matches!(refused, Err(StoreError::SameFolder)));
    }
}

#[test]
fn a_job_under_way_and_the_vault_it_used_are_found_again() {
    let folder = slot_folder("crafting");
    let (source, destination) = (folder.join("source"), folder.join("played"));
    let (mut world, mut store) = world_of(open_slot(&source, Some(&destination)).unwrap());
    let player = world.join(START);

    assert!(world.order(player, 1, "Forager.coal", Some(3)));

    // One round of work.
    for _ in 0..20 {
        world.step(&std::collections::BTreeMap::new());
        world.gather(&std::collections::BTreeMap::new());
    }

    store.save(&world, START, None).unwrap();

    let (again, _) = world_of(open_slot(&source, Some(&destination)).unwrap());
    let job = again.map().objects()[1].job.clone().unwrap();

    assert_eq!((job.item.as_str(), job.remaining), ("Forager.coal", 3));
    // Twenty ticks of work without skills.
    assert_eq!(job.progress, 20.0);
    assert_eq!(again.stock("Forager.wood"), 3);
}

/// The slot's world with a room holding two small chests beside it.
fn with_chests(source: &Path, destination: &Path) -> (World, super::Store, PlayerId) {
    let mut slot = open_slot(source, Some(destination)).unwrap();
    let corner = vec2(2000.0, 0.0);
    let area = Area {
        min: corner,
        max: corner + Vec2::splat(400.0),
    };
    let mut room = Room {
        area,
        zones: vec![area],
        ..Room::default()
    };
    let chests = [(ROOM_OBJECTS, 100_260), (ROOM_OBJECTS + 1, 100_261)]
        .map(|(id, instance)| {
            room.instances.insert(id, instance);

            Object {
                silhouette: None,
                id,
                name: CHEST_SMALL.to_owned(),
                sprite: None,
                frame: 0,
                position: corner + Vec2::splat(100.0),
                health: 10.0,
                kind: Kind::Other,
                extent: Area {
                    min: Vec2::splat(-8.0),
                    max: Vec2::splat(8.0),
                },
                solid: true,
                job: None,
                storage: Vec::new(),
                locks: Vec::new(),
                door: None,
                hidden: false,
                riddle: Default::default(),
                upkeep: Default::default(),
                xp: 0,
                max_health: 0,
                structure: None,
            }
        })
        .to_vec();

    slot.map.add_room(room, chests);

    let (mut world, store) = world_of(slot);
    let player = world.join(corner + vec2(100.0, 120.0));

    (world, store, player)
}

#[test]
fn an_opened_chest_of_a_room_is_listed_and_stays_gone() {
    let folder = slot_folder("chests");
    let (source, destination) = (folder.join("source"), folder.join("played"));
    let (mut world, mut store, player) = with_chests(&source, &destination);
    let there = |world: &World, id: u32| world.map().objects().iter().any(|o| o.id == id);

    // Opened before the save was made.
    assert!(!there(&world, ROOM_OBJECTS));
    assert!(world.use_object(player, ROOM_OBJECTS + 1));
    store.save(&world, START, None).unwrap();

    let (again, ..) = with_chests(&source, &destination);

    assert!(!there(&again, ROOM_OBJECTS + 1));
    assert_eq!(
        again.finds(),
        &Finds {
            chests: Vec::new(),
            secrets: Vec::new(),
            chests_opened: 2,
        }
    );
}

#[test]
fn puzzle_progress_is_found_again() {
    let folder = slot_folder("puzzles");
    let (source, destination) = (folder.join("source"), folder.join("played"));
    let (mut world, mut store) = world_of(open_slot(&source, Some(&destination)).unwrap());

    assert_eq!(world.puzzles(), [1, 0, 6, 0, 0, 1, 0]);
    assert_eq!(world.clock(), Clock::new(3, 100).unwrap());

    world.set_puzzles([3, 2, 6, 12, 5, 1, 4]);
    world.set_clock(Clock::new(0, 7).unwrap());
    world.set_gear(PICKAXE, "Forager.skullpickaxe");
    store.save(&world, START, None).unwrap();

    let (again, _) = world_of(open_slot(&source, Some(&destination)).unwrap());

    assert_eq!(again.puzzles(), [3, 2, 6, 12, 5, 1, 4]);
    assert_eq!(again.clock(), Clock::new(0, 7).unwrap());
    assert_eq!(again.tool(), "Forager.skullpickaxe");
}

#[test]
fn what_gear_changed_and_what_was_dug_are_found_again() {
    let folder = slot_folder("gear");
    let (source, destination) = (folder.join("source"), folder.join("played"));
    let (mut world, mut store) = world_of(open_slot(&source, Some(&destination)).unwrap());
    let dug = forager_sim::cell(vec2(40.0, 200.0));
    let dirt = Dirt {
        irrigated: true,
        frame: 0,
    };

    for item in ["Forager.slimegloves", "Forager.slimeboots"] {
        let category = if item.ends_with("gloves") {
            "Forager.Gloves"
        } else {
            "Forager.Boots"
        };

        world.apply(Change::Equipped(category.to_owned(), item.to_owned()));
    }

    world.apply(Change::Dug(dug, dirt));
    world.lay("Forager.brick".to_owned(), 1, vec2(8.0, 8.0), true);
    store.save(&world, START, Some(3)).unwrap();

    let slot = open_slot(&source, Some(&destination)).unwrap();

    assert_eq!(slot.toolbar.selected, 3);
    assert_eq!(slot.map.dirt_at(dug), Some(dirt));
    assert_eq!(slot.character.attack_ticks, world.character().attack_ticks);
    assert_eq!(slot.character.max_speed, world.character().max_speed);
    assert!(
        slot.drops
            .iter()
            .any(|drop| drop.0 == "Forager.brick" && drop.3)
    );
}

#[test]
fn hearts_buffs_and_droids_are_found_again() {
    let folder = slot_folder("living");
    let (source, destination) = (folder.join("source"), folder.join("played"));
    let (mut world, mut store) = world_of(open_slot(&source, Some(&destination)).unwrap());
    let player = world.join(START);
    let mut vitals = *world.vitals();

    assert_eq!((vitals.hp, vitals.energy), (2, 30.0));

    vitals.hp = 1;
    vitals.energy = 12.5;
    vitals.buffs[2] = 900;
    world.set_vitals(vitals);
    assert!(world.toggle_droid(player, 1));
    store.save(&world, START, None).unwrap();

    let (again, _) = world_of(open_slot(&source, Some(&destination)).unwrap());

    assert_eq!(again.vitals(), &vitals);
    assert_eq!(again.map().objects()[1].upkeep.droid, Some(3));
    assert_eq!((again.droids().len(), again.assigned_droids()), (0, 1));
}

/// The slot with a skeleton standing beside the start.
fn slot_with_enemy(name: &str) -> PathBuf {
    let folder = slot_folder(name);
    let file = folder.join("source").join(OVERWORLD_FILE);
    let mut overworld = SaveFile::parse(&fs::read(&file).unwrap()).unwrap();
    let skeleton = fields(
        &overworld,
        vec![
            ("Name", text("objSkeleton")),
            ("Position", point(START.x + 20.0, START.y)),
            ("HP", Value::F32(3.0)),
            ("MaxHP", Value::F32(6.0)),
            ("Experience", Value::U32(6)),
            ("Enemy", text("Forager.coal")),
        ],
    );
    let key = overworld.key("Entities", Value::Records(Vec::new()).kind());
    let zone = overworld.chunk_mut(ZONE_DATA).unwrap().fields_mut();

    zone.iter_mut()
        .find(|field| Some(field.key) == key)
        .unwrap()
        .value = Value::Records(vec![skeleton]);
    fs::write(file, overworld.to_bytes().unwrap()).unwrap();

    folder
}

#[test]
fn enemies_of_the_save_keep_their_wounds_and_stay_dead() {
    let folder = slot_with_enemy("enemies");
    let (source, destination) = (folder.join("source"), folder.join("played"));
    let untouched = files(&source);
    let (mut world, mut store) = world_of(open_slot(&source, Some(&destination)).unwrap());

    assert_eq!(world.enemies().len(), 1);
    assert_eq!(world.enemies()[0].health, 3.0);

    // Nothing happened, so nothing is to differ.
    store.save(&world, START, None).unwrap();
    assert_eq!(files(&destination), untouched);

    let player = world.join(START);
    let mut vitals = *world.vitals();

    // A character saved while dead comes back whole, and the death is counted.
    assert!(world.hurt_player(player, vitals.hp));
    store.save(&world, START, None).unwrap();

    let (again, _) = world_of(open_slot(&source, Some(&destination)).unwrap());
    let game = SaveFile::parse(&fs::read(destination.join(GAME_FILE)).unwrap()).unwrap();
    let globals = game.chunk(GLOBALS).unwrap().fields();

    assert_eq!(game.value(globals, "DeathCount"), Some(&Value::U16(3)));
    vitals.hp = vitals.max_hp;
    assert_eq!(again.vitals().hp, vitals.hp);
    assert_eq!(again.enemies()[0].health, 3.0);

    world.set_toolbar(Toolbar::default());

    let aim = world.enemies()[0].position;
    let commands = std::collections::BTreeMap::from([(
        player,
        Command {
            direction: Vec2::ZERO,
            swing: Some(aim),
            pointer: None,
        },
    )]);

    // The player is back after three seconds and swings until the skeleton falls.
    for _ in 0..600 {
        world.step(&commands);
        world.gather(&commands);
    }

    assert!(
        world
            .enemies()
            .iter()
            .all(|enemy| enemy.species != Species::Skeleton)
    );
    store.save(&world, START, None).unwrap();

    let (again, _) = world_of(open_slot(&source, Some(&destination)).unwrap());

    assert!(again.enemies().is_empty());
}

/// The puzzle objects of [`slot_with_puzzles`] and where each stands.
const STATUE_AT: Vec2 = vec2(400.0, 400.0);
const BRAZIER_AT: Vec2 = vec2(430.0, 400.0);
const LANTERN_AT: Vec2 = vec2(460.0, 400.0);
const FROZEN_AT: Vec2 = vec2(490.0, 400.0);
const SKULL_AT: Vec2 = vec2(520.0, 400.0);
const SPOT_AT: Vec2 = vec2(552.0, 408.0);

/// The slot with puzzles that are not solved yet.
fn slot_with_puzzles(name: &str) -> PathBuf {
    let folder = slot_folder(name);
    let file = folder.join("source").join(OVERWORLD_FILE);
    let mut overworld = SaveFile::parse(&fs::read(&file).unwrap()).unwrap();
    let id = |name: &str| Value::Id(name.as_bytes().to_vec());
    let record = |name: &str, at: Vec2, extra: Vec<(&str, Value)>| {
        let mut values = vec![
            ("Name", text(name)),
            ("Position", point(at.x, at.y)),
            ("Image", Value::U8(0)),
            ("Solved", Value::Bool(0)),
            ("Socket", id(".")),
        ];

        values.extend(extra);

        fields(&overworld, values)
    };
    let mut skull = record(CHEST_SMALL, SKULL_AT, Vec::new());

    skull.extend(fields(
        &overworld,
        vec![("Sprite", text("sprTreasureChestSkull"))],
    ));

    let puzzles = vec![
        record("objSleepingStatue", STATUE_AT, Vec::new()),
        record(BRAZIER, BRAZIER_AT, Vec::new()),
        record(
            "objVolcanoPushDownPillar",
            LANTERN_AT,
            vec![("Down", Value::Bool(0))],
        ),
        record("objFrozenChest", FROZEN_AT, vec![("Melt", Value::F32(ICE))]),
        skull,
    ];
    let spot = fields(
        &overworld,
        vec![
            ("Position", point(SPOT_AT.x, SPOT_AT.y)),
            ("Image", Value::U8(1)),
            ("Puzzle", Value::Bool(1)),
        ],
    );

    for (list, records) in [("Instances", puzzles), ("DigSpots", vec![spot])] {
        let key = overworld.key(list, Value::Records(Vec::new()).kind());
        let zone = overworld.chunk_mut(ZONE_DATA).unwrap().fields_mut();
        let Some(Value::Records(before)) = zone
            .iter_mut()
            .find(|field| Some(field.key) == key)
            .map(|field| &mut field.value)
        else {
            panic!("no {list}");
        };

        before.extend(records);
    }

    fs::write(file, overworld.to_bytes().unwrap()).unwrap();

    folder
}

fn named<'a>(world: &'a World, name: &str) -> Vec<&'a Object> {
    world
        .map()
        .objects()
        .iter()
        .filter(|object| object.name == name)
        .collect()
}

/// A player of `world` at a puzzle object, and the object's id.
fn at(world: &mut World, name: &str) -> (PlayerId, u32) {
    let object = named(world, name)[0];
    let (id, position) = (object.id, object.position);

    (world.join(position), id)
}

#[test]
fn what_puzzles_remember_is_found_again() {
    let folder = slot_with_puzzles("riddles");
    let (source, destination) = (folder.join("source"), folder.join("played"));
    let untouched = files(&source);
    let (mut world, mut store) = world_of(open_slot(&source, Some(&destination)).unwrap());

    store.save(&world, START, None).unwrap();
    assert_eq!(files(&destination), untouched);
    assert!(named(&world, DIG_SPOT)[0].hidden);

    world.set_prototypes(
        [CHEST, CHEST_SMALL]
            .map(|name| Object {
                silhouette: None,
                id: 0,
                name: name.to_owned(),
                sprite: None,
                frame: 0,
                position: Vec2::ZERO,
                health: 10.0,
                kind: Kind::Other,
                extent: Default::default(),
                solid: true,
                job: None,
                storage: Vec::new(),
                locks: Vec::new(),
                door: None,
                hidden: false,
                riddle: Default::default(),
                upkeep: Default::default(),
                xp: 0,
                max_health: 10,
                structure: None,
            })
            .to_vec(),
    );

    let mut inventory = Inventory::empty(2);

    assert!(inventory.add("Forager.cinderbloom", 1));
    world.set_inventory(inventory);

    let (player, statue) = at(&mut world, "objSleepingStatue");

    assert!(world.offer(player, statue, "Forager.cinderbloom"));

    for name in [BRAZIER, "objVolcanoPushDownPillar", CHEST_SMALL] {
        let (player, object) = at(&mut world, name);

        assert!(world.use_object(player, object));
    }

    let frozen = named(&world, "objFrozenChest")[0];
    let (frozen, mut riddle) = (frozen.id, frozen.riddle.clone());

    riddle.thawed = 33.0;
    world.apply(Change::Riddle(frozen, riddle));
    store.save(&world, START, None).unwrap();

    let (again, _) = world_of(open_slot(&source, Some(&destination)).unwrap());
    let one = |name| named(&again, name)[0];

    assert!(one("objSleepingStatue").riddle.solved);
    assert_eq!(one("objSleepingStatue").frame, 1);
    assert_eq!(
        one("objSleepingStatue").riddle.socket.as_deref(),
        Some("Forager.cinderbloom")
    );
    assert!(one(BRAZIER).riddle.solved);
    assert_eq!(one("objVolcanoPushDownPillar").frame, 3);
    assert!(one("objVolcanoPushDownPillar").riddle.solved);
    assert_eq!(one("objFrozenChest").riddle.thawed, 33.0);
    assert!(named(&again, CHEST_SMALL).is_empty(), "opened");
    assert!(named(&again, DIG_SPOT)[0].hidden);
    // The statue's chest and the lantern's.
    assert_eq!(named(&again, CHEST).len(), 2);
    assert_eq!(again.puzzles()[1], 1);

    let saved = SaveFile::parse(&fs::read(destination.join(OVERWORLD_FILE)).unwrap()).unwrap();
    let zone = saved.chunk(ZONE_DATA).unwrap().fields();
    let Some(Value::Records(instances)) = saved.value(zone, "Instances") else {
        panic!("no instances");
    };

    assert!(
        instances
            .iter()
            .any(|record| saved.value(record, "Down") == Some(&Value::Bool(1)))
    );
}

/// The slot with the fields of the menus' choices and a sigil's boss that saw two
/// of its three deaths happen.
fn slot_with_choices(name: &str) -> PathBuf {
    let folder = slot_folder(name);
    let source = folder.join("source");
    let parse = |file: &str| SaveFile::parse(&fs::read(source.join(file)).unwrap()).unwrap();
    let (mut game, mut overworld) = (parse(GAME_FILE), parse(OVERWORLD_FILE));

    for (chunk, field, value) in [
        (GLOBALS, "PinRecipe", Value::Id(b".".to_vec())),
        (GLOBALS, "PinType", text("item")),
        (GLOBALS, "WeatherRainTimer", Value::F32(500.0)),
        (CHARACTER, "ToolbarLocked", Value::Bool(0)),
    ] {
        game.push(chunk, field, value).unwrap();
    }

    let globals = game.chunk(GLOBALS).unwrap().fields().to_vec();

    match game.value(&globals, "DeathCount") {
        Some(_) => {
            let key = game.key("DeathCount", Value::U16(0).kind());

            for field in game.chunk_mut(GLOBALS).unwrap().fields_mut() {
                if Some(field.key) == key {
                    field.value = Value::U16(3);
                }
            }
        }
        None => game.push(GLOBALS, "DeathCount", Value::U16(3)).unwrap(),
    }

    let boss = [
        ("Name", text("objSlimeKing")),
        ("Position", point(START.x + 60.0, START.y)),
        ("HP", Value::F32(1500.0)),
        ("MaxHP", Value::F32(1500.0)),
        ("Deaths", Value::U16(1)),
    ]
    .map(|(field, value)| overworld.intern(field, value).unwrap())
    .to_vec();
    let key = overworld.key("Entities", Value::Records(Vec::new()).kind());
    let zone = overworld.chunk_mut(ZONE_DATA).unwrap().fields_mut();

    zone.iter_mut()
        .find(|field| Some(field.key) == key)
        .unwrap()
        .value = Value::Records(vec![boss]);

    for (file, save) in [(GAME_FILE, game), (OVERWORLD_FILE, overworld)] {
        fs::write(source.join(file), save.to_bytes().unwrap()).unwrap();
    }

    folder
}

#[test]
fn a_pin_a_lock_the_weather_and_a_sigils_boss_are_found_again() {
    let folder = slot_with_choices("choices");
    let (source, destination) = (folder.join("source"), folder.join("played"));
    let (mut world, mut store) = world_of(open_slot(&source, Some(&destination)).unwrap());

    assert_eq!(
        world.boss_lives().collect::<Vec<_>>(),
        [(Species::SlimeKing, 3)]
    );
    assert_eq!(world.weather_timers()[RAIN], 500.0);
    assert!(!world.toolbar_locked());

    let mut timers = world.weather_timers();

    timers[RAIN] = 70.0;
    world.set_weather_timers(timers);
    world.set_pin(Some(Pin::Structure(1)));
    world.lock_toolbar(true);
    store.save(&world, START, None).unwrap();

    let (again, _) = world_of(open_slot(&source, Some(&destination)).unwrap());

    assert_eq!(again.pin(), Some(Pin::Structure(1)));
    assert!(again.toolbar_locked());
    assert_eq!(again.weather_timers()[RAIN], 70.0);
    assert_eq!(
        again.boss_lives().collect::<Vec<_>>(),
        [(Species::SlimeKing, 3)]
    );
}
