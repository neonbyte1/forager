use std::collections::{BTreeMap, BTreeSet};

use crate::registry::ItemType;
use crate::{
    COIN, Change, Character, DIG_SPOT, Inventory, Job, Kind, NOTHING, Object, PICKAXE, PlayerId,
    SHOVEL, Station, TICK, TILE, Tool, Toolbar, Vec2, World, cell, vec2,
};

use super::gathering::{PLAYER_AT, TREE_AT, gather_all, lying, swing, tick, tree, world};

const AMULET: &str = "Forager.Amulet";
const BOOTS: &str = "Forager.Boots";
const GLOVES: &str = "Forager.Gloves";
const BACKPACK: &str = "Forager.Backpack";
const WALLET: &str = "Forager.Wallet";
/// The middle of a tile a little east of the player.
const DUG_AT: Vec2 = vec2(136.0, 104.0);

fn station(name: &str) -> Object {
    Object {
        name: name.to_owned(),
        kind: Kind::Other,
        job: Some(Job::default()),
        ..tree(0, TREE_AT)
    }
}

fn spot(id: u32, hidden: bool) -> Object {
    Object {
        name: DIG_SPOT.to_owned(),
        kind: Kind::Other,
        solid: false,
        hidden,
        riddle: Default::default(),
        ..tree(id, DUG_AT)
    }
}

/// An inventory holding far more than any recipe asks of each item.
fn stocked(items: &[&str]) -> Inventory {
    let mut inventory = Inventory::empty(16);

    for item in items {
        assert!(inventory.add(item, 1000));
    }

    inventory
}

fn wear(world: &mut World, gear: &[(&str, &str)]) {
    for (category, item) in gear {
        world.set_gear(category, item);
    }
}

fn run(world: &mut World, seconds: f32) {
    for _ in 0..(seconds / TICK) as usize + 2 {
        tick(world, &BTreeMap::new());
    }
}

fn forge() -> Station {
    Station::of("objForge").unwrap()
}

fn sewing() -> Station {
    Station::of("objSewingStation").unwrap()
}

fn offered(world: &World, kind: Station) -> Vec<&'static str> {
    world
        .offers(kind)
        .iter()
        .map(|offer| offer.item.key)
        .collect()
}

#[test]
fn only_the_next_tier_is_offered_and_ordered_once() {
    let (mut world, id) = world(vec![station("objForge")]);
    let materials = [
        "Forager.ironingot",
        "Forager.goldingot",
        "Forager.bottledtorchbug",
        "Forager.bottledbeetle",
        "Forager.jelly",
    ];

    world.set_inventory(stocked(&materials));
    wear(&mut world, &[(PICKAXE, "Forager.basicpickaxe")]);

    assert!(offered(&world, forge()).contains(&"Forager.slimepickaxe"));
    assert!(
        !world.order(id, 0, "Forager.goldenpickaxe", Some(1)),
        "skips a tier"
    );
    assert!(world.order(id, 0, "Forager.slimepickaxe", Some(2)));
    assert_eq!(
        world.map().objects()[0].job.as_ref().unwrap().remaining,
        1,
        "gear is made one at a time"
    );
    assert!(
        !world.order(id, 0, "Forager.slimepickaxe", Some(1)),
        "on its way"
    );

    let offers = offered(&world, forge());

    assert!(!offers.iter().any(|item| item.ends_with("pickaxe")));
    assert_eq!(world.stock("Forager.ironingot"), 985);
}

#[test]
fn a_locked_recipe_is_shown_but_refused() {
    let (mut world, id) = world(vec![station("objForge")]);
    let inventory = stocked(&["Forager.ironingot", "Forager.emerald"]);

    world.set_inventory(inventory.clone());
    world.set_character(Character {
        locked: [130].into(),
        ..Character::default()
    });

    let offers = world.offers(forge());
    let amulet = offers
        .iter()
        .find(|offer| offer.item.key == "Forager.slimeamulet")
        .unwrap();

    assert!(amulet.locked && amulet.item.kind == ItemType::Gear);
    assert!(!world.order(id, 0, "Forager.slimeamulet", Some(1)));
    assert_eq!(world.inventory(), &inventory);
}

