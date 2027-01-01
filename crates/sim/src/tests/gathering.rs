use std::collections::BTreeMap;

use crate::{
    Area, COIN, Change, Character, Command, DIG_SPOT, Door, Inventory, Job, Kind, MAP_TILES, Map,
    NOTHING, Object, PlayerId, REACH, Room, TICK, Tile, Vec2, World, damage, vec2,
};

const PLAYER_AT: Vec2 = vec2(100.0, 100.0);
/// Just east of the player.
const TREE_AT: Vec2 = vec2(116.0, 100.0);
const SLOTS: usize = 2;
/// Two swings of a basic pickaxe.
const TREE_HEALTH: f32 = 2.0;
/// Longer than any swing.
const SWING_SECONDS: f32 = 0.45;
const BODY: Area = Area {
    min: vec2(-4.0, -3.0),
    max: vec2(4.0, 3.0),
};

fn tree(id: u32, position: Vec2) -> Object {
    Object {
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
        door: None,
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
    let mut world = World::new(Map::overworld(tiles, &[], objects).unwrap());

    world.set_body(BODY);
    world.set_inventory(Inventory::empty(SLOTS));

    let id = world.join(PLAYER_AT);

    (world, id)
}

fn swing(id: PlayerId, aim: Vec2) -> BTreeMap<PlayerId, Command> {
    BTreeMap::from([(
        id,
        Command {
            direction: Vec2::ZERO,
            swing: Some(aim),
        },
    )])
}

/// One tick as the server runs it.
fn tick(world: &mut World, commands: &BTreeMap<PlayerId, Command>) {
    world.step(commands);
    world.gather(commands);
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
    assert!(world.drops().is_empty());
    assert_eq!(
        world.inventory().slots[0],
        Some(("Forager.wood".to_owned(), 2))
    );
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
fn a_solid_tree_stops_a_player() {
    let (mut world, id) = world(vec![tree(0, TREE_AT)]);
    let right = BTreeMap::from([(
        id,
        Command {
            direction: Vec2::X,
            swing: None,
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
        ..tree(id, TREE_AT)
    }
}

fn vault(id: u32, item: &str, count: u32) -> Object {
    Object {
        name: "objVault".to_owned(),
        kind: Kind::Other,
        storage: vec![Some((item.to_owned(), count)), None],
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

    assert!(world.order(id, 0, "Forager.goldingot", 2));
    assert_eq!(world.stock("Forager.goldore"), 2);
    assert_eq!(world.stock("Forager.coal"), 0);

    // A gold ingot takes six seconds.
    for _ in 0..(2.0 * 6.0 / TICK) as usize + 4 {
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
        (0, "Forager.coal", 3),
        (0, "Forager.coal", 0),
        (0, "Forager.coal", u32::MAX),
        (0, "Forager.key", 1),
        (1, "Forager.coal", 1),
        (9, "Forager.coal", 1),
    ] {
        assert!(!world.order(id, station, item, amount), "{station} {item}");
    }

    assert_eq!(world.inventory(), &inventory);
    assert!(world.take_changes().is_empty());
}

#[test]
fn a_busy_station_takes_only_more_of_the_same() {
    let (mut world, id) = world(vec![furnace(0)]);
    let mut inventory = Inventory::empty(SLOTS);

    assert!(inventory.add("Forager.wood", 10));
    assert!(inventory.add("Forager.stone", 10));
    world.set_inventory(inventory);

    assert!(world.order(id, 0, "Forager.coal", 1));
    assert!(!world.order(id, 0, "Forager.brick", 1));
    assert!(world.order(id, 0, "Forager.coal", 2));
    assert_eq!(world.map().objects()[0].job.as_ref().unwrap().remaining, 3);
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
fn a_dig_spot_gives_sand_and_one_find_once() {
    let spot = Object {
        name: DIG_SPOT.to_owned(),
        kind: Kind::Other,
        solid: false,
        ..tree(0, TREE_AT)
    };
    let (mut world, id) = world(vec![spot]);

    assert!(world.use_object(id, 0));
    assert!(!world.use_object(id, 0));
    assert!(world.map().objects().is_empty());
    assert_eq!(world.drops().len(), 2);
    assert_eq!(world.drops()[0].item, "Forager.sand");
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
        ..Character::default()
    });
    tick(&mut world, &swing(id, TREE_AT));

    world
        .drops()
        .iter()
        .map(|drop| (drop.item.clone(), drop.count))
        .collect()
}

#[test]
fn a_rock_gives_the_ore_it_shows_and_more_with_skills() {
    let stacks = |frame, skills: &[u16]| {
        let mut loot = broken_rock(frame, skills, 0);

        loot.retain(|(item, _)| item.ends_with("ore") || item.ends_with("coal"));

        loot
    };
    let named = |item: &str, count| (format!("Forager.{item}"), count);

    assert_eq!(stacks(2, &[]), [named("ironore", 2)]);
    assert_eq!(stacks(7, &[]), [named("coal", 2)]);
    assert_eq!(
        stacks(5, &[38, 39]),
        [named("goldore", 3), named("coal", 1)]
    );
}

#[test]
fn a_gem_turns_up_now_and_then_and_more_often_for_a_prospector() {
    let gems = |skills: &[u16]| {
        (0..400)
            .filter(|&seed| broken_rock(0, skills, seed).len() > 1)
            .count()
    };
    let (plain, prospecting) = (gems(&[]), gems(&[43]));

    assert!((5..40).contains(&plain), "5 % of 400 is 20, got {plain}");
    assert!(
        (35..90).contains(&prospecting),
        "15 % of 400 is 60, got {prospecting}"
    );
}

/// A switch of the puzzle `name` with its number in the sprite.
fn switch(id: u32, name: &str, number: u32, position: Vec2) -> Object {
    Object {
        name: name.to_owned(),
        sprite: Some(format!("{name}{number}")),
        kind: Kind::Other,
        solid: false,
        ..tree(id, position)
    }
}

fn frames(world: &World) -> Vec<u8> {
    world.map().objects().iter().map(|o| o.frame).collect()
}

#[test]
fn pillars_pushed_in_order_pay_once_and_a_wrong_one_starts_over() {
    let pillars = (0..4)
        .map(|i| switch(i, "objPushDownPillar", i + 1, TREE_AT))
        .collect();
    let (mut world, id) = world(pillars);

    world.use_object(id, 0);
    world.use_object(id, 2);

    assert_eq!(world.pillars(), 0, "the third is not next");
    assert_eq!(frames(&world), [0; 4]);

    for pillar in 0..4 {
        world.use_object(id, pillar);
    }

    let paid = winnings(&world);

    world.use_object(id, 0);

    assert_eq!(world.pillars(), 4);
    assert_eq!(paid, 1, "one big chest");
    assert_eq!(winnings(&world), paid);
}

/// What was won: cosmetics worn and items lying about.
fn winnings(world: &World) -> usize {
    let cosmetics = world
        .gear()
        .filter(|(category, item)| !category.contains("Seal") && *item != NOTHING)
        .count();

    cosmetics + world.drops().len()
}

/// A world whose only building, object 0, holds `switches`.
fn indoors(switches: Vec<Object>) -> (World, PlayerId) {
    let tower = Object {
        kind: Kind::Other,
        solid: false,
        door: Some(Door::Into(0)),
        ..tree(0, TREE_AT)
    };
    let (mut world, id) = world(vec![tower]);
    let room = Room {
        area: Area {
            min: vec2(2000.0, 0.0),
            max: vec2(2800.0, 800.0),
        },
        entry: vec2(2100.0, 100.0),
        layers: Vec::new(),
        decor: Vec::new(),
    };

    world.map_mut().add_room(room, switches);
    world.use_object(id, 0);

    (world, id)
}

#[test]
fn a_lantern_turns_its_neighbours_and_darkness_solves() {
    // A row of three: the middle one reaches both ends.
    let lanterns = (0..3)
        .map(|i| {
            let at = vec2(2084.0 + 16.0 * i as f32, 100.0);

            switch(1 + i, "objVolcanoPushDownPillar", 0, at)
        })
        .collect();
    let (mut world, id) = indoors(lanterns);

    world.use_object(id, 1);

    assert_eq!(frames(&world)[1..], [3, 3, 0]);
    assert!(!world.owns("Forager.SealEight"));

    world.use_object(id, 1);
    world.use_object(id, 2);

    assert!(world.owns("Forager.SealEight"));
    // Four small chests, five coins for the one land.
    assert_eq!(
        world
            .drops()
            .iter()
            .filter(|d| d.item == COIN && d.count == 5)
            .count(),
        4
    );
}

#[test]
fn terminals_solve_at_the_code_read_left_to_right() {
    // Listed right to left, so that order of placement cannot pass for position.
    let terminals = (0..5)
        .map(|i| {
            let at = vec2(2116.0 - 8.0 * i as f32, 100.0);

            switch(1 + i, "objComputerTerminal", 0, at)
        })
        .collect();
    let (mut world, id) = indoors(terminals);
    let code = [4, 2, 3, 1, 3];

    for (terminal, presses) in (1..=5).rev().zip(code) {
        assert!(!world.owns("Forager.SealSeven"));

        for _ in 0..presses {
            world.use_object(id, terminal);
        }
    }

    assert!(world.owns("Forager.SealSeven"));

    let paid = world.drops().len();

    world.use_object(id, 1);

    assert_eq!(world.drops().len(), paid, "a seal is earned once");
}

#[test]
fn sockets_take_the_offerings_and_give_them_back() {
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
    let sockets = (1..)
        .zip(places)
        .map(|(id, (x, y))| switch(id, "objGemSocketPillar", 0, vec2(2000.0 + x, y)))
        .collect();
    let (mut world, id) = indoors(sockets);
    let at = |place: (f32, f32)| vec2(2000.0 + place.0, place.1);
    let mut inventory = Inventory::empty(8);

    for item in items {
        assert!(inventory.add(item, 1));
    }

    world.set_inventory(inventory);
    world.place(id, at(places[0]));
    world.use_object(id, 1);

    assert_eq!(world.sockets()[0], items[0]);
    assert_eq!(world.stock(items[0]), 0);

    // On to the next one held, which returns the first.
    world.use_object(id, 1);

    assert_eq!(world.sockets()[0], items[1]);
    assert_eq!(world.stock(items[0]), 1);

    for _ in 0..3 {
        world.use_object(id, 1);
    }

    assert_eq!(world.sockets()[0], NOTHING);
    assert_eq!(world.stock(items[3]), 1);

    for (socket, place) in places.into_iter().enumerate() {
        world.place(id, at(place));

        for _ in 0..4 {
            if world.sockets()[socket] != items[socket] {
                world.use_object(id, socket as u32 + 1);
            }
        }
    }

    assert!(world.owns("Forager.SealSix"));
}

#[test]
fn smelting_skills_make_a_furnace_faster() {
    for (skills, done) in [(&[][..], 10.0), (&[9], 12.5), (&[9, 14], 15.0)] {
        let (mut world, id) = world(vec![furnace(0)]);
        let mut inventory = Inventory::empty(SLOTS);

        assert!(inventory.add("Forager.wood", 2));
        world.set_inventory(inventory);
        world.set_character(Character {
            skills: skills.iter().copied().collect(),
            ..Character::default()
        });
        assert!(world.order(id, 0, "Forager.coal", 1));

        for _ in 0..10 {
            tick(&mut world, &BTreeMap::new());
        }

        assert_eq!(
            world.map().objects()[0].job.as_ref().unwrap().progress,
            done
        );
    }
}
