use std::collections::{BTreeMap, BTreeSet};

use crate::{
    Area, BRAZIER, CHEST, CHEST_SMALL, COIN, CUBE, Change, Clock, Door, EYE, ICE, Inventory, Kind,
    LAND_TILES, MONOLITH, MUSHROOM, NOTHING, Object, PlayerId, RECEPTOR, Room, SOCKET, STATUE,
    TILE, Toolbar, Vec2, World, buff, vec2,
};

use super::gathering::{PLAYER_AT, swing, tick, tree, world};

const LAND: f32 = LAND_TILES as f32 * TILE;
/// The corner of the land all overworld puzzles of these tests are on.
const CORNER: Vec2 = vec2(LAND, LAND);
const MIDDLE: Vec2 = vec2(LAND * 1.5, LAND * 1.5);
const ROOM_AT: Vec2 = vec2(2000.0, 0.0);
const ORB: &str = "Forager.spiritorb";

fn thing(id: u32, name: &str, position: Vec2) -> Object {
    Object {
        name: name.to_owned(),
        sprite: None,
        kind: Kind::Other,
        solid: false,
        ..tree(id, position)
    }
}

/// A world with `objects` in which chests can appear, and a player at `at`.
fn puzzle(objects: Vec<Object>, at: Vec2) -> (World, PlayerId) {
    let (mut world, id) = world(objects);

    world.set_prototypes(vec![
        thing(0, CHEST, Vec2::ZERO),
        thing(0, CHEST_SMALL, Vec2::ZERO),
    ]);
    world.place(id, at);

    (world, id)
}

fn chests(world: &World, name: &str) -> Vec<Vec2> {
    world
        .map()
        .objects()
        .iter()
        .filter(|object| object.name == name)
        .map(|object| object.position)
        .collect()
}

fn object(world: &World, id: u32) -> &Object {
    world.map().objects().iter().find(|o| o.id == id).unwrap()
}

fn idle(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        tick(world, &BTreeMap::new());
    }
}

fn holding(world: &mut World, category: &str, item: &str) {
    world.set_gear(category, item);
    world.set_toolbar(Toolbar {
        gear: vec![category.to_owned()],
        items: Vec::new(),
        selected: 0,
    });
}

fn carrying(world: &mut World, items: &[&str]) {
    let mut inventory = Inventory::empty(8);

    for item in items {
        assert!(inventory.add(item, 10));
    }

    world.set_inventory(inventory);
}

/// One swing towards `aim`, and the rest of it.
fn strike(world: &mut World, id: PlayerId, aim: Vec2) {
    tick(world, &swing(id, aim));
    idle(world, 40);
}

/// Draws the bow towards `aim`, lets go and lets the arrow fly.
fn shoot(world: &mut World, id: PlayerId, aim: Vec2) {
    idle(world, 60);

    for _ in 0..31 {
        tick(world, &swing(id, aim));
    }

    idle(world, 20);
}

/// Opens the big chest a puzzle left.
fn claim(world: &mut World, id: PlayerId) {
    let (chest, at) = world
        .map()
        .objects()
        .iter()
        .find(|object| object.name == CHEST)
        .map(|chest| (chest.id, chest.position))
        .expect("no chest");

    world.place(id, at);
    assert!(world.use_object(id, chest));
}

fn pillar(id: u32, number: u32, position: Vec2) -> Object {
    Object {
        sprite: Some(format!("sprPushDownPillar{number}")),
        ..thing(id, "objPushDownPillar", position)
    }
}

fn frames(world: &World, count: u32) -> Vec<u8> {
    (0..count).map(|id| object(world, id).frame).collect()
}

#[test]
fn four_pillars_rise_only_once_all_are_down_in_the_wrong_order() {
    let pillars = (0..4).map(|i| pillar(i, i + 1, MIDDLE)).collect();
    let (mut world, id) = puzzle(pillars, MIDDLE);

    world.use_object(id, 0);
    world.use_object(id, 2);

    assert_eq!(
        world.puzzles()[0],
        1,
        "the wrong one neither counts nor resets"
    );
    assert_eq!(frames(&world, 4), [5, 0, 5, 0]);

    world.use_object(id, 1);
    world.use_object(id, 3);

    // 1, 3, 2, 4 counted only 1 and 2.
    assert_eq!(world.puzzles()[0], 0);
    assert_eq!(frames(&world, 4), [0; 4]);
    assert!(chests(&world, CHEST).is_empty());

    for number in 0..4 {
        world.use_object(id, number);
    }

    world.use_object(id, 0);

    assert_eq!(world.puzzles()[0], 4);
    assert_eq!(frames(&world, 4), [5; 4]);
    assert_eq!(chests(&world, CHEST), [MIDDLE + vec2(40.0, -40.0)]);
}

