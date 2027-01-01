use std::collections::BTreeMap;

use crate::{BED, Clock, Leniency, Object, PlayerId, TILE, World, buff, vec2};

use super::gathering::{PLAYER_AT, TREE_AT, swing, tick, tree, world};

const NIGHT: u8 = 3;
const DAY: u8 = 1;
const BED_ID: u32 = 1;
const BEET_ID: u32 = 2;
const BEET_HEALTH: u32 = 6;

fn bed() -> Object {
    Object {
        name: BED.to_owned(),
        structure: Some(32),
        health: 10.0,
        ..tree(BED_ID, TREE_AT)
    }
}

fn beet() -> Object {
    Object {
        name: "objGiantBeet".to_owned(),
        health: BEET_HEALTH as f32,
        max_health: BEET_HEALTH,
        ..tree(BEET_ID, TREE_AT)
    }
}

fn at_night(objects: Vec<Object>) -> (World, PlayerId) {
    let (mut world, id) = world(objects);

    world.set_clock(Clock::new(NIGHT, 0).unwrap());

    (world, id)
}

fn health(world: &World, object: u32) -> Option<f32> {
    world
        .map()
        .objects()
        .iter()
        .find(|found| found.id == object)
        .map(|found| found.health)
}

fn idle(world: &mut World, ticks: usize) {
    for _ in 0..ticks {
        tick(world, &BTreeMap::new());
    }
}

#[test]
fn a_bed_takes_nobody_by_day() {
    let (mut world, id) = world(vec![bed()]);

    assert!(!world.use_object(id, BED_ID));
    assert!(!world.is_asleep(id));
}

#[test]
fn a_lone_sleeper_passes_the_night_and_gets_up_where_they_lay_down() {
    let (mut world, id) = at_night(vec![bed()]);

    assert!(world.use_object(id, BED_ID));
    assert_eq!(world.player(id).unwrap().position, TREE_AT);
    assert!(!world.prepare_save(id, true), "nothing is saved in bed");

    // Four minutes of night and dawn go by in a thirty-fifth.
    idle(&mut world, 420);

    assert_eq!(world.clock().state(), DAY);
    assert!(!world.is_asleep(id));
    assert_eq!(world.player(id).unwrap().position, PLAYER_AT);
    assert!(world.prepare_save(id, true));
}

#[test]
fn one_sleeper_among_the_waking_does_not_hurry_the_night() {
    let (mut world, id) = at_night(vec![bed()]);

    world.join(PLAYER_AT);
    assert!(world.use_object(id, BED_ID));
    idle(&mut world, 60);

    assert_eq!((world.clock().state(), world.clock().timer()), (NIGHT, 60));
}

#[test]
fn a_giant_beet_loses_one_health_a_blow_and_grows_back_only_when_let_alone() {
    let (mut world, id) = world(vec![beet()]);
    let one_less = BEET_HEALTH as f32 - 1.0;

    world.set_gear("Forager.Pickaxe", "Forager.crystalpickaxe");
    tick(&mut world, &swing(id, TREE_AT));
    assert_eq!(health(&world, BEET_ID), Some(one_less));

    idle(&mut world, 500);
    assert_eq!(health(&world, BEET_ID), Some(one_less), "too soon");

    idle(&mut world, 200);
    assert!(health(&world, BEET_ID).unwrap() > one_less);
}

#[test]
fn only_the_venomous_poison_what_they_stand_by() {
    for (venomous, hurt) in [(false, false), (true, true)] {
        let (mut world, _) = world(vec![tree(BEET_ID, PLAYER_AT + vec2(TILE, 0.0))]);

        if venomous {
            world.grant(buff::VENOMOUS, 60);
        }

        idle(&mut world, 30);

        assert_eq!(health(&world, BEET_ID).unwrap() < 2.0, hurt);
    }
}

#[test]
fn live_spikes_hold_a_save_back_and_a_trap_of_ones_own_is_taken_apart() {
    let spikes = |built| Object {
        name: "objSpikes".to_owned(),
        structure: built,
        solid: false,
        ..tree(BEET_ID, PLAYER_AT)
    };
    let (mut of_natural, id) = world(vec![spikes(None)]);

    assert!(!of_natural.prepare_save(id, true));

    let (mut world_of_built, id) = world(vec![spikes(Some(42))]);

    assert!(world_of_built.prepare_save(id, true));
    assert!(health(&world_of_built, BEET_ID).is_none());
}

#[test]
fn invulnerable_animals_take_no_harm() {
    let cow = Object {
        name: "objCow".to_owned(),
        solid: false,
        ..tree(BEET_ID, TREE_AT)
    };

    for lenient in [false, true] {
        let (mut world, id) = world(vec![cow.clone()]);

        world.set_leniency(Leniency {
            animals: lenient,
            ..Leniency::default()
        });
        tick(&mut world, &swing(id, TREE_AT));

        let whole = health(&world, BEET_ID) == Some(cow.health);

        assert_eq!(whole, lenient);
    }
}

#[test]
fn a_venomous_bolt_poisons_what_it_flies_through_and_goes_on() {
    // Both farther off than the venomous reach on their own.
    let first = tree(BEET_ID, PLAYER_AT + vec2(64.0, 0.0));
    let second = tree(BED_ID, PLAYER_AT + vec2(96.0, 0.0));
    let (mut world, id) = world(vec![first, second]);

    world.grant(buff::VENOMOUS, 60);
    world.spit_venom(id, PLAYER_AT, vec2(1.0, 0.0));
    idle(&mut world, 120);

    // Both are bitten: the bolt did not end in the first.
    assert!(health(&world, BEET_ID).is_none_or(|health| health < 2.0));
    assert!(health(&world, BED_ID).is_none_or(|health| health < 2.0));
}