#[test]
fn a_station_drops_gear_which_is_put_on_when_picked_up() {
    let (mut world, id) = world(vec![station("objSewingStation")]);

    world.set_inventory(stocked(&["Forager.thread", "Forager.flower"]));
    wear(&mut world, &[(BACKPACK, "Forager.basicbackpack")]);
    world.place(id, TREE_AT - vec2(20.0, 0.0));

    assert!(world.order(id, 0, "Forager.smallbackpack", Some(1)));

    // Out of the way while it is made.
    world.place(id, vec2(600.0, 600.0));
    run(&mut world, 120.0);

    let drop = &world.drops()[0];

    assert_eq!(drop.item, "Forager.smallbackpack");
    // A single item falls within a tile of its station.
    assert!(drop.position.distance(TREE_AT) <= TILE);
    assert!(!drop.collect);
    assert_eq!(world.worn(BACKPACK), Some("Forager.basicbackpack"));
    assert!(!offered(&world, sewing()).contains(&"Forager.mediumbackpack"));

    gather_all(&mut world, id);

    assert!(world.drops().is_empty());
    assert_eq!(world.worn(BACKPACK), Some("Forager.smallbackpack"));
    assert_eq!(world.inventory().slots.len(), 20);
    assert!(offered(&world, sewing()).contains(&"Forager.mediumbackpack"));
}

#[test]
fn with_automation_the_output_comes_by_itself() {
    for (skills, gathered) in [(&[11][..], true), (&[], false)] {
        let (mut world, id) = world(vec![station("objFurnace")]);

        world.set_inventory(stocked(&["Forager.wood"]));
        world.set_character(Character {
            skills: skills.iter().copied().collect(),
            ..Character::default()
        });
        assert!(world.order(id, 0, "Forager.coal", Some(1)));

        world.place(id, vec2(600.0, 600.0));
        run(&mut world, 8.0);

        assert_eq!(world.stock("Forager.coal") == 1, gathered);
        assert_eq!(world.drops().is_empty(), gathered);
    }
}

#[test]
fn boots_and_gloves_change_the_character_once() {
    let (mut world, _) = world(Vec::new());

    world.restore("Forager.slimeboots".to_owned(), 1, PLAYER_AT, false);
    world.restore("Forager.slimegloves".to_owned(), 1, PLAYER_AT, false);
    run(&mut world, 0.1);

    let character = world.character();

    assert!((character.max_speed - 1.005 * 1.25).abs() < 1e-5);
    assert!((character.acceleration - 0.165).abs() < 1e-5);
    assert!((character.friction - 0.165).abs() < 1e-5);
    assert!((character.attack_ticks - 24.3).abs() < 1e-5);
    assert_eq!(world.worn(BOOTS), Some("Forager.slimeboots"));
    assert_eq!(world.worn(GLOVES), Some("Forager.slimegloves"));

    world.restore("Forager.skullboots".to_owned(), 1, PLAYER_AT, false);
    run(&mut world, 0.1);

    assert!((world.character().max_speed - (1.005 * 1.25 + 0.1)).abs() < 1e-5);
}

#[test]
fn a_player_walks_at_the_saved_speed() {
    let (mut world, id) = world(Vec::new());

    world.set_character(Character {
        max_speed: 1.5,
        ..Character::default()
    });

    let right = BTreeMap::from([(
        id,
        crate::Command {
            direction: Vec2::X,
            swing: None,
            pointer: None,
        },
    )]);

    for _ in 0..30 {
        world.step(&right);
    }

    let before = world.player(id).unwrap().position;

    world.step(&right);

    // A started pixel counts, so 1.5 walks two.
    assert_eq!(world.player(id).unwrap().velocity, vec2(1.5, 0.0));
    assert_eq!(world.player(id).unwrap().position - before, vec2(2.0, 0.0));
}

#[test]
fn an_amulet_multiplies_stacks_and_rounds_halves_to_even() {
    // Wood is rolled 2 or 3; times 1.25 that is 2.5 or 3.75.
    let wood = |amulet: &str| {
        let seen: BTreeSet<u32> = (0..100)
            .map(|seed| {
                let (mut world, id) = world(vec![Object {
                    health: 1.0,
                    ..tree(0, TREE_AT)
                }]);

                world.reseed(seed);
                world.set_inventory(Inventory::empty(0));
                wear(&mut world, &[(AMULET, amulet)]);
                tick(&mut world, &swing(id, TREE_AT));

                lying(&world, "Forager.wood")
            })
            .collect();

        seen.into_iter().collect::<Vec<_>>()
    };

    assert_eq!(wood(NOTHING), [2, 3]);
    assert_eq!(wood("Forager.slimeamulet"), [2, 4]);
    assert_eq!(wood("Forager.crystalamulet"), [4, 6]);
}