#[test]
fn the_runic_ring_pays_for_its_order_only() {
    let cells = [
        (1, 6),
        (10, 8),
        (10, 3),
        (8, 10),
        (6, 10),
        (1, 3),
        (10, 5),
        (1, 8),
        (5, 1),
        (3, 1),
        (3, 10),
        (8, 1),
    ];
    let at = |(column, row): (u8, u8)| {
        CORNER + vec2(column.into(), row.into()) * TILE + Vec2::splat(TILE * 0.5)
    };
    let pillars = (0..)
        .zip(cells)
        .map(|(id, cell)| thing(id, "objRunicPillar", at(cell)))
        .collect();
    let (mut world, id) = puzzle(pillars, MIDDLE);
    let press = |world: &mut World, number: u32| {
        world.place(id, at(cells[number as usize]));
        world.use_object(id, number);
    };

    for number in (0..12).rev() {
        press(&mut world, number);
    }

    // Only the first, pressed last, counted; then all rose.
    assert_eq!(world.puzzles()[4], 0);
    assert_eq!(frames(&world, 12), [0; 12]);

    for number in 0..12 {
        press(&mut world, number);
    }

    assert_eq!(world.puzzles()[4], 12);
    assert_eq!(chests(&world, CHEST), [MIDDLE]);
}

#[test]
fn overworld_lights_out_gives_a_chest_and_no_seal() {
    let lanterns = (0..3)
        .map(|i| {
            let at = MIDDLE + vec2(48.0 * i as f32 - 48.0, 0.0);

            thing(i, "objVolcanoPushDownPillar", at)
        })
        .collect();
    let (mut world, id) = puzzle(lanterns, MIDDLE);

    // Even with the tower's seal, which closes only the tower's lanterns.
    world.set_gear("Forager.SealEight", "Forager.firegalaxyseal");
    world.use_object(id, 1);

    assert_eq!(frames(&world, 3), [3; 3]);
    assert!((0..3).all(|i| object(&world, i).riddle.solved));
    assert_eq!(chests(&world, CHEST), [MIDDLE]);

    world.use_object(id, 1);

    assert_eq!(frames(&world, 3), [3; 3], "solved ones stay");
    assert_eq!(chests(&world, CHEST).len(), 1);
}

#[test]
fn every_brazier_counts_once_and_the_fourth_pays() {
    let braziers = (0..4)
        .map(|i| thing(i, BRAZIER, MIDDLE + vec2(16.0 * i as f32, 0.0)))
        .collect();
    let (mut world, id) = puzzle(braziers, MIDDLE);

    for brazier in [0, 1, 1, 2] {
        world.use_object(id, brazier);
    }

    assert_eq!(world.puzzles()[1], 3);
    assert!(chests(&world, CHEST).is_empty());

    world.place(id, MIDDLE + vec2(48.0, 0.0));
    world.use_object(id, 3);

    assert_eq!(world.puzzles()[1], 4);
    assert!((0..4).all(|i| object(&world, i).frame == 1));
    assert_eq!(chests(&world, CHEST), [MIDDLE]);
}

#[test]
fn the_bells_want_their_melody() {
    let places = [-20.0, 0.0, 20.0];
    // Listed out of order, so that the number comes from the place.
    let bells = [1, 2, 0]
        .iter()
        .enumerate()
        .map(|(id, &bell)| thing(id as u32, "objBell", MIDDLE + vec2(places[bell], 0.0)))
        .collect();
    let (mut world, id) = puzzle(bells, MIDDLE);
    let ring = |world: &mut World, number: u32| {
        let object = [2, 0, 1][number as usize - 1];

        world.use_object(id, object);
    };

    ring(&mut world, 3);
    ring(&mut world, 1);
    ring(&mut world, 3);
    assert_eq!(world.puzzles()[3], 0, "a wrong bell is not a first note");

    for number in [3, 1, 2, 3, 2, 2, 1, 2, 3, 2] {
        ring(&mut world, number);
    }

    assert_eq!(world.puzzles()[3], 10);
    assert!(chests(&world, CHEST).is_empty());

    ring(&mut world, 1);
    ring(&mut world, 2);

    assert_eq!(world.puzzles()[3], 12);
    assert_eq!(chests(&world, CHEST), [MIDDLE + vec2(0.0, 16.0)]);
}

