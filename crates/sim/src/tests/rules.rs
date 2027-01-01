use std::collections::BTreeMap;

use crate::{Area, CHEST_SMALL, Object, PlayerId, Species, Toolbar, Vec2, World, vec2};

use super::gathering::{PLAYER_AT, owned, swing, tick, tree, world};

const ARROW: &str = "Forager.arrow";
const SKELETON_WALL: &str = "objSkellieCollision";

fn thing(id: u32, name: &str, position: Vec2) -> Object {
    Object {
        name: name.to_owned(),
        kind: crate::Kind::Other,
        solid: false,
        ..tree(id, position)
    }
}

fn idle(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        tick(world, &BTreeMap::new());
    }
}

fn hold_gear(world: &mut World, category: &str, item: &str) {
    world.set_gear(category, item);
    world.set_toolbar(Toolbar {
        gear: vec![category.to_owned()],
        items: Vec::new(),
        selected: 0,
    });
}

fn hp(world: &World, id: PlayerId) -> u8 {
    world.player(id).unwrap().fighter.hp
}

#[test]
fn a_necro_rod_raises_skeletons_that_turn_on_their_master() {
    let (mut world, id) = world(Vec::new());
    let aim = PLAYER_AT + vec2(100.0, 0.0);

    hold_gear(&mut world, "Forager.NecroRod", "Forager.necrorod");

    // A new rod holds half of what it needs.
    tick(&mut world, &swing(id, aim));
    assert!(world.enemies().is_empty());

    idle(&mut world, 200);
    tick(&mut world, &swing(id, aim));
    assert_eq!(world.enemies().len(), 1);
    assert_eq!(world.enemies()[0].species, Species::Skeleton);

    assert!((0..900).any(|_| {
        idle(&mut world, 1);

        hp(&world, id) < 3
    }));
}

#[test]
fn a_bow_that_is_slackened_looses_nothing() {
    let (mut world, id) = world(Vec::new());
    let aim = PLAYER_AT + vec2(100.0, 0.0);
    let mut inventory = world.inventory().clone();

    assert!(inventory.add(ARROW, 2));
    world.set_inventory(inventory);
    hold_gear(&mut world, "Forager.Bow", "Forager.slimebow");

    for _ in 0..40 {
        tick(&mut world, &swing(id, aim));
    }

    world.slacken(id);
    tick(&mut world, &BTreeMap::new());

    assert!(world.scene().shots.is_empty());
    assert_eq!(world.stock(ARROW), 2);
}

#[test]
fn markers_stop_skeletons_and_nothing_else_until_a_player_comes_near() {
    let marker = Object {
        extent: Area {
            min: vec2(-4.0, -40.0),
            max: vec2(4.0, 40.0),
        },
        ..thing(0, SKELETON_WALL, PLAYER_AT + vec2(60.0, 0.0))
    };
    let (mut world, id) = world(vec![marker]);

    // Its body walks through what only skeletons mind.
    idle(&mut world, 1);
    assert_eq!(world.map().objects().len(), 1);

    world.place(id, PLAYER_AT + vec2(40.0, 0.0));
    idle(&mut world, 1);
    assert!(world.map().objects().is_empty());
}

#[test]
fn a_burning_chest_stays_shut() {
    let mut chest = thing(0, CHEST_SMALL, PLAYER_AT + vec2(16.0, 0.0));

    chest.riddle.burn = 1;

    let (mut world, id) = world(vec![chest]);

    world.use_object(id, 0);

    assert_eq!(world.map().objects().len(), 1);
    assert_eq!(owned(&world, crate::COIN), 0);
}
