use std::collections::{BTreeMap, BTreeSet};

use crate::{
    Area, COIN, Change, Character, Command, Door, Inventory, Job, Kind, MAP_TILES, Map, Object,
    PlayerId, REACH, Room, TICK, Tile, Upkeep, Vec2, World, damage, vec2,
};

pub(crate) const PLAYER_AT: Vec2 = vec2(100.0, 100.0);
/// Just east of the player.
pub(crate) const TREE_AT: Vec2 = vec2(116.0, 100.0);
const SLOTS: usize = 2;
/// Two swings of a basic pickaxe.
const TREE_HEALTH: f32 = 2.0;
/// Longer than any swing.
const SWING_SECONDS: f32 = 0.45;
pub(crate) const BODY: Area = Area {
    min: vec2(-4.0, -3.0),
    max: vec2(4.0, 3.0),
};

pub(crate) fn tree(id: u32, position: Vec2) -> Object {
    Object {
        silhouette: None,
        id,
        name: "objTree".to_owned(),
        sprite: None,
        frame: 0,
        position,
        health: TREE_HEALTH,
        kind: Kind::Resource,
        extent: Area {
            min: vec2(-5.0, -5.0),
            max: vec2(5.0, 5.0),
        },
        solid: true,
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

pub(crate) fn world(objects: Vec<Object>) -> (World, PlayerId) {
    let tiles = vec![
        Tile {
            ground: 1,
            detail: 0
        };
        MAP_TILES * MAP_TILES
    ];
    let mut world = World::new(Map::overworld(tiles, &[], objects).unwrap());

    world.set_body(BODY);
    world.set_inventory(Inventory::empty(SLOTS));

    let id = world.join(PLAYER_AT);

    (world, id)
}

pub(crate) fn swing(id: PlayerId, aim: Vec2) -> BTreeMap<PlayerId, Command> {
    BTreeMap::from([(
        id,
        Command {
            direction: Vec2::ZERO,
            swing: Some(aim),
            pointer: None,
        },
    )])
}

/// One tick as the server runs it.
pub(crate) fn tick(world: &mut World, commands: &BTreeMap<PlayerId, Command>) {
    world.step(commands);
    world.gather(commands);
}

/// Points at every drop until it has landed and been gathered.
pub(crate) fn gather_all(world: &mut World, id: PlayerId) {
    // Landing takes a second.
    for _ in 0..=60 {
        tick(world, &BTreeMap::new());
    }

    let places: Vec<Vec2> = world.drops().iter().map(|drop| drop.position).collect();

    for place in places {
        let pointing = Command {
            pointer: Some(place),
            ..Command::default()
        };

        tick(world, &BTreeMap::from([(id, pointing)]));
    }
}

/// How many of an item lie on the ground.
pub(crate) fn lying(world: &World, item: &str) -> u32 {
    world
        .drops()
        .iter()
        .filter(|drop| drop.item == item)
        .map(|drop| drop.count)
        .sum()
}

/// How many of an item lie on the ground or were picked up already.
pub(crate) fn owned(world: &World, item: &str) -> u32 {
    lying(world, item) + world.stock(item)
}

/// Long enough for one more swing.
fn wait(world: &mut World) {
    for _ in 0..=(SWING_SECONDS / TICK) as usize {
        tick(world, &BTreeMap::new());
    }
}

#[test]
fn a_tree_falls_after_enough_swings_and_its_wood_is_picked_up() {
    let (mut world, id) = world(vec![tree(0, TREE_AT)]);

    tick(&mut world, &swing(id, TREE_AT));
    assert_eq!(world.take_changes(), [Change::Struck(0)]);

    wait(&mut world);
    tick(&mut world, &swing(id, TREE_AT));

    assert!(world.map().objects().is_empty());
    assert!((2..=3).contains(&lying(&world, "Forager.wood")));

    gather_all(&mut world, id);

    assert!(world.drops().is_empty());

    assert!((2..=3).contains(&world.stock("Forager.wood")));
}

#[test]
fn holding_the_button_does_not_swing_faster() {
    let (mut world, id) = world(vec![tree(0, TREE_AT)]);

    tick(&mut world, &swing(id, TREE_AT));
    tick(&mut world, &swing(id, TREE_AT));

    assert_eq!(world.map().objects()[0].health, TREE_HEALTH - 1.0);
}

#[test]
fn nothing_out_of_reach_or_away_from_the_aim_is_hit() {
    let far = PLAYER_AT + vec2(REACH + 40.0, 0.0);
    let (mut world, id) = world(vec![tree(0, far), tree(1, TREE_AT)]);

    // Aimed at the far tree, and then far from the near one.
    tick(&mut world, &swing(id, far));
    wait(&mut world);
    tick(&mut world, &swing(id, PLAYER_AT - vec2(40.0, 0.0)));

    assert!(world.take_changes().is_empty());
}

#[test]
fn a_solid_wall_stops_a_player() {
    // Too tall to slip round.
    let wall = Object {
        extent: Area {
            min: vec2(-5.0, -40.0),
            max: vec2(5.0, 40.0),
        },
        ..tree(0, TREE_AT)
    };
    let (mut world, id) = world(vec![wall]);
    let right = BTreeMap::from([(
        id,
        Command {
            direction: Vec2::X,
            swing: None,
            pointer: None,
        },
    )]);

    for _ in 0..60 {
        world.step(&right);
    }

    let player = world.player(id).unwrap().position;

    assert!(player.x + BODY.max.x <= world.map().objects()[0].area().min.x);
    assert!(player.x > PLAYER_AT.x);
}

#[test]
fn a_full_inventory_leaves_the_item_and_changes_nothing() {
    let (mut world, _) = world(Vec::new());
    let mut full = Inventory::empty(1);

    assert!(full.add("Forager.stone", 1));
    world.set_inventory(full.clone());
    world.drop_item("Forager.wood".to_owned(), 1, PLAYER_AT);
    tick(&mut world, &BTreeMap::new());

    assert_eq!(world.inventory(), &full);
    assert_eq!(world.drops().len(), 1);
}

#[test]
fn items_stack_and_coins_take_no_slot() {
    let mut inventory = Inventory::empty(1);

    assert!(inventory.add("Forager.wood", 2));
    assert!(inventory.add("Forager.wood", 3));
    assert!(inventory.add(COIN, 4));
    assert!(!inventory.add("Forager.stone", 1));

    assert_eq!(inventory.slots, [Some(("Forager.wood".to_owned(), 5))]);
    assert_eq!(inventory.coins, 4.0);
}

#[test]
fn a_mirror_follows_the_world_it_copies() {
    let (mut owner, id) = world(vec![tree(0, TREE_AT)]);
    let (mut mirror, _) = world(vec![tree(0, TREE_AT)]);

    tick(&mut owner, &swing(id, TREE_AT));
    wait(&mut owner);
    tick(&mut owner, &swing(id, TREE_AT));

    for change in owner.take_changes() {
        mirror.apply(change);
    }

    assert!(mirror.map().objects().is_empty());
    assert_eq!(mirror.drops(), owner.drops());
    assert_eq!(mirror.inventory(), owner.inventory());
}

#[test]
fn a_swing_is_seen_until_it_is_over() {
    let (mut world, id) = world(Vec::new());

    tick(&mut world, &swing(id, PLAYER_AT - vec2(10.0, 0.0)));

    let player = world.player(id).unwrap();

    assert!(player.swing.started && player.facing_left);
    wait(&mut world);
    assert_eq!(world.player(id).unwrap().swing.left, 0.0);
}

fn furnace(id: u32) -> Object {
    Object {
        name: "objFurnace".to_owned(),
        kind: Kind::Other,
        job: Some(Job::default()),
        structure: Some(1),
        ..tree(id, TREE_AT)
    }
}

fn vault(id: u32, item: &str, count: u32) -> Object {
    Object {
        name: "objVault".to_owned(),
        kind: Kind::Other,
        storage: vec![Some((item.to_owned(), count)), None],
        locks: Vec::new(),
        ..tree(id, vec2(400.0, 400.0))
    }
}

#[test]
fn an_order_takes_ingredients_and_delivers_to_the_vault() {
    let (mut world, id) = world(vec![
        furnace(0),
        vault(1, "Forager.goldore", 5),
        vault(2, "Forager.goldingot", 1),
    ]);
    let mut inventory = Inventory::empty(SLOTS);

    assert!(inventory.add("Forager.coal", 2));
    assert!(inventory.add("Forager.goldore", 1));
    world.set_inventory(inventory);

    world.set_character(Character {
        // Brings what a station makes to the players.
        skills: [11].into(),
        ..Character::default()
    });
    assert!(world.order(id, 0, "Forager.goldingot", Some(2)));
    assert_eq!(world.stock("Forager.goldore"), 2);
    assert_eq!(world.stock("Forager.coal"), 0);

    // A gold ingot takes six seconds.
    for _ in 0..(2.0 * 7.0 / TICK) as usize {
        tick(&mut world, &BTreeMap::new());
    }

    assert_eq!(world.stock("Forager.goldingot"), 3);
    assert_eq!(world.map().objects()[2].storage[0].as_ref().unwrap().1, 3);
    assert_eq!(world.map().objects()[0].job.as_ref().unwrap().remaining, 0);
}

#[test]
fn an_order_that_cannot_be_filled_changes_nothing() {
    let far = Object {
        position: vec2(600.0, 600.0),
        ..furnace(1)
    };
    let (mut world, id) = world(vec![furnace(0), far]);
    let mut inventory = Inventory::empty(SLOTS);

    assert!(inventory.add("Forager.wood", 5));
    world.set_inventory(inventory.clone());

    for (station, item, amount) in [
        (0, "Forager.coal", Some(0)),
        (0, "Forager.brick", Some(1)),
        (0, "Forager.key", Some(1)),
        (1, "Forager.coal", Some(1)),
        (9, "Forager.coal", Some(1)),
    ] {
        assert!(!world.order(id, station, item, amount), "{station} {item}");
    }

    assert_eq!(world.inventory(), &inventory);
    assert!(world.take_changes().is_empty());
}

#[test]
fn a_new_order_cancels_the_running_one_and_returns_its_ingredients() {
    let (mut world, id) = world(vec![furnace(0)]);
    let mut inventory = Inventory::empty(SLOTS);

    assert!(inventory.add("Forager.wood", 10));
    assert!(inventory.add("Forager.stone", 10));
    world.set_inventory(inventory);

    // More than can be paid is cut to what can.
    assert!(world.order(id, 0, "Forager.coal", Some(99)));
    assert_eq!(world.map().objects()[0].job.as_ref().unwrap().remaining, 5);
    assert_eq!(world.stock("Forager.wood"), 0);

    // Brick needs coal, which there is none of: the order only cancels.
    assert!(!world.order(id, 0, "Forager.brick", Some(1)));

    let job = world.map().objects()[0].job.as_ref().unwrap();

    assert_eq!((job.item.as_str(), job.remaining), (".", 0));
    assert_eq!(lying(&world, "Forager.wood"), 10);
}

#[test]
fn an_endless_order_starts_over_while_the_stock_lasts() {
    let (mut world, id) = world(vec![furnace(0)]);
    let mut inventory = Inventory::empty(SLOTS);

    assert!(inventory.add("Forager.wood", 4));
    world.set_inventory(inventory);
    assert!(world.order(id, 0, "Forager.coal", None));

    for _ in 0..(11.0 / TICK) as usize {
        tick(&mut world, &BTreeMap::new());
    }

    let job = world.map().objects()[0].job.as_ref().unwrap();

    assert_eq!((job.item.as_str(), job.remaining), ("Forager.coal", 0));
    assert_eq!(owned(&world, "Forager.coal"), 2);

    // More wood starts it again by itself.
    let mut inventory = Inventory::empty(SLOTS);

    assert!(inventory.add("Forager.wood", 2));
    world.set_inventory(inventory);

    for _ in 0..20 {
        tick(&mut world, &BTreeMap::new());
    }

    assert_eq!(world.map().objects()[0].job.as_ref().unwrap().remaining, 1);
    assert_eq!(world.stock("Forager.wood"), 0);
}

#[test]
fn a_door_leads_in_and_back_to_where_one_stood() {
    let door = |id, position, leads| Object {
        kind: Kind::Other,
        solid: false,
        door: Some(leads),
        ..tree(id, position)
    };
    let (mut world, id) = world(vec![door(0, TREE_AT, Door::Into(0))]);
    let inside = Area {
        min: vec2(2000.0, 0.0),
        max: vec2(2400.0, 400.0),
    };
    let entry = vec2(2100.0, 100.0);
    let room = Room {
        zones: Vec::new(),
        instances: BTreeMap::new(),
        large: Default::default(),
        area: inside,
        entry,
        layers: Vec::new(),
        decor: Vec::new(),
    };

    world
        .map_mut()
        .add_room(room, vec![door(1, entry + vec2(10.0, 0.0), Door::Out)]);

    assert!(!world.use_object(id, 1), "the way out is far away");
    assert!(world.use_object(id, 0));
    assert_eq!(world.player(id).unwrap().position, entry);
    assert_eq!(world.position_outside(id), Some(PLAYER_AT));
    assert!(world.map().walkable(entry));

    assert!(world.use_object(id, 1));
    assert_eq!(world.player(id).unwrap().position, PLAYER_AT);
}

#[test]
fn damage_adds_the_pickaxe_wrath_and_strength() {
    let strong = Character {
        wrath: 2.0,
        skills: [52].into(),
        ..Character::default()
    };

    assert_eq!(damage("Forager.goldenpickaxe", &Character::default()), 2.0);
    assert_eq!(damage("Forager.goldenpickaxe", &strong), 5.0);
    assert_eq!(damage("Forager.unknown", &Character::default()), 1.0);
}

/// Breaks a rock showing `frame` with the learned skills and returns what lies there.
fn broken_rock(frame: u8, skills: &[u16], seed: u64) -> Vec<(String, u32)> {
    let rock = Object {
        name: "objRock".to_owned(),
        frame,
        health: 1.0,
        ..tree(0, TREE_AT)
    };
    let (mut world, id) = world(vec![rock]);

    world.reseed(seed);
    world.set_inventory(Inventory::empty(0));
    world.set_character(Character {
        skills: skills.iter().copied().collect(),
        lands: 3,
        ..Character::default()
    });
    tick(&mut world, &swing(id, TREE_AT));

    let mut found = BTreeMap::new();

    for drop in world.drops() {
        *found.entry(drop.item.clone()).or_insert(0) += drop.count;
    }

    found.into_iter().collect()
}

#[test]
fn a_rock_gives_the_ore_it_shows_within_the_range_and_more_with_skills() {
    let amounts = |frame, skills: &[u16], item: &str| {
        let wanted = format!("Forager.{item}");
        let seen: BTreeSet<u32> = (0..200)
            .flat_map(|seed| broken_rock(frame, skills, seed))
            .filter(|(found, _)| *found == wanted)
            .map(|(_, count)| count)
            .collect();

        seen.into_iter().collect::<Vec<_>>()
    };

    assert_eq!(amounts(2, &[], "ironore"), [2, 3, 4]);
    assert_eq!(amounts(7, &[], "coal"), [2, 3, 4]);
    assert_eq!(amounts(5, &[38, 39], "goldore"), [3, 4, 5]);
    assert_eq!(amounts(5, &[38, 39], "coal"), [2, 3, 4]);
}

#[test]
fn a_gem_turns_up_now_and_then_and_more_often_for_a_prospector() {
    let gems = |skills: &[u16]| {
        (0..400)
            .filter(|&seed| {
                broken_rock(0, skills, seed)
                    .iter()
                    .any(|(item, _)| item != "Forager.stone")
            })
            .count()
    };
    let (plain, prospecting) = (gems(&[]), gems(&[43]));

    assert!((5..40).contains(&plain), "5 % of 400 is 20, got {plain}");
    assert!(
        (35..90).contains(&prospecting),
        "15 % of 400 is 60, got {prospecting}"
    );
}

#[test]
fn smelting_skills_make_a_furnace_faster() {
    for (skills, done) in [(&[][..], 20.0), (&[9], 25.0), (&[9, 14], 30.0)] {
        let (mut world, id) = world(vec![furnace(0)]);
        let mut inventory = Inventory::empty(SLOTS);

        assert!(inventory.add("Forager.wood", 2));
        world.set_inventory(inventory);
        world.set_character(Character {
            skills: skills.iter().copied().collect(),
            ..Character::default()
        });
        assert!(world.order(id, 0, "Forager.coal", Some(1)));

        // Work is done once in twenty ticks.
        for _ in 0..20 {
            tick(&mut world, &BTreeMap::new());
        }

        assert_eq!(
            world.map().objects()[0].job.as_ref().unwrap().progress,
            done
        );
    }
}