#[test]
fn mushrooms_hit_in_rainbow_order_dissolve_into_a_chest() {
    let mushrooms = (0..6)
        .map(|frame| Object {
            frame,
            ..thing(
                frame.into(),
                MUSHROOM,
                MIDDLE + vec2(14.0 * f32::from(frame), 0.0),
            )
        })
        .collect();
    let (mut world, id) = puzzle(mushrooms, MIDDLE);

    holding(&mut world, "Forager.Pickaxe", "Forager.basicpickaxe");

    let hit = |world: &mut World, frame: u32| {
        let at = MIDDLE + vec2(14.0 * frame as f32, 0.0);

        world.place(id, at - vec2(16.0, 0.0));
        strike(world, id, at);
    };

    hit(&mut world, 0);
    hit(&mut world, 1);

    assert_eq!(world.puzzles()[2], 1, "yellow is not next");
    assert_eq!(world.map().objects().len(), 6);

    for frame in [4, 1, 5, 3, 2] {
        hit(&mut world, frame);
    }

    assert_eq!(world.puzzles()[2], 6);
    assert_eq!(chests(&world, CHEST), [MIDDLE + vec2(0.0, 32.0)]);
    assert_eq!(world.map().objects().len(), 1, "only the chest is left");
}

#[test]
fn the_eye_statue_wants_an_arrow_from_below() {
    let eye = Object {
        solid: true,
        ..thing(0, EYE, MIDDLE)
    };
    let (mut world, id) = puzzle(vec![eye], MIDDLE - vec2(60.0, 0.0));

    holding(&mut world, "Forager.Bow", "Forager.slimebow");
    carrying(&mut world, &["Forager.arrow"]);
    shoot(&mut world, id, MIDDLE);

    assert!(!object(&world, 0).riddle.solved, "from the side");

    let below = MIDDLE + vec2(0.0, 60.0);

    world.place(id, below);
    shoot(&mut world, id, MIDDLE);

    assert!(object(&world, 0).riddle.solved);
    assert_eq!(chests(&world, CHEST), [MIDDLE + vec2(0.0, 32.0)]);

    shoot(&mut world, id, MIDDLE);

    assert_eq!(chests(&world, CHEST).len(), 1);
}

#[test]
fn the_monolith_answers_a_sword_at_night_only() {
    let (mut world, id) = puzzle(vec![thing(0, MONOLITH, MIDDLE)], MIDDLE - vec2(16.0, 0.0));

    holding(&mut world, "Forager.Sword", "Forager.goldensword");
    strike(&mut world, id, MIDDLE);

    assert!(!object(&world, 0).riddle.solved, "in daylight");

    world.set_clock(Clock::new(3, 0).unwrap());
    holding(&mut world, "Forager.Pickaxe", "Forager.basicpickaxe");
    strike(&mut world, id, MIDDLE);

    assert!(!object(&world, 0).riddle.solved, "no sword");

    holding(&mut world, "Forager.Sword", "Forager.goldensword");
    strike(&mut world, id, MIDDLE);

    assert!(object(&world, 0).riddle.solved);
    assert_eq!(chests(&world, CHEST), [MIDDLE - vec2(0.0, 64.0)]);
}

#[test]
fn night_starts_halfway_into_dusk_and_ends_halfway_into_dawn() {
    let night = |state, timer| Clock::new(state, timer).unwrap().is_night();

    assert!(!night(2, 1800) && night(2, 1801));
    assert!(night(3, 0) && night(0, 1800) && !night(0, 1801));
    assert!(!night(1, 0));
    assert!(Clock::new(4, 0).is_none());

    let mut world = World::new(crate::Map::open(vec2(100.0, 100.0)));

    world.set_clock(Clock::new(3, 7199).unwrap());
    world.step(&BTreeMap::new());

    assert_eq!(world.clock(), Clock::new(0, 0).unwrap().with_run(1, false));
}

