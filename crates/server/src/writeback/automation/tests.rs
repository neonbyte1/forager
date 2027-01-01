use forager_save::{Field, SaveFile, Value};
use forager_sim::{Change, Vec2, World, vec2};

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
