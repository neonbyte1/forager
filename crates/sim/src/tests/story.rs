use std::collections::BTreeMap;

use crate::registry::{self, Slot};
use crate::{
    Area, Building, Change, Command, Inventory, Kind, Line, MAP_TILES, Map, Object, PlayerId,
    ROOM_OBJECTS, Room, Speech, Tile, Upkeep, Vec2, World, vec2,
};

use super::gathering::BODY;

const AT: Vec2 = vec2(200.0, 200.0);
/// Where the room of the museum starts.
const MUSEUM: Vec2 = vec2(2000.0, 0.0);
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

fn tick(world: &mut World) {
    let commands: BTreeMap<PlayerId, Command> = BTreeMap::new();

    world.step(&commands);
    world.gather(&commands);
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

fn museum() -> (World, PlayerId) {
    let bundle = &registry::bundles()[4];
    let mut pedestal = object(
        ROOM_OBJECTS,
        "objMuseumBundle",
        MUSEUM + Vec2::from(bundle.position),
    );

    pedestal.solid = true;

    let (mut world, id) = world(Vec::new());
    let area = Area {
        min: MUSEUM,
        max: MUSEUM + Vec2::splat(416.0),
    };

    world.map_mut().add_room(
        Room {
            area,
            entry: MUSEUM + Vec2::splat(200.0),
            ..Room::default()
        },
        vec![pedestal],
    );
    world.place(id, MUSEUM + Vec2::splat(200.0));

    (world, id)
}

#[test]
fn a_full_bundle_sets_out_its_chest_and_counts_its_feat() {
    let (mut world, id) = museum();

    give(&mut world, BONE, 2);
    give(&mut world, "Forager.bottledtorchbug", 7);

    // Bones are none of the trapping bundle's.
    world.donate(id, 4, 0, true);
    assert_eq!(world.stock(BONE), 2);

    world.donate(id, 4, 1, false);
    assert_eq!(world.stock("Forager.bottledtorchbug"), 6);
    assert_eq!(world.bundles()[4].counts[0], 1);

    world.donate(id, 4, 1, true);
    assert_eq!(world.stock("Forager.bottledtorchbug"), 2, "five are wanted");

    for item in [
        "bottledbeetle",
        "bottledbutterfly",
        "bottleddeathmoth",
        "bottledfairy",
    ] {
        give(&mut world, &format!("Forager.{item}"), 5);

        let slot = world
            .inventory()
            .slots
            .iter()
            .position(|held| held.as_ref().is_some_and(|(held, _)| held.ends_with(item)))
            .unwrap();

        world.donate(id, 4, slot as u8, true);
    }

    assert!(world.bundles()[4].complete);
    assert!(!world.bundles()[4].collected);
    assert_eq!(world.feats().progress[73], 100.0);

    let chest = found(&world, CHEST).unwrap();
    let (chest, at) = (chest.id, chest.position);

    assert_eq!(at, MUSEUM + Vec2::splat(208.0));

    give(&mut world, "Forager.key", 1);
    world.place(id, at);
    world.use_object(id, chest);
    assert!(world.bundles()[4].collected);
}

#[test]
fn a_feat_unlocks_at_a_hundred_once_and_gives_its_cosmetic() {
    let (mut world, _) = world(Vec::new());
    let mut feats = world.feats().clone();

    feats.progress[61] = 99.999;
    world.set_feats(feats);
    tick(&mut world);
    assert!(!world.feats().unlocked[61]);

    let reward = World::feat_reward(61).unwrap();

    world.wear_cosmetic(reward);
    assert_ne!(world.outfit().worn[0], reward, "still locked");

    let mut feats = world.feats().clone();

    feats.progress[61] = 100.0;
    world.set_feats(feats);
    world.take_changes();
    tick(&mut world);
    assert!(world.feats().unlocked[61]);
    assert!(world.take_changes().contains(&Change::Feat(61)));

    tick(&mut world);
    assert!(!world.take_changes().contains(&Change::Feat(61)));

    world.wear_cosmetic(reward);

    let slot = registry::cosmetics()[usize::from(reward)].slot;

    assert_eq!(world.outfit().worn[slot as usize], reward);
}

#[test]
fn a_wardrobe_holds_only_what_is_unlocked() {
    let (mut world, _) = world(Vec::new());

    // Those no feat and no veteran gives: a save's flag alone.
    assert_eq!(world.wardrobe(Slot::Head).collect::<Vec<_>>(), [0]);

    world.remember_feats(11, false);
    assert!(world.cosmetic_unlocked(100));
    assert!(!world.cosmetic_unlocked(46));
}

#[test]
fn the_trader_sells_what_can_be_paid_until_it_is_gone() {
    let (mut world, id) = world(vec![object(0, "objTrader", AT + vec2(8.0, 0.0))]);
    let orb = registry::item_number(192).unwrap();

    world.apply(Change::Stock(0, vec![(192, 2, 10)]));

    let mut inventory = world.inventory().clone();

    inventory.coins = 15.0;
    world.set_inventory(inventory);

    world.buy_from_trader(id, 0, 0, true);
    assert_eq!(world.stock(orb.key), 1);
    assert_eq!(world.inventory().coins, 5.0);
    assert_eq!(world.building(0).unwrap().stock[0].1, 1);

    // Too far away to deal.
    world.place(id, AT + vec2(100.0, 0.0));
    world.sell_to_trader(id, 0, 0, true);
    assert_eq!(world.stock(orb.key), 1);

    world.place(id, AT);
    world.sell_to_trader(id, 0, 0, true);
    assert_eq!(world.stock(orb.key), 0);
    assert!(!world.drops().is_empty(), "the coins fall to the ground");
}

#[test]
fn only_a_blank_signpost_somebody_put_down_takes_words() {
    let (mut world, id) = world(vec![
        object(0, "objSignpost", AT + vec2(8.0, 0.0)),
        object(1, "objSignpost", AT - vec2(8.0, 0.0)),
    ]);

    world.set_building(
        0,
        Building {
            max_health: 10.0,
            placed: true,
            ..Building::default()
        },
    );
    world.set_building(
        1,
        Building {
            message: "of the island".to_owned(),
            ..Building::default()
        },
    );

    world.use_object(id, 0);
    assert!(world.take_changes().contains(&Change::Prompt(id, 0)));

    world.write_on_sign(id, 1, "mine");
    assert_eq!(world.building(1).unwrap().message, "of the island");

    world.write_on_sign(id, 0, &"A".repeat(40));
    assert_eq!(world.building(0).unwrap().message, "a".repeat(36));
    world.write_on_sign(id, 0, "again");
    assert_eq!(world.building(0).unwrap().message, "a".repeat(36));

    world.use_object(id, 1);
    assert_eq!(
        speech(&world.take_changes()).unwrap().lines,
        [Line::Text("of the island".to_owned())]
    );
}

#[test]
fn a_bookcase_is_read_once_and_the_books_rest_for_five_minutes() {
    let (mut world, id) = world(vec![object(0, "objBookcase", AT + vec2(8.0, 0.0))]);
    let area = Area {
        min: Vec2::ZERO,
        max: Vec2::splat(400.0),
    };

    world.enter_room(area);
    assert!(world.has_book(0));

    world.use_object(id, 0);
    assert!(!world.has_book(0));
    assert_eq!(world.drops().len(), 1);
    assert_eq!(world.scroll_timer(), 60 * 300);

    world.enter_room(area);
    assert!(!world.has_book(0), "resting");

    world.set_scroll_timer(1);
    tick(&mut world);
    world.enter_room(area);
    assert!(world.has_book(0));
}

#[test]
fn the_fox_mage_dabs_and_drops_for_whoever_stays_by() {
    let (mut world, id) = world(vec![object(0, "objFoxmage", AT + vec2(30.0, 0.0))]);

    for _ in 0..8 * 60 - 1 {
        tick(&mut world);
    }

    assert!(world.drops().is_empty());
    tick(&mut world);
    assert_eq!(world.drops()[0].item, "Forager.poop");
    assert_eq!(
        world.map().objects()[0].sprite.as_deref(),
        Some("sprFoxmageDab")
    );

    // Far away her patience starts over.
    world.place(id, AT + vec2(300.0, 0.0));

    for _ in 0..90 * 60 {
        tick(&mut world);
    }

    assert_eq!(
        world.map().objects()[0].sprite.as_deref(),
        Some("sprFoxmage")
    );
}

#[test]
fn only_the_obliterator_breaks_bookcases() {
    let (mut world, _) = world(vec![object(0, "objBookcase", AT)]);

    assert!(!world.obliterate_props(|_| true));
    assert_eq!(world.map().objects().len(), 1);

    world.set_gear(
        "Forager.Obliterator",
        registry::item_number(194).unwrap().key,
    );
    assert!(world.obliterate_props(|_| true));
    assert!(world.map().objects().is_empty());
}
