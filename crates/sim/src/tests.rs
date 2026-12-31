use std::collections::BTreeMap;

use super::{Vec2, World, vec2};

#[test]
fn input_moves_only_its_own_player() {
    let mut world = World::new(vec2(100.0, 100.0));
    let first = world.join(vec2(50.0, 50.0));
    let second = world.join(vec2(20.0, 20.0));

    world.step(&BTreeMap::from([(first, vec2(1.0, 0.0))]));

    assert!(world.player(first).unwrap().position.x > 50.0);
    assert_eq!(world.player(second).unwrap().position, vec2(20.0, 20.0));
}

#[test]
fn joining_outside_the_world_lands_inside() {
    let mut world = World::new(vec2(100.0, 100.0));
    let id = world.join(vec2(-5.0, 500.0));

    assert_eq!(world.player(id).unwrap().position, vec2(0.0, 100.0));
}

#[test]
fn ids_are_not_reused() {
    let mut world = World::new(Vec2::ONE);
    let first = world.join(Vec2::ZERO);

    world.leave(first);

    assert_ne!(world.join(Vec2::ZERO), first);
    assert!(world.player(first).is_none());
}
