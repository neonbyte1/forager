//! Rules of Forager 4.1.9 that are easy to get slightly wrong.

use std::collections::BTreeMap;

use crate::{
    Biome, COIN, Character, Command, Droid, Inventory, Job, Kind, NOTHING, Object, PlayerId, REACH,
    Station, Toolbar, Upkeep, Vec2, World, cell, vec2,
};

use super::gathering::{PLAYER_AT, TREE_AT, lying, owned, swing, tick, tree, world};

const FACTORY: &str = "objFactory";

fn idle(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        tick(world, &BTreeMap::new());
    }
}

fn structure(id: u32, name: &str, number: u8, position: Vec2) -> Object {
    Object {
        name: name.to_owned(),
        kind: Kind::Other,
        structure: Some(number),
        job: Station::of(name).map(|_| Job::default()),
        ..tree(id, position)
    }
}

fn carrying(items: &[(&str, u32)]) -> Inventory {
    let mut inventory = Inventory::empty(16);

    for &(item, count) in items {
        assert!(inventory.add(item, count));
    }

    inventory
}

fn skilled(skills: &[u16]) -> Character {
    Character {
        skills: skills.iter().copied().collect(),
        ..Character::default()
    }
}

fn job(world: &World, index: usize) -> &Job {
    world.map().objects()[index].job.as_ref().unwrap()
}

#[test]
fn every_land_has_the_biome_the_game_gives_it() {
    use Biome::{Desert as D, Grass as G, Graveyard as Y, Snow as S, Volcano as V};

    // Rows from north to south.
    let rows = [
        [S, S, S, S, S, S, S],
        [Y, Y, S, S, S, D, D],
        [Y, Y, G, G, G, D, D],
        [Y, Y, G, G, G, D, D],
        [Y, Y, G, G, G, D, D],
        [Y, Y, V, V, V, D, D],
        [V, V, V, V, V, V, V],
    ];

    for (row, lands) in rows.iter().enumerate() {
        for (column, &biome) in lands.iter().enumerate() {
            assert_eq!(Biome::of_land(column, row), biome, "{column} {row}");
        }
    }
}

#[test]
fn a_drop_waits_a_second_and_is_not_pulled_from_afar() {
    let (mut world, id) = world(Vec::new());
    let near = PLAYER_AT + vec2(10.0, 0.0);
    let far = PLAYER_AT + vec2(20.0, 0.0);

    world.lay("Forager.wood".to_owned(), 1, near, false);
    world.lay("Forager.stone".to_owned(), 1, far, false);
    idle(&mut world, 59);

    assert_eq!(world.drops().len(), 2, "still landing");

    idle(&mut world, 60);

    // Six pixels from the body is near enough, sixteen is not.
    assert_eq!(world.stock("Forager.wood"), 1);
    assert_eq!(lying(&world, "Forager.stone"), 1);

    // The pointer gathers at any distance, from within eight pixels.
    let point = |at| {
        BTreeMap::from([(
            id,
            Command {
                pointer: Some(at),
                ..Command::default()
            },
        )])
    };

    tick(&mut world, &point(far + vec2(9.0, 0.0)));
    assert_eq!(lying(&world, "Forager.stone"), 1);

    tick(&mut world, &point(far + vec2(7.0, 7.0)));
    assert_eq!(world.stock("Forager.stone"), 1);
}

#[test]
fn small_stacks_scatter_and_drops_of_one_item_merge_where_they_land() {
    let (mut world, _) = world(Vec::new());
    let source = vec2(400.0, 400.0);

    world.drop_item("Forager.wood".to_owned(), 7, source);
    world.drop_item("Forager.stone".to_owned(), 8, source);

    assert_eq!(world.drops().len(), 8);
    assert!(world.drops().iter().all(|drop| {
        let thrown = drop.position - source;

        thrown.y >= 0.0 && thrown.x.abs() <= 16.0 && thrown.y <= 16.0
    }));

    idle(&mut world, 60);

    // Items within 32 pixels of one another are one stack; kinds stay apart.
    let stacks: Vec<(&str, u32)> = world
        .drops()
        .iter()
        .map(|drop| (drop.item.as_str(), drop.count))
        .collect();

    assert_eq!(stacks.len(), 2);
    assert!(stacks.contains(&("Forager.wood", 7)));
    assert!(stacks.contains(&("Forager.stone", 8)));
}