#[test]
fn the_statue_wakes_for_the_cinderbloom_only() {
    let (mut world, id) = puzzle(vec![thing(0, STATUE, MIDDLE)], MIDDLE);

    carrying(&mut world, &["Forager.stone", "Forager.cinderbloom"]);

    assert!(!world.offer(id, 0, "Forager.paper"), "none held");

    world.place(id, MIDDLE + vec2(60.0, 0.0));
    assert!(!world.offer(id, 0, "Forager.stone"), "out of reach");
    assert_eq!(world.stock("Forager.stone"), 10);

    world.place(id, MIDDLE);
    assert!(world.offer(id, 0, "Forager.stone"));
    assert!(!world.offer(id, 0, "Forager.cinderbloom"), "already filled");
    assert!(!object(&world, 0).riddle.solved);
    assert_eq!(world.stock("Forager.stone"), 9);

    world.use_object(id, 0);

    assert_eq!(object(&world, 0).riddle.socket, None);
    assert_eq!(world.stock("Forager.stone"), 10);
    assert!(world.offer(id, 0, "Forager.cinderbloom"));
    assert!(object(&world, 0).riddle.solved);
    assert_eq!(object(&world, 0).frame, 1);
    assert_eq!(chests(&world, CHEST), [MIDDLE + vec2(0.0, 32.0)]);

    world.use_object(id, 0);

    assert_eq!(world.stock("Forager.cinderbloom"), 9, "the flower stays");
}

#[test]
fn gem_pillars_pay_once_each_holds_its_gem() {
    let gems = [
        "Forager.ruby",
        "Forager.emerald",
        "Forager.topaz",
        "Forager.amethyst",
    ];
    let pillars = (0..4)
        .map(|frame| Object {
            frame,
            ..thing(
                frame.into(),
                SOCKET,
                MIDDLE + vec2(16.0 * f32::from(frame), 0.0),
            )
        })
        .collect();
    let (mut world, id) = puzzle(pillars, MIDDLE + vec2(24.0, 0.0));

    carrying(&mut world, &gems);
    assert!(world.offer(id, 0, gems[1]));
    assert!(!object(&world, 0).riddle.solved);

    world.use_object(id, 0);

    for (pillar, gem) in (0..).zip(gems) {
        assert!(chests(&world, CHEST).is_empty());
        assert!(world.offer(id, pillar, gem));
    }

    assert_eq!(chests(&world, CHEST), [MIDDLE]);
    assert_eq!(
        frames(&world, 4),
        [0, 1, 2, 3],
        "the frame says what is wanted"
    );
}

/// A room holding `objects`, entered by the player.
fn indoors(objects: Vec<Object>) -> (World, PlayerId) {
    let door = Object {
        door: Some(Door::Into(0)),
        ..thing(100, "objSpaceTower", PLAYER_AT)
    };
    let (mut world, id) = puzzle(vec![door], PLAYER_AT);
    let room = Room {
        zones: Vec::new(),
        instances: BTreeMap::new(),
        large: BTreeSet::new(),
        area: Area {
            min: ROOM_AT,
            max: ROOM_AT + Vec2::splat(800.0),
        },
        entry: ROOM_AT + vec2(688.0, 464.0),
        layers: Vec::new(),
        decor: Vec::new(),
    };

    world.map_mut().add_room(room, objects);
    world.use_object(id, 100);

    (world, id)
}

/// The desert tower's receptors, from id 0, and cubes at these places.
fn desert(cubes: &[(f32, f32)]) -> (World, PlayerId) {
    let receptors = (0..25).map(|i| {
        let at = vec2(288.0 + 64.0 * (i % 5) as f32, 336.0 + 64.0 * (i / 5) as f32);

        thing(i, RECEPTOR, ROOM_AT + at)
    });
    let cubes = (25..).zip(cubes).map(|(id, &(x, y))| Object {
        extent: Area {
            min: vec2(-8.0, -9.0),
            max: vec2(8.0, 5.0),
        },
        ..thing(id, CUBE, ROOM_AT + vec2(x, y))
    });
    let receptors = receptors.map(|receptor| Object {
        extent: Area {
            min: vec2(-13.0, -13.0),
            max: vec2(13.0, 15.0),
        },
        ..receptor
    });

    indoors(receptors.chain(cubes).collect())
}

