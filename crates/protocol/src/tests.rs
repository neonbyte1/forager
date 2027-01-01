use forager_sim::{
    Area, Bomb, BundleState, Change, Clock, Dirt, Enemy, Inventory, Kind, Line, MAP_TILES, Map,
    Object, Person, PlayerId, Riddle, Scene, Sfx, Shot, ShotKind, Species, Speech, Tile, Upkeep,
    World, vec2,
};

use super::{
    ClientMessage, FightData, ServerMessage, WireChange, WorldData, decode, encode, heard,
};

fn overworld() -> Map {
    let mut tiles = vec![Tile::default(); MAP_TILES * MAP_TILES];

    tiles[1] = Tile {
        ground: 7,
        detail: 3,
    };

    let tree = Object {
        silhouette: None,
        id: 4,
        job: None,
        storage: Vec::new(),
        locks: Vec::new(),
        door: None,
        health: 0.0,
        kind: Kind::Other,
        extent: Area::default(),
        solid: false,
        name: "objTree".to_owned(),
        sprite: None,
        frame: 2,
        hidden: false,
        riddle: Default::default(),
        upkeep: Upkeep::default(),
        xp: 0,
        max_health: 0,
        structure: None,
        position: vec2(24.0, 40.0),
    };

    Map::overworld(tiles, &[vec2(40.0, 8.0)], vec![tree]).unwrap()
}

#[test]
fn a_world_arrives_as_it_was_sent() {
    let mut owner = World::new(overworld());
    let mut inventory = Inventory::empty(2);

    assert!(inventory.add("Forager.wood", 5));
    owner.set_inventory(inventory);
    owner.drop_item("Forager.stone".to_owned(), 1, vec2(1.0, 2.0));

    let sent = ServerMessage::Welcome {
        you: 1,
        world: WorldData::of(&owner),
    };
    let received: ServerMessage = decode(&encode(&sent).unwrap()).unwrap();
    let ServerMessage::Welcome { world, .. } = received else {
        panic!("not a welcome");
    };
    let world = world.into_world().unwrap();
    let map = world.map();

    assert_eq!(world.drops(), owner.drops());
    assert_eq!(world.inventory(), owner.inventory());

    assert_eq!(map.tiles(), overworld().tiles());
    assert_eq!(map.objects(), overworld().objects());
    assert!(map.bridges().eq(overworld().bridges()));
}

#[test]
fn a_dug_tile_outside_the_map_is_refused() {
    let dug = |column| {
        let change = Change::Dug((column, 0).into(), Dirt::default());

        WireChange::from(&change).into_change()
    };

    assert!(dug(0).is_some());
    assert!(dug(-1).is_none());
    assert!(dug(MAP_TILES as i32).is_none());
}

#[test]
fn refuses_extra_and_missing_bytes() {
    let mut bytes = encode(&ClientMessage::Input {
        x: 1.0,
        y: 0.0,
        swing: None,
        pointer: None,
    })
    .unwrap();

    bytes.push(0);
    assert!(decode::<ClientMessage>(&bytes).is_err());

    bytes.truncate(bytes.len() - 2);
    assert!(decode::<ClientMessage>(&bytes).is_err());
}

#[test]
fn refuses_a_world_that_cannot_be() {
    let broken = |change: fn(&mut WorldData)| {
        let mut world = WorldData::of(&World::new(overworld()));

        change(&mut world);

        world.into_world().is_none()
    };

    assert!(broken(|world| world.size.0 = f32::NAN));
    assert!(broken(|world| world.size.1 = 1e9));
    assert!(broken(|world| world.tiles.truncate(10)));
    assert!(broken(|world| world.objects[0].x = f32::INFINITY));
    assert!(broken(|world| world.inventory.coins = f64::NAN));
}

#[test]
fn a_fight_arrives_as_it_was_sent_and_nonsense_is_refused() {
    let mut enemy = Enemy::new(Species::Wizrob, 7, vec2(40.0, 50.0));

    enemy.frozen = 1;
    enemy.health = 12.0;

    let scene = Scene {
        enemies: vec![enemy],
        shots: vec![Shot::seen(
            ShotKind::IceBolt,
            vec2(1.0, 2.0),
            vec2(4.0, 0.0),
            true,
        )],
        bombs: vec![Bomb::new(vec2(3.0, 3.0), true)],
        envenomed: vec![5],
        ..Scene::default()
    };
    let bytes = encode(&FightData::of(&scene)).unwrap();
    let back = decode::<FightData>(&bytes).unwrap().into_scene().unwrap();

    assert_eq!(FightData::of(&back), FightData::of(&scene));

    let mut broken = scene;

    broken.shots[0].position.x = f32::NAN;
    assert!(FightData::of(&broken).into_scene().is_none());
}