#[test]
fn a_kept_vault_slot_claims_drops_and_a_full_inventory_spills_into_any() {
    let vault = |id, lock: Option<&str>| Object {
        storage: vec![None],
        locks: vec![lock.map(str::to_owned)],
        ..structure(id, "objVault", 20, vec2(500.0, 500.0))
    };
    let (mut world, _) = world(vec![vault(0, Some("Forager.wood")), vault(1, None)]);
    let stored = |world: &World, index: usize| world.map().objects()[index].storage[0].clone();

    world.set_inventory(carrying(&[]));
    world.restore("Forager.wood".to_owned(), 2, PLAYER_AT, false);
    idle(&mut world, 1);

    assert_eq!(stored(&world, 0), Some(("Forager.wood".to_owned(), 2)));

    let full = Inventory {
        slots: vec![Some(("Forager.coal".to_owned(), 1))],
        coins: 0.0,
    };

    world.set_inventory(full);
    world.restore("Forager.stone".to_owned(), 3, PLAYER_AT, false);
    idle(&mut world, 1);

    assert_eq!(stored(&world, 1), Some(("Forager.stone".to_owned(), 3)));
}

#[test]
fn a_swing_needs_the_pointer_near_both_the_player_and_the_object() {
    let hit = |aim: Vec2| {
        let (mut world, id) = world(vec![tree(0, PLAYER_AT + vec2(24.0, 0.0))]);

        tick(&mut world, &swing(id, aim));

        !world.take_changes().is_empty()
    };
    let at = |x: f32, y: f32| PLAYER_AT + vec2(x, y);

    // The tree spans 19 to 29 pixels east.
    assert!(hit(at(REACH, 0.0)));
    assert!(!hit(at(REACH + 1.0, 0.0)), "the pointer is out of reach");
    assert!(hit(at(15.0, 0.0)), "five pixels around the pointer count");
    assert!(!hit(at(13.0, 0.0)));
}

#[test]
fn a_new_order_of_transmutation_gives_gems() {
    let (mut world, id) = world(vec![structure(0, "objCauldron", 27, TREE_AT)]);

    world.set_inventory(carrying(&[("Forager.steel", 1), ("Forager.coal", 20)]));
    assert!(world.order(id, 0, "Forager.transmutation", Some(1)));

    idle(&mut world, 20);

    let making = job(&world, 0).item.clone();
    let gems = [
        "Forager.ruby",
        "Forager.emerald",
        "Forager.topaz",
        "Forager.amethyst",
    ];

    assert!(gems.contains(&making.as_str()), "{making}");
    assert_eq!(job(&world, 0).last, "Forager.transmutation");

    idle(&mut world, 320);

    assert_eq!(lying(&world, &making), 1);
    assert_eq!(job(&world, 0).item, NOTHING);
}

#[test]
fn seeds_come_four_at_a_time_and_a_second_recipe_gives_the_same_thing() {
    let (mut world, id) = world(vec![
        structure(0, "objMill", 15, TREE_AT),
        structure(1, "objFlowerPress", 6, PLAYER_AT - vec2(16.0, 0.0)),
    ]);

    world.set_inventory(carrying(&[
        ("Forager.citrus", 3),
        ("Forager.flower", 2),
        ("Forager.nightshade", 2),
    ]));
    assert!(world.order(id, 0, "Forager.treesapling", Some(1)));
    assert!(world.order(id, 1, "Forager.coal_5", Some(1)));

    idle(&mut world, 620);

    assert_eq!(owned(&world, "Forager.treesapling"), 4);
    assert_eq!(owned(&world, "Forager.coal"), 1);
    assert_eq!(owned(&world, "Forager.coal_5"), 0);
}

#[test]
fn coins_are_an_ingredient_and_cancelling_returns_what_was_not_made() {
    let (mut world, id) = world(vec![structure(0, "objForge", 2, TREE_AT)]);

    world.set_inventory(carrying(&[("Forager.goldingot", 3)]));
    assert!(world.order(id, 0, "Forager.coin", Some(3)));
    assert!(world.cancel(id, 0));

    assert_eq!(job(&world, 0).item, NOTHING);
    assert_eq!(lying(&world, "Forager.goldingot"), 3);
    assert!(!world.cancel(id, 0), "nothing left to stop");

    let mut purse = carrying(&[]);

    purse.coins = 10.0;
    world.set_inventory(purse);

    assert_eq!(world.stock(COIN), 10);
}