const SOLUTION: [(f32, f32); 4] = [
    (320.0, 336.0),
    (384.0, 400.0),
    (416.0, 432.0),
    (384.0, 528.0),
];

#[test]
fn four_cubes_light_the_seven_receptors_of_the_desert_tower() {
    let (mut world, id) = desert(&SOLUTION);

    idle(&mut world, 1);

    assert!((0..25).all(|i| object(&world, i).riddle.solved));
    assert_eq!(chests(&world, CHEST).len(), 1);
    assert_eq!(chests(&world, CHEST_SMALL).len(), 4);

    idle(&mut world, 5);

    assert_eq!(chests(&world, CHEST).len(), 1, "once");
    claim(&mut world, id);
    assert!(world.owns("Forager.SealFive"));
}

#[test]
fn a_receptor_too_many_keeps_the_desert_tower_shut() {
    let mut cubes = SOLUTION.to_vec();

    cubes.push((520.0, 592.0));

    let (mut world, _) = desert(&cubes);

    idle(&mut world, 1);

    assert_eq!(object(&world, 0).frame, 8, "the required are lit");
    assert!(!world.owns("Forager.SealFive"));
    assert!(chests(&world, CHEST).is_empty());
}

#[test]
fn a_cube_flies_from_a_blow_and_comes_a_little_when_pulled() {
    let (mut world, id) = desert(&[(320.0, 336.0)]);
    let start = object(&world, 25).position;

    world.place(id, start - vec2(20.0, 0.0));
    holding(&mut world, "Forager.Pickaxe", "Forager.basicpickaxe");
    strike(&mut world, id, start);

    let pushed = object(&world, 25).position;

    // Whole pixels for every tick of a speed that wears off: 38 and a little.
    assert!((37.0..41.0).contains(&(pushed.x - start.x)), "{pushed}");
    assert_eq!(pushed.y, start.y);

    world.place(id, pushed - vec2(22.0, 0.0));
    world.use_object(id, 25);
    idle(&mut world, 30);

    let pulled = object(&world, 25).position;

    assert!((10.0..15.0).contains(&(pushed.x - pulled.x)), "{pulled}");
}

#[test]
fn a_cube_stops_at_what_is_solid() {
    let (mut world, id) = desert(&[(320.0, 336.0)]);
    let start = object(&world, 25).position;
    let mut wall = thing(50, "parSolid", start + vec2(20.0, 0.0));

    wall.solid = true;

    // An empty area adds the wall without making a second room of the place.
    let nowhere = Room {
        area: Area::default(),
        ..world.map().rooms()[0].clone()
    };

    world.map_mut().add_room(nowhere, vec![wall]);
    world.place(id, start - vec2(20.0, 0.0));
    holding(&mut world, "Forager.Pickaxe", "Forager.basicpickaxe");
    strike(&mut world, id, start);

    assert!(object(&world, 25).position.x <= start.x + 7.0);
}

#[test]
fn the_single_receptor_pays_a_second_after_the_thunderbound_come_near() {
    let (mut world, id) = puzzle(vec![thing(0, RECEPTOR, MIDDLE)], MIDDLE - vec2(100.0, 0.0));

    world.grant(buff::THUNDERBOUND, 300);
    idle(&mut world, 90);

    assert_eq!(object(&world, 0).frame, 0, "too far");

    world.place(id, MIDDLE - vec2(30.0, 0.0));
    idle(&mut world, 60);

    assert_eq!(object(&world, 0).frame, 8);
    assert!(!object(&world, 0).riddle.solved);

    idle(&mut world, 1);

    assert!(object(&world, 0).riddle.solved);
    assert_eq!(chests(&world, CHEST_SMALL).len(), 4);

    idle(&mut world, 90);

    assert_eq!(chests(&world, CHEST_SMALL).len(), 4);
}