#[test]
fn a_crowd_of_enemies_takes_few_bytes_each() {
    const CROWD: u32 = 256;
    // Ids and places as large as a land-full world has them.
    let enemies = (0..CROWD)
        .map(|number| {
            let mut enemy = Enemy::new(Species::Slime, 1_000_000 + number, vec2(1300.25, 900.5));

            enemy.health = 24.0;
            enemy.max_health = 24.0;

            enemy
        })
        .collect();
    let scene = Scene {
        enemies,
        ..Scene::default()
    };
    let bytes = encode(&FightData::of(&scene)).unwrap();

    assert!(bytes.len() < 20 * CROWD as usize, "{}", bytes.len());

    let back = decode::<FightData>(&bytes).unwrap().into_scene().unwrap();

    assert_eq!(back.enemies[0].position, vec2(1300.25, 900.5));
    assert_eq!(back.enemies[0].health, 24.0);
}

#[test]
fn what_puzzles_keep_arrives_and_nonsense_is_refused() {
    let mut map = overworld();
    let riddle = Riddle {
        solved: true,
        socket: Some("Forager.ruby".to_owned()),
        thawed: 12.0,
        burn: 30,
        frozen: 100,
    };

    map.objects_mut()[0].riddle = riddle.clone();

    let mut owner = World::new(map);

    owner.set_puzzles([4, 1, 6, 12, 3, 1, 0]);
    owner.set_clock(Clock::new(3, 40).unwrap());

    let world = WorldData::of(&owner).into_world().unwrap();

    assert_eq!(world.map().objects()[0].riddle, riddle);
    assert_eq!(world.puzzles(), owner.puzzles());
    assert_eq!(world.clock(), owner.clock());

    let mut broken = WorldData::of(&owner);

    broken.objects[0].riddle.thawed = f32::NAN;
    assert!(broken.into_world().is_none());

    for change in [
        Change::Riddle(4, riddle),
        Change::Moved(4, vec2(3.0, 5.0)),
        Change::Solved(vec2(1.0, 1.0)),
    ] {
        let sent = WireChange::from(&change);
        let bytes = encode(&sent).unwrap();
        let back = decode::<WireChange>(&bytes).unwrap().into_change();

        assert_eq!(back, Some(change));
    }

    let lost = Change::Moved(4, vec2(f32::NAN, 0.0));

    assert!(WireChange::from(&lost).into_change().is_none());
}

#[test]
fn every_sound_crosses_the_wire_and_nothing_else_does() {
    let ServerMessage::Sounds(numbers) = ServerMessage::sounds(Sfx::ALL) else {
        panic!("not a sound message");
    };

    assert!(heard(&numbers).eq(Sfx::ALL.iter().copied()));
    assert_eq!(heard(&[u8::MAX]).count(), 0);
}

#[test]
fn the_story_crosses_the_wire_and_nonsense_does_not() {
    let mut owner = World::new(Map::open(vec2(400.0, 400.0)));
    let mut feats = owner.feats().clone();

    feats.unlocked[61] = true;
    owner.set_feats(feats.clone());

    let person = Person {
        quest: Some("egg".to_owned()),
        state: Some("started".to_owned()),
        requirement: Some((52, 1)),
        listener: Some(PlayerId::from_number(2)),
        ..Person::default()
    };

    owner.set_person(7, person.clone());

    let guest = WorldData::of(&owner).into_world().unwrap();

    assert_eq!(guest.feats().unlocked, feats.unlocked);
    assert_eq!(guest.people().collect::<Vec<_>>(), [(7, &person)]);

    let speech = Speech {
        to: PlayerId::from_number(1),
        speaker: Some(7),
        lines: vec![Line::Key("dialogueGoblin0".to_owned())],
        question: None,
    };

    for change in [
        Change::Speech(speech.clone()),
        Change::Person(7, person),
        Change::Feat(61),
        Change::Bundle(4, BundleState::default()),
        Change::Prompt(PlayerId::from_number(1), 3),
    ] {
        let bytes = encode(&WireChange::from(&change)).unwrap();

        assert_eq!(
            decode::<WireChange>(&bytes).unwrap().into_change(),
            Some(change)
        );
    }

    let flood = Change::Speech(Speech {
        lines: vec![Line::Text("a".repeat(10_000))],
        ..speech
    });

    assert!(WireChange::from(&flood).into_change().is_none());
    assert!(WireChange::Feat(200).into_change().is_none());

    let mut feats = owner.feats().clone();

    feats.progress[0] = f64::NAN;

    assert!(
        WireChange::from(&Change::Feats(Box::new(feats)))
            .into_change()
            .is_none()
    );
}