#[test]
fn a_wallet_multiplies_the_coins_picked_up() {
    let (mut world, _) = world(Vec::new());

    wear(&mut world, &[(WALLET, "Forager.slimewallet")]);
    world.restore(COIN.to_owned(), 5, PLAYER_AT, false);
    tick(&mut world, &BTreeMap::new());

    assert_eq!(world.inventory().coins, 6.25);
}

/// A world whose player carries a shovel and a stone, with the shovel in hand.
fn digger(objects: Vec<Object>) -> (World, PlayerId) {
    let (mut world, id) = world(objects);

    world.set_inventory(stocked(&["Forager.stone"]));
    wear(
        &mut world,
        &[
            (PICKAXE, "Forager.basicpickaxe"),
            (SHOVEL, "Forager.basicshovel"),
        ],
    );
    world.set_toolbar(Toolbar {
        gear: vec![PICKAXE.to_owned(), SHOVEL.to_owned()],
        items: vec!["Forager.bomb".to_owned(), "Forager.stone".to_owned()],
        selected: 0,
    });
    world.select(id, 1);

    (world, id)
}

#[test]
fn the_hotbar_holds_gear_and_what_is_carried_and_sets_the_tool() {
    let (mut world, id) = digger(Vec::new());
    let bar: Vec<&str> = world.hotbar(PLAYER_AT).collect();

    assert_eq!(
        bar,
        [
            "Forager.basicpickaxe",
            "Forager.basicshovel",
            "Forager.stone"
        ]
    );
    assert_eq!(world.tool_for(PLAYER_AT, 0), Tool::Pickaxe);
    assert_eq!(world.tool_for(PLAYER_AT, 1), Tool::Shovel(1));
    assert_eq!(world.tool_for(PLAYER_AT, 2), Tool::Other);

    world.select(id, 3);

    assert_eq!(world.player(id).unwrap().selected, 1, "past the end");
}

#[test]
fn something_that_is_no_tool_does_not_swing() {
    let (mut world, id) = digger(vec![tree(0, TREE_AT)]);

    world.select(id, 2);
    tick(&mut world, &swing(id, TREE_AT));

    assert_eq!(world.player(id).unwrap().swing.left, 0.0);
    assert!(world.take_changes().is_empty());
}

#[test]
fn a_dig_spot_needs_the_shovel_and_gives_sand_and_one_find_once() {
    let (mut world, id) = digger(vec![spot(0, false)]);

    assert!(!world.use_object(id, 0));
    world.select(id, 0);
    tick(&mut world, &swing(id, DUG_AT));

    assert_eq!(world.map().objects().len(), 1, "a pickaxe does not dig");

    world.select(id, 1);
    run(&mut world, 1.0);
    world.take_changes();
    tick(&mut world, &swing(id, DUG_AT));

    assert!(world.map().objects().is_empty());
    assert!(world.map().dirt_at(cell(DUG_AT)).is_some());

    let dropped: Vec<String> = world
        .take_changes()
        .into_iter()
        .filter_map(|change| match change {
            Change::Dropped(drop) => Some(drop.item),
            _ => None,
        })
        .collect();
    // The tile itself may add sand before what the spot held.
    let sand = dropped
        .iter()
        .filter(|item| *item == "Forager.sand")
        .count();

    assert!((1..=2).contains(&sand), "{dropped:?}");
    assert!(dropped.len() >= 2, "{dropped:?}");
}

#[test]
fn a_hidden_dig_spot_gives_nothing() {
    // This seed finds no sand in the tile itself.
    let (mut world, id) = digger(vec![spot(0, true)]);

    tick(&mut world, &swing(id, DUG_AT));

    assert!(world.map().objects().is_empty());
    assert!(world.drops().is_empty());
}

#[test]
fn a_tile_is_dug_once_and_only_within_reach() {
    let (mut world, id) = digger(Vec::new());
    let far = PLAYER_AT + vec2(60.0, 0.0);

    tick(&mut world, &swing(id, far));

    assert_eq!(world.map().dirt().count(), 0);

    run(&mut world, 1.0);
    tick(&mut world, &swing(id, DUG_AT));
    run(&mut world, 1.0);
    tick(&mut world, &swing(id, DUG_AT));

    assert_eq!(world.map().dirt().count(), 1);
}
