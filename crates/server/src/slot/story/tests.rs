use forager_save::{Field, SaveFile, Value};
use forager_sim::{Building, World};

use super::cosmetic_of;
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

#[test]
fn what_happened_to_people_feats_and_looks_is_found_again() {
    let original = story_save("played");
    let mut played = world(&original);

    assert_eq!(played.feats().total(), 1);
    assert!(played.cosmetic_unlocked(46));
    assert_eq!(played.scroll_timer(), 500);
    assert_eq!(played.playtime(), 1000);

    // Placed things are numbered first, then the entities in their order.
    let (sign_id, goblin, trader) = {
        let objects = played.map().objects();

        (objects[0].id, objects[1].clone(), objects[3].id)
    };
    let stock = &played.building(trader).unwrap().stock;

    assert_eq!((stock[0].0, stock[0].2), (192, 70));

    let mut person = played.person(&goblin).unwrap();

    assert_eq!(person.quest.as_deref(), Some("egg"));
    assert_eq!(person.requirement, Some((52, 1)));
    person.quest = Some("funny".to_owned());
    person.state = Some("talk".to_owned());
    person.requirement = None;
    played.set_person(goblin.id, person.clone());

    let mut feats = played.feats().clone();

    feats.unlocked[61] = true;
    feats.progress[61] = 100.0;
    feats.progress[57] = 6.67;
    played.set_feats(feats);

    let mut bundles = *played.bundles();

    bundles[4].counts[0] = 5;
    bundles[4].complete = true;
    played.set_bundles(bundles);
    played.wear_cosmetic(World::feat_reward(61).unwrap());
    played.set_scroll_timer(20);
    played.set_hints([true, true, false, true]);

    let sign = played.building(sign_id).unwrap().clone();

    assert!(sign.placed);
    played.set_building(
        sign_id,
        Building {
            message: "hello".to_owned(),
            ..sign
        },
    );

    let again = world(&written(&original, &played));

    assert_eq!(again.person(&goblin).unwrap(), person);
    assert_eq!(again.feats().unlocked, played.feats().unlocked);
    assert_eq!(again.feats().progress[57] as f32, 6.67);
    assert_eq!(again.bundles(), played.bundles());
    assert_eq!(again.outfit().worn, played.outfit().worn);
    assert!(again.cosmetic_unlocked(46), "flags are never lost");
    assert_eq!(again.scroll_timer(), 20);
    assert_eq!(again.hints(), [true, true, false, true]);
    assert_eq!(again.building(sign_id).unwrap().message, "hello");
}

#[test]
fn names_the_game_does_not_know_are_not_worn() {
    assert_eq!(cosmetic_of("Forager.basicbody"), Some(63));
    assert_eq!(cosmetic_of("Forager.nothinglikeit"), None);

    let mut original = story_save("unknown");

    set(
        &mut original.game,
        GLOBALS,
        "CosmeticData",
        array(vec![text("Forager.nothinglikeit"); 4]),
    );

    assert_eq!(world(&original).outfit().worn, [0, 63, 82, 93]);
}
