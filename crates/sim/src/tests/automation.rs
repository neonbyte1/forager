//! Farming, animals, fishing, markets, machines and the rest of what runs on its
//! own.

use std::collections::BTreeMap;

use crate::registry::{self, id};
use crate::{Change, Dirt, Inventory, Kind, Object, PlayerId, Upkeep, Vec2, World, cell, vec2};

use super::gathering::{TREE_AT, lying, swing, tick, tree, world};

const SECOND: u32 = 60;
const BESIDE: Vec2 = TREE_AT;

fn idle(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        tick(world, &BTreeMap::new());
    }
}

fn thing(id: u32, name: &str, position: Vec2) -> Object {
    Object {
        name: name.to_owned(),
        kind: Kind::Other,
        health: 10.0,
        max_health: 10,
        solid: false,
        ..tree(id, position)
    }
}

fn building(id: u32, name: &str, number: u8, position: Vec2) -> Object {
    Object {
        structure: Some(number),
        ..thing(id, name, position)
    }
}

fn first(world: &World) -> &Object {
    &world.map().objects()[0]
}

fn upkeep(world: &World) -> Upkeep {
    first(world).upkeep
}

fn press(world: &mut World, id: PlayerId, aim: Vec2) {
    tick(world, &swing(id, aim));
    idle(world, SECOND);
}

fn prototype(name: &str, kind: Kind) -> Object {
    Object {
        name: name.to_owned(),
        kind,
        ..thing(0, name, Vec2::ZERO)
    }
}

const DRY: Dirt = Dirt {
    irrigated: false,
    frame: 0,
};

#[test]
fn dirt_goes_away_after_two_minutes_unless_something_grows_on_it() {
    let bare = cell(vec2(200.0, 200.0));
    let planted = cell(BESIDE);
    let plant = Object {
        kind: Kind::Plant,
        ..thing(0, "objWheat", (planted.as_vec2() + 0.5) * 16.0)
    };
    let (mut world, _) = world(vec![plant]);

    world.apply(Change::Dug(bare, DRY));
    world.apply(Change::Dug(planted, DRY));
    idle(&mut world, 119 * SECOND);
    assert!(world.map().dirt_at(bare).is_some());

    idle(&mut world, 2 * SECOND);
    assert!(world.map().dirt_at(bare).is_none());
    assert!(world.map().dirt_at(planted).is_some());
}

#[test]
fn a_sprinkler_wets_the_nine_tiles_around_it_and_no_more() {
    let at = vec2(200.0, 200.0);
    let (mut world, _) = world(vec![building(0, "objSprinkler", 16, at)]);
    let near = cell(at) + glam::IVec2::new(1, 1);
    let far = cell(at) + glam::IVec2::new(2, 0);

    world.apply(Change::Dug(near, DRY));
    world.apply(Change::Dug(far, DRY));
    idle(&mut world, 3 * SECOND);

    assert!(world.map().dirt_at(near).unwrap().irrigated);
    assert!(!world.map().dirt_at(far).unwrap().irrigated);
}

#[test]
fn a_chicken_gives_an_egg_and_then_has_to_rest() {
    let (mut world, id) = world(vec![thing(0, "objChicken", BESIDE)]);

    assert!(world.use_object(id, 0));
    assert_eq!(lying(&world, registry::key(id::EGG)), 1);

    let rest = upkeep(&world).pet;

    assert!((30 * SECOND..=90 * SECOND).contains(&rest));
    assert!(!world.use_object(id, 0), "nothing yet");
    assert_eq!(lying(&world, registry::key(id::EGG)), 1);
}

#[test]
fn an_animals_rest_runs_out_twice_as_fast_while_seen() {
    let (mut world, id) = world(vec![thing(0, "objSheep", BESIDE)]);

    assert!(world.use_object(id, 0));

    let rest = upkeep(&world).pet;

    idle(&mut world, 20);
    assert_eq!(upkeep(&world).pet, rest - 40);
}

#[test]
fn a_mining_rod_wears_down_rocks_in_its_radius_only() {
    let mut near = tree(1, vec2(340.0, 300.0));
    let mut far = tree(2, vec2(500.0, 300.0));

    near.health = 40.0;
    far.health = 40.0;

    let rod = building(0, "objMiningRod", 4, vec2(300.0, 300.0));
    let (mut world, _) = world(vec![rod, near, far]);

    idle(&mut world, 5 * SECOND);

    assert!(world.map().objects()[1].health < 40.0);
    assert_eq!(world.map().objects()[2].health, 40.0);
}

#[test]
fn a_quarry_counts_up_to_its_rocks() {
    let mut quarry = building(0, "objQuarry", 18, vec2(300.0, 300.0));

    quarry.upkeep.work = crate::QUARRY_START;

    let (mut world, _) = world(vec![quarry]);

    idle(&mut world, SECOND);
    assert_eq!(upkeep(&world).work, crate::QUARRY_START + 60);

    idle(&mut world, 5 * SECOND);
    assert!(upkeep(&world).work < crate::QUARRY_START, "starts over");
}

#[test]
fn a_gate_opens_and_shuts_and_fences_join_it() {
    let (mut world, id) = world(Vec::new());

    world.set_prototypes(vec![
        Object {
            solid: true,
            ..prototype("objGate", Kind::Other)
        },
        prototype("objFence", Kind::Other),
    ]);

    let mut inventory = Inventory::empty(4);

    // Wooden fence and gate.
    assert!(inventory.add(registry::key(199), 1));
    assert!(inventory.add(registry::key(200), 1));
    world.set_inventory(inventory);

    assert!(world.put_down(id, registry::key(199), cell(vec2(104.0, 116.0))));
    assert!(world.put_down(id, registry::key(200), cell(vec2(120.0, 116.0))));

    let fence = &world.map().objects()[0];
    let gate = &world.map().objects()[1];
    let (gate_id, closed) = (gate.id, gate.frame);

    assert_eq!(fence.frame, 2, "joined to the east");
    assert!(gate.solid);
    world.place(id, vec2(122.0, 104.0));
    assert!(world.use_object(id, gate_id));
    assert_eq!(world.map().objects()[1].frame, closed + 1);
    assert!(!world.map().objects()[1].solid);
}

#[test]
fn a_deer_leaves_single_finds_and_teaches() {
    let mut deer = thing(0, "objMagicDeer", BESIDE);

    deer.health = 1.0;
    deer.xp = 20;

    let (mut world, id) = world(vec![deer]);

    press(&mut world, id, BESIDE);

    assert!(world.map().objects().is_empty());
    assert!(world.drops().iter().all(|drop| drop.count <= 8));
    assert!(world.vitals().experience >= 20.0);
}

#[test]
fn a_thunder_charge_speeds_a_station_only_while_it_lasts() {
    let (mut world, _) = world(vec![building(0, "objBank", 22, vec2(300.0, 300.0))]);

    world.electrify(0);
    idle(&mut world, 1);
    assert!(world.is_charged(0));

    idle(&mut world, 5);
    assert!(!world.is_charged(0));
}