#[test]
fn nuclear_machines_burn_fuel_and_make_twice_as_much() {
    let fuelled = |cells: u16| {
        let furnace = Object {
            upkeep: Upkeep {
                nuclear: true,
                fuel_cells: cells,
                ..Upkeep::default()
            },
            ..structure(0, "objFurnace", 81, TREE_AT)
        };
        let (mut world, id) = world(vec![furnace]);

        world.set_inventory(carrying(&[("Forager.wood", 2)]));
        assert!(world.order(id, 0, "Forager.coal", Some(1)));
        idle(&mut world, 320);

        let left = world.map().objects()[0].upkeep.fuel_cells;

        (lying(&world, "Forager.coal"), left)
    };

    assert_eq!(fuelled(0), (0, 0), "nothing happens without fuel");
    assert_eq!(fuelled(2), (2, 1));
}

#[test]
fn power_plants_and_skills_speed_their_own_structures() {
    let done = |number: u8, name: &str, skills: &[u16], plant: Option<Vec2>| {
        let item = if name == FACTORY {
            "Forager.repairkit"
        } else {
            "Forager.coal"
        };
        let mut objects = vec![structure(0, name, number, TREE_AT)];

        objects.extend(plant.map(|at| structure(1, "objPowerPlant", 8, at)));

        let (mut world, id) = world(objects);

        world.set_inventory(carrying(&[
            ("Forager.wood", 2),
            ("Forager.steel", 1),
            ("Forager.key", 1),
        ]));
        world.set_character(skilled(skills));
        assert!(world.order(id, 0, item, Some(1)));
        idle(&mut world, 20);

        job(&world, 0).progress
    };

    assert_eq!(done(7, FACTORY, &[], None), 20.0);
    assert_eq!(done(7, FACTORY, &[14], None), 25.0);
    assert_eq!(done(1, "objFurnace", &[46, 59], None), 20.0);
    assert_eq!(done(1, "objFurnace", &[], Some(vec2(200.0, 100.0))), 80.0);
    assert_eq!(done(1, "objFurnace", &[], Some(vec2(600.0, 100.0))), 20.0);
}

#[test]
fn lighthouses_in_range_each_add_half_again() {
    let wood = |lighthouses: u32| {
        let mut objects = vec![Object {
            health: 1.0,
            ..tree(0, TREE_AT)
        }];

        objects.extend(
            (1..=lighthouses)
                .map(|id| structure(id, "objLighthouse", 23, TREE_AT + vec2(0.0, 100.0))),
        );

        let (mut world, id) = world(objects);

        world.set_inventory(Inventory::empty(0));
        tick(&mut world, &swing(id, TREE_AT));

        lying(&world, "Forager.wood")
    };
    let plain = wood(0);

    // Halves go to even, as the game rounds.
    assert_eq!(wood(2), (plain as f32 * 2.25).round_ties_even() as u32);
}

#[test]
fn a_droid_shoots_from_afar_with_its_owners_blow_and_its_own() {
    let far = PLAYER_AT + vec2(180.0, 0.0);
    let (mut world, _) = world(vec![Object {
        health: 100.0,
        ..tree(0, far)
    }]);

    world.set_droids(vec![Droid::new(0, PLAYER_AT)], 0);

    // The first shot comes within two and a half seconds.
    idle(&mut world, 150);

    // One of the pickaxe and two of the droid.
    assert_eq!(world.map().objects()[0].health, 97.0);
    assert!(world.droids()[0].position.distance(far) > 100.0);
}

#[test]
fn a_droid_fetches_what_lies_near_and_a_picked_up_droid_starts() {
    let (mut world, _) = world(Vec::new());

    world.set_droids(vec![Droid::new(3, PLAYER_AT)], 0);
    world.lay(
        "Forager.wood".to_owned(),
        1,
        PLAYER_AT + vec2(150.0, 0.0),
        false,
    );
    world.restore("Forager.droid".to_owned(), 1, PLAYER_AT, false);
    idle(&mut world, 300);

    assert_eq!(world.stock("Forager.wood"), 1);
    assert_eq!(world.owned_droids(), 2);
    assert_ne!(world.droids()[1].skin, 3);
}

#[test]
fn the_first_free_droid_takes_the_station() {
    let (mut world, id) = world(vec![structure(0, "objForge", 2, TREE_AT)]);

    world.set_droids(vec![Droid::new(5, PLAYER_AT), Droid::new(6, PLAYER_AT)], 0);
    assert!(world.toggle_droid(id, 0));

    assert_eq!(world.map().objects()[0].upkeep.droid, Some(5));
}

