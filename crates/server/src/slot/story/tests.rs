use forager_save::{Field, SaveFile, Value};
use forager_sim::World;

use crate::furnish::stocked;
use crate::slot::{CHARACTER, GAME_FILE, GLOBALS, OVERWORLD_FILE, ZONE_DATA, load_slot};
use crate::store::tests::{array, point, slot_folder, text};
use crate::writeback::{Original, written_back};

fn record(save: &mut SaveFile, values: Vec<(&str, Value)>) -> Vec<Field> {
    values
        .into_iter()
        .map(|(name, value)| save.intern(name, value).unwrap())
        .collect()
}

fn set(save: &mut SaveFile, chunk: [u8; 4], name: &str, value: Value) {
    let field = save.intern(name, value).unwrap();
    let fields = save.chunk_mut(chunk).unwrap().fields_mut();

    fields.retain(|old| old.key != field.key);
    fields.push(field);
}

fn flags(len: u16, set: &[u16]) -> Value {
    let mut bytes = vec![0; usize::from(len.div_ceil(8))];

    for &bit in set {
        bytes[usize::from(bit / 8)] |= 1 << (bit % 8);
    }

    Value::Bits { len, bytes }
}

fn person(save: &mut SaveFile, name: &str, at: f32, quest: Value, state: &str) -> Vec<Field> {
    record(
        save,
        vec![
            ("Name", text(name)),
            ("Position", point(at, 100.0)),
            ("Image", Value::U8(0)),
            ("HP", Value::F32(3.0)),
            ("Quest", quest),
            ("HasSpoken", Value::Bool(1)),
            ("State", text(state)),
            (
                "ItemRequirement",
                array(vec![Value::U32(52), Value::U32(1)]),
            ),
        ],
    )
}

/// The store's test slot with a story in it.
fn story_save(test: &str) -> Original {
    let folder = slot_folder(test).join("source");
    let read = |file: &str| SaveFile::parse(&std::fs::read(folder.join(file)).unwrap()).unwrap();
    let mut game = read(GAME_FILE);
    let mut overworld = read(OVERWORLD_FILE);
    let bundle = record(
        &mut game,
        vec![
            ("Counts", array(vec![Value::U8(0); 10])),
            ("Complete", Value::Bool(0)),
            ("Collected", Value::Bool(0)),
        ],
    );
    let names = ["basichead", "basicbody", "basicbackpack", "basicwings"]
        .map(|name| text(&format!("Forager.{name}")));

    for (name, value) in [
        ("Bundles", Value::Records(vec![bundle; 8])),
        ("FeatsCompleted", Value::U8(1)),
        ("FeatsUnlocked", flags(103, &[0])),
        ("FeatsProgress", array(vec![Value::F32(0.0); 103])),
        ("CosmeticData", array(names.to_vec())),
        ("CosmeticUnlocks", flags(123, &[46])),
        ("ScrollTimer", Value::U16(500)),
        ("Hints", array(vec![Value::Bool(1); 4])),
        ("Playtime", Value::U32(1000)),
    ] {
        set(&mut game, GLOBALS, name, value);
    }

    let goblin = person(&mut overworld, "objGoblin", 100.0, text("egg"), "started");
    let frog = person(&mut overworld, "objHopFrog", 200.0, Value::U8(5), "<noone>");
    let trader = record(
        &mut overworld,
        vec![
            ("Name", text("objTrader")),
            ("Position", point(300.0, 100.0)),
            (
                "Items",
                array(vec![Value::Id(b"Forager.spiritorb".to_vec())]),
            ),
            ("Values", array(vec![Value::U32(70)])),
        ],
    );
    let sign = record(
        &mut overworld,
        vec![
            ("Name", text("objSignpost")),
            ("Position", point(400.0, 100.0)),
            ("HP", Value::F32(10.0)),
            ("Structure", text("Forager.ruby")),
            ("Message", text("")),
            ("Placed", Value::Bool(1)),
        ],
    );

    set(
        &mut overworld,
        ZONE_DATA,
        "Entities",
        Value::Records(vec![goblin, frog, trader]),
    );
    set(
        &mut overworld,
        ZONE_DATA,
        "Instances",
        Value::Records(vec![sign]),
    );

    Original { game, overworld }
}

fn world(save: &Original) -> World {
    stocked(load_slot(&save.game, &save.overworld).unwrap())
}

fn written(original: &Original, world: &World) -> Original {
    let position = original
        .game
        .chunk(CHARACTER)
        .and_then(|chunk| original.game.value(chunk.fields(), "Position"))
        .and_then(crate::slot::point)
        .unwrap();

    written_back(original, world, position, None).unwrap()
}

#[test]
fn a_save_nobody_played_keeps_its_story() {
    let original = story_save("unplayed");
    let after = written(&original, &world(&original));
    let fields = |save: &SaveFile, chunk| save.chunk(chunk).unwrap().fields().to_vec();

    for (after, before) in fields(&after.game, GLOBALS)
        .iter()
        .zip(fields(&original.game, GLOBALS))
    {
        let name = String::from_utf8_lossy(&original.game.keys()[usize::from(before.key)].name)
            .into_owned();

        assert_eq!((after, name.clone()), (&before, name));
    }

    // The half-told trivia starts over, which the next save holds for good.
    assert_eq!(
        written(&after, &world(&after))
            .overworld
            .to_bytes()
            .unwrap(),
        after.overworld.to_bytes().unwrap()
    );
}
