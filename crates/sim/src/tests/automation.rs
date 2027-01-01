//! Farming, animals, fishing, markets, machines and the rest of what runs on its
//! own.

use std::collections::BTreeMap;

use crate::{Kind, Object, PlayerId, Vec2, World, vec2};

use super::gathering::{TREE_AT, swing, tick, tree, world};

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

fn press(world: &mut World, id: PlayerId, aim: Vec2) {
    tick(world, &swing(id, aim));
    idle(world, SECOND);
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
