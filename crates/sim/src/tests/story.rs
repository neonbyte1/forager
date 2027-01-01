use crate::{
    Area, Change, Inventory, Kind, Line, MAP_TILES, Map, Object, PlayerId, Speech, Tile, Upkeep,
    Vec2, World, vec2,
};

use super::gathering::BODY;

const AT: Vec2 = vec2(200.0, 200.0);
const GOBLIN: &str = "objGoblin";
const CHEST: &str = "objTreasureChest";
const BONE: &str = "Forager.bone";

fn object(id: u32, name: &str, position: Vec2) -> Object {
    Object {
        silhouette: None,
        id,
        name: name.to_owned(),
        sprite: None,
        frame: 0,
        position,
        health: 10.0,
        kind: Kind::Other,
        extent: Area {
            min: Vec2::splat(-6.0),
            max: Vec2::splat(6.0),
        },
        solid: false,
        job: None,
        storage: Vec::new(),
        locks: Vec::new(),
        door: None,
        hidden: false,
        riddle: Default::default(),
        upkeep: Upkeep::default(),
        xp: 0,
        max_health: 0,
        structure: None,
    }
}

fn world(objects: Vec<Object>) -> (World, PlayerId) {
    let tiles = vec![
        Tile {
            ground: 1,
            detail: 0
        };
        MAP_TILES * MAP_TILES
    ];
    let map = Map::overworld(tiles, &[], objects).unwrap();
    let mut world = World::new(map);

    world.set_body(BODY);
    world.set_inventory(Inventory::empty(16));
    world.set_prototypes(vec![object(0, CHEST, Vec2::ZERO)]);

    let id = world.join(AT);

    world.take_changes();

    (world, id)
}

fn give(world: &mut World, item: &str, count: u32) {
    let mut inventory = world.inventory().clone();

    assert!(inventory.add(item, count));
    world.set_inventory(inventory);
}

fn speech(changes: &[Change]) -> Option<&Speech> {
    changes.iter().find_map(|change| match change {
        Change::Speech(speech) => Some(speech),
        _ => None,
    })
}

fn keys(speech: &Speech) -> Vec<&str> {
    speech
        .lines
        .iter()
        .filter_map(|line| match line {
            Line::Key(key) => Some(key.as_str()),
            Line::Text(_) => None,
        })
        .collect()
}

fn found<'a>(world: &'a World, name: &str) -> Option<&'a Object> {
    world
        .map()
        .objects()
        .iter()
        .find(|object| object.name == name)
}

#[test]
fn a_quest_takes_what_it_asks_for_and_pays_only_once_the_box_is_closed() {
    let (mut world, id) = world(vec![object(0, GOBLIN, AT + vec2(8.0, 0.0))]);

    assert!(world.use_object(id, 0));

    let told = world.take_changes();

    assert_eq!(
        keys(speech(&told).unwrap()),
        ["dialogueGoblin0", "dialogueGoblin1", "dialogueGoblin2"]
    );

    world.heard(id, 0);

    // 100 bones are wanted, and 99 are none of it.
    give(&mut world, BONE, 99);
    world.take_changes();
    world.use_object(id, 0);
    assert!(speech(&world.take_changes()).is_none());
    assert_eq!(world.stock(BONE), 99);

    give(&mut world, BONE, 3);
    assert!(world.use_object(id, 0));
    assert_eq!(world.stock(BONE), 2, "taken with the words");
    assert!(found(&world, CHEST).is_none(), "not before the box closes");

    // Somebody else closing it does nothing.
    let other = world.join(AT);

    world.heard(other, 0);
    assert!(found(&world, CHEST).is_none());

    world.heard(id, 0);

    let chest = found(&world, CHEST).unwrap();

    assert_eq!(chest.position, AT + vec2(8.0, 16.0));
    assert_eq!(chest.riddle.socket.as_deref(), Some("Forager.skullkey"));
    assert_eq!(world.feats().progress[61], 100.0);
    assert!((world.feats().progress[57] - 6.67).abs() < 1e-9);

    let person = world.person(&world.map().objects()[0]).unwrap();

    assert_eq!(person.quest.as_deref(), Some("funny"));
    assert_eq!(person.requirement, None);
}

#[test]
fn nobody_talks_from_afar_and_only_one_listens_at_a_time() {
    let (mut world, id) = world(vec![object(0, GOBLIN, AT + vec2(30.0, 0.0))]);

    world.use_object(id, 0);
    assert!(speech(&world.take_changes()).is_none());
    assert!(!world.person(&world.map().objects()[0]).unwrap().spoken);

    let other = world.join(AT + vec2(22.0, 0.0));

    assert!(world.use_object(other, 0));
    world.place(id, AT + vec2(22.0, 0.0));
    world.take_changes();
    world.use_object(id, 0);
    assert!(speech(&world.take_changes()).is_none(), "busy");

    // One who leaves takes nobody along.
    world.leave(other);
    assert!(
        world
            .person(&world.map().objects()[0])
            .unwrap()
            .listener
            .is_none()
    );
}

#[test]
fn only_four_lines_of_a_longer_speech_are_said() {
    let (mut world, id) = world(vec![object(0, "objPrincess", AT + vec2(8.0, 0.0))]);

    world.use_object(id, 0);

    assert_eq!(speech(&world.take_changes()).unwrap().lines.len(), 4);
}

#[test]
fn the_frogs_trivia_has_no_wrong_answer_and_ends_in_a_chest() {
    let (mut world, id) = world(vec![object(0, "objHopFrog", AT + vec2(8.0, 0.0))]);

    assert!(world.use_object(id, 0));
    assert_eq!(speech(&world.take_changes()).unwrap().lines.len(), 4);

    let other = world.join(AT);

    for round in 0..8 {
        world.heard(id, 0);

        let told = world.take_changes();
        let question = speech(&told).unwrap();

        assert_eq!(question.question, Some(round));

        // Neither another player nor a fourth answer counts.
        world.answer(other, 0, 0);
        world.answer(id, 0, 3);
        assert!(speech(&world.take_changes()).is_none());

        world.answer(id, 0, round % 3);
        assert!(speech(&world.take_changes()).is_some());
    }

    assert!(found(&world, "objHopFrog").is_some());
    world.heard(id, 0);
    assert!(found(&world, "objHopFrog").is_none());
    assert!(found(&world, CHEST).is_some());
    assert_eq!(world.feats().progress[15], 100.0);
}
