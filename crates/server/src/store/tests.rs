//! A small invented slot with one tree, one item on the ground and two inventory
//! slots.

use std::fs;
use std::path::{Path, PathBuf};

use forager_save::{Field, SaveFile, Value};
use forager_sim::{Change, PICKAXE, Vec2, World, vec2};

use super::{KEPT_BACKUPS, StoreError, check_slot, open_slot};
use crate::furnish::stocked;
use crate::slot::{CHARACTER, GAME_FILE, GLOBALS, OVERWORLD_FILE, Slot, ZONE_DATA};

pub(crate) const START: Vec2 = vec2(100.0, 100.0);
const MOVED: Vec2 = vec2(120.0, 90.0);
const MAP_TILES: usize = 84 * 84;
const ARRAY: u8 = 0x10;
const RECORDS: u8 = 0x11;
const KEYS: [(&str, u8); 27] = [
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
];

/// An uncompressed file with the key table and empty chunks.
fn blank(chunks: &[[u8; 4]]) -> SaveFile {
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

fn text(value: &str) -> Value {
    Value::Text(value.as_bytes().to_vec())
}

fn array(items: Vec<Value>) -> Value {
    Value::Array {
        kind: items.first().map_or(0x08, Value::kind),
        items,
    }
}

fn point(x: f32, y: f32) -> Value {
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
            ("Puzzles", array(vec![Value::U8(1), Value::U8(6)])),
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
            ("CraftTime", Value::I32(0)),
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
    world.drop_item("Forager.fiber".to_owned(), 7, vec2(8.0, 9.0));
    store.save(&world, MOVED).unwrap();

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
        store.save(&world, START).unwrap();
        store.save(&world, START).unwrap();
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

    assert!(world.order(player, 1, "Forager.coal", 3));

    for _ in 0..10 {
        world.step(&std::collections::BTreeMap::new());
    }

    store.save(&world, START).unwrap();

    let (again, _) = world_of(open_slot(&source, Some(&destination)).unwrap());
    let job = again.map().objects()[1].job.clone().unwrap();

    assert_eq!((job.item.as_str(), job.remaining), ("Forager.coal", 3));
    // Ten ticks of work without skills.
    assert_eq!(job.progress, 10.0);
    assert_eq!(again.stock("Forager.wood"), 3);
}

#[test]
fn puzzle_progress_is_found_again() {
    let folder = slot_folder("puzzles");
    let (source, destination) = (folder.join("source"), folder.join("played"));
    let (mut world, mut store) = world_of(open_slot(&source, Some(&destination)).unwrap());

    assert_eq!(world.pillars(), 1);

    world.set_pillars(3);
    world.set_gear(PICKAXE, "Forager.skullpickaxe");
    store.save(&world, START).unwrap();

    let (again, _) = world_of(open_slot(&source, Some(&destination)).unwrap());

    assert_eq!(again.pillars(), 3);
    assert_eq!(again.tool(), "Forager.skullpickaxe");
}
