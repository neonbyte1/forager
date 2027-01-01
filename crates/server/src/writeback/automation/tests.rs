use forager_save::{Field, SaveFile, Value};
use forager_sim::{Building, Change, Upkeep, Vec2, World, cell, vec2};

use crate::furnish::stocked;
use crate::slot::{CHARACTER, GLOBALS, Slot, ZONE_DATA, load_slot};
use crate::store::tests::{array, blank, point, text};
use crate::writeback::{Original, written_back};

const MAP_TILES: usize = 84 * 84;
const START: Vec2 = vec2(100.0, 100.0);
const WHITE: u32 = 0x00FF_FFFF;

fn record(save: &mut SaveFile, values: Vec<(&'static str, Value)>) -> Vec<Field> {
    values
        .into_iter()
        .map(|(name, value)| save.intern(name, value).unwrap())
        .collect()
}

fn id(name: &str) -> Value {
    Value::Id(name.as_bytes().to_vec())
}

fn ids(names: &[&str]) -> Value {
    array(names.iter().map(|name| id(name)).collect())
}

fn texts(values: &[&str]) -> Value {
    array(values.iter().map(|value| text(value)).collect())
}

/// What every thing of these records has.
fn thing(name: &str, at: Vec2, extra: Vec<(&'static str, Value)>) -> Vec<(&'static str, Value)> {
    let mut values = vec![
        ("Name", text(name)),
        ("Sprite", text("sprAny")),
        ("Image", Value::U8(0)),
        ("Position", point(at.x, at.y)),
        ("Rainbow", Value::U32(0)),
        ("Dye", Value::U32(WHITE)),
        ("HP", Value::F32(5.0)),
    ];

    values.extend(extra);

    values
}

fn original() -> Original {
    let mut game = blank(&[GLOBALS, CHARACTER]);
    let mut overworld = blank(&[ZONE_DATA]);
    let globals = record(
        &mut game,
        vec![
            ("Coins", text("0")),
            ("MarketRestock", Value::I32(500)),
            ("BankCoins", text("7")),
            ("PetType", Value::U8(2)),
        ],
    );
    let character = record(
        &mut game,
        vec![
            ("Position", point(START.x, START.y)),
            ("InventorySize", Value::U8(1)),
            ("InventoryData", ids(&["."])),
            ("InventoryCounts", texts(&["0"])),
            ("GearData", Value::Records(Vec::new())),
            ("MaxEnergy", Value::F32(72.0)),
        ],
    );

    *game.chunk_mut(GLOBALS).unwrap().fields_mut() = globals;
    *game.chunk_mut(CHARACTER).unwrap().fields_mut() = character;

    let instances = [
        thing(
            "objBank",
            vec2(200.0, 200.0),
            vec![("CraftCount", text("3")), ("CraftTime", Value::U32(20))],
        ),
        thing(
            "objQuarry",
            vec2(240.0, 200.0),
            vec![("Count", Value::U32(100))],
        ),
        thing(
            "objFishTrap",
            vec2(280.0, 200.0),
            vec![
                ("Structure", text("Forager.bottledbeetle")),
                ("Fish", Value::U16(900)),
                ("Catch", id(".")),
            ],
        ),
        thing(
            "objMarket",
            vec2(320.0, 200.0),
            vec![
                ("Structure", text("Forager.hide")),
                ("Items", ids(&[".", "Forager.stone"])),
                ("Counts", texts(&["0", "4"])),
                ("Values", array(vec![Value::U32(0), Value::U32(3)])),
            ],
        ),
        thing(
            "objVault",
            vec2(360.0, 200.0),
            vec![
                ("Items", ids(&["Forager.stone"])),
                ("Counts", texts(&["2"])),
                ("Locks", ids(&["."])),
            ],
        ),
        thing(
            "objFurnace",
            vec2(400.0, 200.0),
            vec![
                ("Structure", text("Forager.stone")),
                ("IsNuclear", Value::Bool(0)),
            ],
        ),
        thing("objFence", vec2(440.0, 200.0), Vec::new()),
    ]
    .map(|values| record(&mut overworld, values))
    .to_vec();
    let entities = [
        thing(
            "objChicken",
            vec2(500.0, 200.0),
            vec![("Pet", Value::U32(0))],
        ),
        thing(
            "objPet",
            vec2(540.0, 200.0),
            vec![("Sitting", Value::Bool(0))],
        ),
    ]
    .map(|values| record(&mut overworld, values))
    .to_vec();
    // Column 6 and 7 of row 6, as the game packs them.
    let dirt = [0x0606, 0x0706]
        .map(|packed| {
            record(
                &mut overworld,
                vec![
                    ("Position", Value::U16(packed)),
                    ("Sprite", text("sprDirt")),
                    ("Image", Value::U8(0)),
                ],
            )
        })
        .to_vec();
    let zone = record(
        &mut overworld,
        vec![
            ("Position", point(START.x, START.y)),
            ("TerrainData", array(vec![Value::U16(1); MAP_TILES])),
            ("Bridges", Value::Records(Vec::new())),
            ("Instances", Value::Records(instances)),
            ("Herbs", Value::Records(Vec::new())),
            ("Entities", Value::Records(entities)),
            ("DigSpots", Value::Records(Vec::new())),
            ("Dirt", Value::Records(dirt)),
            ("Resources", Value::Records(Vec::new())),
        ],
    );

    *overworld.chunk_mut(ZONE_DATA).unwrap().fields_mut() = zone;

    Original { game, overworld }
}

fn load(files: &Original) -> (World, Slot) {
    let loaded = load_slot(&files.game, &files.overworld).unwrap();
    let again = load_slot(&files.game, &files.overworld).unwrap();

    (stocked(loaded), again)
}

fn upkeep(world: &mut World, number: u32, change: impl FnOnce(&mut Upkeep)) {
    let mut upkeep = world.map().objects()[number as usize].upkeep;

    change(&mut upkeep);
    world.apply(Change::Upkeep(number, upkeep));
}

#[test]
fn an_untouched_automated_world_is_written_as_it_was() {
    let files = original();
    let (world, slot) = load(&files);
    let written = written_back(&files, &world, slot.player, None).unwrap();

    assert_eq!(
        written.game.to_bytes().unwrap(),
        files.game.to_bytes().unwrap()
    );
    assert_eq!(
        written.overworld.to_bytes().unwrap(),
        files.overworld.to_bytes().unwrap()
    );
}

#[test]
fn what_farms_and_machines_keep_is_found_again() {
    let files = original();
    let (mut world, slot) = load(&files);

    upkeep(&mut world, 0, |bank| {
        bank.stored = 9;
        bank.work = 40;
    });
    upkeep(&mut world, 1, |quarry| quarry.work = 640);
    upkeep(&mut world, 2, |trap| trap.catch = Some(67));
    world.set_building(
        2,
        Building {
            fish: 340,
            ..Building::default()
        },
    );
    world.apply(Change::Stock(3, vec![(0, 0, 0), (1, 2, 3)]));
    world.apply(Change::Locks(4, vec![Some("Forager.stone".to_owned())]));
    upkeep(&mut world, 5, |furnace| furnace.nuclear = true);
    world.map_mut().objects_mut()[5].structure = Some(81);
    world.apply(Change::Dressed(5, "sprNuclearFurnace".to_owned()));
    world.apply(Change::Switched(6, 3));
    upkeep(&mut world, 7, |chicken| {
        chicken.pet = 1800;
        chicken.dye = Some(0x0012_3456);
        chicken.rainbow = 600;
    });
    world.apply(Change::Moved(7, vec2(512.0, 210.0)));
    upkeep(&mut world, 8, |pet| pet.sitting = true);
    world.apply(Change::Undug(cell(vec2(104.0, 104.0))));
    world.apply(Change::Dug(
        cell(vec2(120.0, 104.0)),
        forager_sim::Dirt {
            irrigated: true,
            frame: 0,
        },
    ));
    world.apply(Change::Dug(
        cell(vec2(152.0, 56.0)),
        forager_sim::Dirt {
            irrigated: false,
            frame: 0,
        },
    ));
    world.set_market_restock(123.0);
    world.set_bank_coins(40);
    world.set_pet_type(5);

    let written = written_back(&files, &world, slot.player, None).unwrap();
    let (again, slot) = load(&written);
    let objects = again.map().objects();

    assert_eq!((objects[0].upkeep.stored, objects[0].upkeep.work), (9, 40));
    assert_eq!(objects[1].upkeep.work, 640);
    assert_eq!(objects[2].upkeep.catch, Some(67));
    assert_eq!(again.building(2).unwrap().fish, 340);
    assert_eq!(again.building(3).unwrap().stock, [(0, 0, 0), (1, 2, 3)]);
    assert_eq!(objects[4].locks, [Some("Forager.stone".to_owned())]);
    assert!(objects[5].upkeep.nuclear);
    assert_eq!(objects[5].structure, Some(81));
    assert_eq!(objects[5].sprite.as_deref(), Some("sprNuclearFurnace"));
    assert_eq!(objects[6].frame, 3);
    assert_eq!(objects[7].upkeep.pet, 1800);
    assert_eq!(objects[7].upkeep.dye, Some(0x0012_3456));
    assert_eq!(objects[7].upkeep.rainbow, 600);
    assert_eq!(objects[7].position, vec2(512.0, 210.0));
    assert!(objects[8].upkeep.sitting);

    // Row 6 of column 7, and row 3 of column 9, as the original unpacks them.
    let places: Vec<Value> = match written
        .overworld
        .value(written.overworld.chunk(ZONE_DATA).unwrap().fields(), "Dirt")
    {
        Some(Value::Records(records)) => records
            .iter()
            .map(|record| written.overworld.value(record, "Position").unwrap().clone())
            .collect(),
        other => panic!("no dirt list: {other:?}"),
    };

    assert_eq!(places, [Value::U16(0x0706), Value::U16(0x0903)]);
    assert_eq!(again.map().dirt().count(), 2);
    assert!(
        again
            .map()
            .dirt_at(cell(vec2(120.0, 104.0)))
            .unwrap()
            .irrigated
    );
    assert_eq!(slot.economy.market_restock, 123.0);
    assert_eq!(slot.economy.bank_coins, 40);
    assert_eq!(slot.economy.pet_type, 5);
}

#[test]
fn a_new_market_names_nothing_in_a_sold_out_slot() {
    let files = original();
    let (mut world, slot) = load(&files);
    let mut market = world.map().objects()[3].clone();

    // Past the nine things of the save.
    market.id = 9;
    world.set_prototypes(vec![market.clone()]);
    world.apply(Change::Spawned(Box::new(market)));
    world.map_mut().objects_mut().last_mut().unwrap().structure = Some(21);
    world.apply(Change::Stock(9, vec![(0, 0, 0), (1, 2, 3)]));

    let written = written_back(&files, &world, slot.player, None).unwrap();
    let zone = written.overworld.chunk(ZONE_DATA).unwrap().fields();
    let Some(Value::Records(instances)) = written.overworld.value(zone, "Instances") else {
        panic!("no instances");
    };
    let new = instances.last().unwrap();

    assert_eq!(
        written.overworld.value(new, "Items"),
        Some(&ids(&[".", "Forager.stone"]))
    );
}