#[test]
fn a_thunder_beam_charges_a_receptor() {
    let receptor = Object {
        solid: true,
        ..thing(0, RECEPTOR, MIDDLE)
    };
    let (mut world, id) = puzzle(vec![receptor], MIDDLE - vec2(60.0, 0.0));

    holding(&mut world, "Forager.ThunderRod", "Forager.thunderrod");
    idle(&mut world, 200);

    for _ in 0..2 {
        tick(&mut world, &swing(id, MIDDLE));
    }

    idle(&mut world, 60);

    assert!(object(&world, 0).riddle.solved);
}

#[test]
fn a_frozen_chest_takes_two_fires_of_the_demon_pickaxe() {
    let (mut world, id) = puzzle(
        vec![thing(0, "objFrozenChest", MIDDLE)],
        MIDDLE - vec2(16.0, 0.0),
    );

    holding(&mut world, "Forager.Pickaxe", "Forager.goldenpickaxe");
    strike(&mut world, id, MIDDLE);

    assert_eq!(object(&world, 0).riddle.burn, 0);

    holding(&mut world, "Forager.Pickaxe", "Forager.demonpickaxe");
    strike(&mut world, id, MIDDLE);
    idle(&mut world, 400);

    let left = ICE - object(&world, 0).riddle.thawed;

    assert!((70.0..90.0).contains(&left), "{left}");
    assert_eq!(object(&world, 0).riddle.burn, 0);

    strike(&mut world, id, MIDDLE);
    idle(&mut world, 300);

    assert_eq!(chests(&world, CHEST), [MIDDLE]);
    assert!(chests(&world, "objFrozenChest").is_empty());
}

#[test]
fn a_demon_bow_arrow_lights_a_frozen_chest() {
    let chest = Object {
        solid: true,
        ..thing(0, "objFrozenChest", MIDDLE)
    };
    let (mut world, id) = puzzle(vec![chest], MIDDLE - vec2(60.0, 0.0));

    carrying(&mut world, &["Forager.arrow"]);
    holding(&mut world, "Forager.Bow", "Forager.slimebow");
    shoot(&mut world, id, MIDDLE);

    assert_eq!(object(&world, 0).riddle.burn, 0);

    holding(&mut world, "Forager.Bow", "Forager.demonbow");
    shoot(&mut world, id, MIDDLE);

    assert!(object(&world, 0).riddle.burn > 0);
}

#[test]
fn the_obliterator_thaws_at_once_and_knocks_items_out() {
    let frozen = thing(0, "objFrozenChest", MIDDLE);
    let statue = thing(1, STATUE, MIDDLE + vec2(0.0, 8.0));
    let (mut world, id) = puzzle(vec![frozen, statue], MIDDLE - vec2(16.0, 0.0));

    carrying(&mut world, &["Forager.stone"]);
    assert!(world.offer(id, 1, "Forager.stone"));
    holding(&mut world, "Forager.Obliterator", "Forager.Obliterator");
    strike(&mut world, id, MIDDLE);

    assert_eq!(chests(&world, CHEST), [MIDDLE]);
    // The statue drops what it held and is gone with it.
    assert!(chests(&world, STATUE).is_empty());
    assert_eq!(super::gathering::owned(&world, "Forager.stone"), 10);
}

#[test]
fn the_last_hidden_dig_spot_pays() {
    let spot = |id, x| Object {
        hidden: true,
        ..thing(id, crate::DIG_SPOT, MIDDLE + vec2(x, 8.0))
    };
    let (mut world, id) = puzzle(vec![spot(0, 8.0), spot(1, 24.0)], MIDDLE);

    holding(&mut world, "Forager.Shovel", "Forager.basicshovel");
    strike(&mut world, id, MIDDLE + vec2(8.0, 8.0));

    assert!(chests(&world, CHEST).is_empty());

    strike(&mut world, id, MIDDLE + vec2(24.0, 8.0));

    assert_eq!(chests(&world, CHEST), [MIDDLE + vec2(48.0, -62.0)]);
}