#[test]
fn the_hotbar_follows_the_inventory_and_stops_at_fourteen() {
    let (mut world, _) = world(Vec::new());
    let seeds = "Forager.beetseeds";
    let foods: Vec<String> = [
        "berry", "citrus", "beet", "egg", "meat", "fish", "bread", "pizza", "soup", "sushi",
        "sugar", "mayo", "cheese",
    ]
    .iter()
    .map(|name| format!("Forager.{name}"))
    .collect();
    let mut inventory = carrying(&[(seeds, 1)]);

    for food in &foods {
        assert!(inventory.add(food, 1));
    }

    world.set_inventory(inventory);
    world.set_toolbar(Toolbar {
        // Flagged items go by where they lie, not by this list.
        items: foods
            .iter()
            .rev()
            .cloned()
            .chain([seeds.to_owned()])
            .collect(),
        ..Toolbar::default()
    });

    let bar: Vec<&str> = world.hotbar(PLAYER_AT).collect();

    assert_eq!(bar.len(), 14);
    assert_eq!(bar[..3], ["Forager.basicpickaxe", seeds, "Forager.berry"]);

    // Indoors, what is planted or built stays away.
    let indoors = vec2(4000.0, 100.0);

    assert!(!world.hotbar(indoors).any(|item| item == seeds));
}

#[test]
fn the_shovel_digs_from_the_pointed_tile_and_a_mouse_cannot_dig_underfoot() {
    let digger = || {
        let (mut world, id) = world(Vec::new());

        world.set_gear("Forager.Shovel", "Forager.watershovel");
        world.set_gear("Forager.Pickaxe", NOTHING);
        world.select(id, 0);

        (world, id)
    };
    let press = |world: &mut World, id: PlayerId, aim: Vec2, pointer: Option<Vec2>| {
        let command = Command {
            direction: Vec2::ZERO,
            swing: Some(aim),
            pointer,
        };

        tick(world, &BTreeMap::from([(id, command)]));
    };
    let (mut world, id) = digger();
    let aim = vec2(136.0, 104.0);

    press(&mut world, id, aim, Some(aim));

    let dug: Vec<_> = world.map().dirt().map(|(at, _)| at).collect();
    let corner = cell(aim);

    assert_eq!(dug.len(), 4);
    assert!(
        dug.iter().all(|at| {
            (0..2).contains(&(at.x - corner.x)) && (0..2).contains(&(at.y - corner.y))
        })
    );

    let (mut world, id) = digger();

    press(&mut world, id, PLAYER_AT, Some(PLAYER_AT));
    assert_eq!(world.map().dirt().count(), 0);

    idle(&mut world, 60);
    press(&mut world, id, PLAYER_AT + vec2(1.0, 1.0), None);
    assert_eq!(world.map().dirt().count(), 4, "keys dig where they stand");
}

#[test]
fn a_roll_bursts_ahead_and_slows_to_walking() {
    let (mut world, id) = world(Vec::new());
    let right = BTreeMap::from([(
        id,
        Command {
            direction: Vec2::X,
            ..Command::default()
        },
    )]);

    world.place(id, vec2(100.0, 500.0));
    world.roll(id, None);
    world.step(&right);

    // Four times walking speed, a started pixel counted.
    assert_eq!(world.player(id).unwrap().position.x, 105.0);

    for _ in 0..30 {
        world.step(&right);
    }

    assert_eq!(world.player(id).unwrap().velocity.x, 1.005);
}

#[test]
fn a_paved_floor_speeds_walking_and_rails_do_not() {
    let top_speed = |paved: bool| {
        let (mut world, id) = world(Vec::new());
        let right = BTreeMap::from([(
            id,
            Command {
                direction: Vec2::X,
                ..Command::default()
            },
        )]);

        for column in 0..20 {
            let at = cell(PLAYER_AT) + glam::ivec2(column, 0);

            let kind = if paved { 0 } else { crate::RAILROAD };

            world.map_mut().set_floor(at, Some(kind));
        }

        for _ in 0..12 {
            world.step(&right);
        }

        world.player(id).unwrap().velocity.x
    };

    assert_eq!(top_speed(false), 1.005);
    assert_eq!(top_speed(true), 1.005 * 1.15);
}