#[test]
fn chests_are_opened_by_hand_within_reach() {
    // Only this picture of a big chest opens without a key.
    let big = Object {
        sprite: Some("sprTreasureChestBLue".to_owned()),
        ..thing(0, CHEST, MIDDLE)
    };
    let small = thing(1, CHEST_SMALL, MIDDLE);
    let skull = Object {
        sprite: Some("sprTreasureChestSkull".to_owned()),
        ..thing(2, CHEST_SMALL, MIDDLE)
    };
    let (mut world, id) = puzzle(vec![big, small, skull], MIDDLE + vec2(60.0, 0.0));
    let found = |world: &World, item: &str| super::gathering::lying(world, item);

    assert!(!world.use_object(id, 0));
    assert_eq!(world.map().objects().len(), 3);

    world.place(id, MIDDLE);
    assert!(world.use_object(id, 1));
    // Five to ten coins for the one land.
    assert!((5..=10).contains(&found(&world, COIN)));

    assert!(world.use_object(id, 2));
    assert_eq!(found(&world, ORB), 1);

    assert!(world.use_object(id, 0));

    let cosmetic = world.gear().any(|(_, item)| item != NOTHING);

    assert_ne!(cosmetic, found(&world, ORB) == 2, "gear or an orb");
    assert!(world.map().objects().is_empty());
    assert!(
        world
            .take_changes()
            .iter()
            .any(|change| matches!(change, Change::Removed(0)))
    );
}

#[test]
fn a_lantern_turns_its_neighbours_and_darkness_earns_the_tower_seal() {
    // A row of three: the middle one reaches both ends.
    let lanterns = (0..3)
        .map(|i| {
            let at = ROOM_AT + vec2(672.0 + 16.0 * i as f32, 464.0);

            thing(i, "objVolcanoPushDownPillar", at)
        })
        .collect();
    let (mut world, id) = indoors(lanterns);

    world.use_object(id, 1);

    assert_eq!(frames(&world, 3), [3; 3]);
    assert_eq!(chests(&world, CHEST).len(), 1);
    assert_eq!(chests(&world, CHEST_SMALL).len(), 4);
    assert!(!world.owns("Forager.SealEight"), "the seal is in the chest");
    claim(&mut world, id);
    assert!(world.owns("Forager.SealEight"));
}

#[test]
fn terminals_solve_at_the_code_read_left_to_right() {
    // Listed right to left, so that order of placement cannot pass for position.
    let terminals = (0..5)
        .map(|i| {
            let at = ROOM_AT + vec2(708.0 - 8.0 * i as f32, 464.0);

            thing(i, "objComputerTerminal", at)
        })
        .collect();
    let (mut world, id) = indoors(terminals);
    let code = [4, 2, 3, 1, 3];

    for (terminal, presses) in (0..5).rev().zip(code) {
        assert!(chests(&world, CHEST).is_empty());

        for _ in 0..presses {
            world.use_object(id, terminal);
        }
    }

    claim(&mut world, id);
    assert!(world.owns("Forager.SealSeven"));
    world.place(id, PLAYER_AT);
    world.use_object(id, 1);
    assert!(chests(&world, CHEST).is_empty(), "a seal is earned once");
}

#[test]
fn tower_sockets_take_anything_and_open_for_the_offerings() {
    let items = [
        "Forager.bottledwater",
        "Forager.key",
        "Forager.paper",
        "Forager.fish",
    ];
    // Left, up, right and down of the room's middle, as the tower has them.
    let places = [
        (288.0, 384.0),
        (368.0, 312.0),
        (448.0, 384.0),
        (368.0, 456.0),
    ];
    let at = |place: (f32, f32)| ROOM_AT + vec2(place.0, place.1);
    let sockets = (0..)
        .zip(places)
        .map(|(id, place)| thing(id, SOCKET, at(place)))
        .collect();
    let (mut world, id) = indoors(sockets);

    carrying(&mut world, &items);
    world.place(id, at(places[0]));

    assert!(world.offer(id, 0, items[1]));
    assert_eq!(world.sockets()[0], items[1]);
    assert_eq!(object(&world, 0).frame, 2);

    world.use_object(id, 0);

    assert_eq!(world.sockets()[0], NOTHING);
    assert_eq!(object(&world, 0).frame, 0);
    assert_eq!(world.stock(items[1]), 10);

    for ((socket, place), item) in (0..).zip(places).zip(items) {
        world.place(id, at(place));
        assert!(world.offer(id, socket, item));
    }

    claim(&mut world, id);
    assert!(world.owns("Forager.SealSix"));
}
