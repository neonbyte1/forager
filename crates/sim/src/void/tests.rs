use std::collections::BTreeMap;

use crate::story::feat;
use crate::tests::gathering::{tick, tree, world};
use crate::{
    LEVEL_TICKS, NOTHING, Object, PlayerId, TILE, VOID_CHEST, VOID_PORTAL, Vec2, World, cell, vec2,
};

const PORTAL_ID: u32 = 7;
const PORTAL_AT: Vec2 = vec2(116.0, 100.0);

fn portal() -> Object {
    Object {
        name: VOID_PORTAL.to_owned(),
        structure: Some(79),
        ..tree(PORTAL_ID, PORTAL_AT)
    }
}

fn prototype(name: &str) -> Object {
    Object {
        name: name.to_owned(),
        solid: false,
        ..tree(0, Vec2::ZERO)
    }
}

fn beside_portal() -> (World, PlayerId) {
    let (mut world, id) = world(vec![portal(), tree(8, vec2(300.0, 300.0))]);

    world.set_prototypes(vec![
        prototype(VOID_PORTAL),
        prototype(VOID_CHEST),
        prototype("objCrystal"),
        prototype("objVolcanoRock"),
    ]);

    (world, id)
}

fn descend(world: &mut World, id: PlayerId) {
    assert!(world.use_object(id, PORTAL_ID));
    world.travel();
}

fn level(world: &World) -> u32 {
    world.void_view().map_or(0, |run| run.level)
}

/// Beats every enemy and walks into the next portal.
fn go_deeper(world: &mut World, id: PlayerId) {
    world.arena.scene.enemies.clear();
    tick(world, &BTreeMap::new());

    let next = world
        .map()
        .objects()
        .iter()
        .find(|object| object.name == VOID_PORTAL)
        .map(|object| (object.id, object.position))
        .expect("a cleared level has a portal");

    world.place(id, next.1);
    assert!(world.use_object(id, next.0));
    world.travel();
}

#[test]
fn a_portal_takes_the_players_down_only_once_the_owner_has_saved() {
    let (mut world, id) = beside_portal();

    assert!(world.use_object(id, PORTAL_ID));

    assert!(world.travel_pending());
    assert!(world.take_save_request());
    assert!(!world.in_void(), "gone before the save");

    world.travel();

    assert!(world.in_void());
    assert_eq!(level(&world), 1);
    assert!(!world.enemies().is_empty());
    assert!(world.land_offers().is_empty());

    let at = world.player(id).unwrap().position;

    assert!(world.map().walkable(at), "{at} is not floor");
    assert!(world.map().objects().iter().all(|object| object.id != 8));
}

#[test]
fn a_level_counts_down_only_while_enemies_are_left() {
    let (mut world, id) = beside_portal();

    descend(&mut world, id);
    tick(&mut world, &BTreeMap::new());

    assert_eq!(world.void_view().unwrap().left, LEVEL_TICKS - 1);

    world.arena.scene.enemies.clear();
    tick(&mut world, &BTreeMap::new());

    let cleared = world.void_view().unwrap();

    tick(&mut world, &BTreeMap::new());

    assert!(cleared.prize.is_some());
    assert_eq!(world.void_view().unwrap().left, cleared.left);
}

#[test]
fn every_fifth_level_gives_a_chest_whose_stacks_grow_with_the_level() {
    let (mut world, id) = beside_portal();

    descend(&mut world, id);

    for _ in 1..5 {
        go_deeper(&mut world, id);
    }

    assert_eq!(level(&world), 5);
    tick(&mut world, &BTreeMap::new());
    assert!(world.feats().unlocked[usize::from(feat::VOID_5)]);
    assert!(!world.feats().unlocked[usize::from(feat::VOID_10)]);

    world.arena.scene.enemies.clear();
    tick(&mut world, &BTreeMap::new());

    let chest = world
        .map()
        .objects()
        .iter()
        .find(|object| object.name == VOID_CHEST)
        .map(|object| (object.id, object.position))
        .expect("a chest");

    world.place(id, chest.1);
    assert!(!world.use_object(id, chest.0), "it is still falling");

    for _ in 0..100 {
        tick(&mut world, &BTreeMap::new());
    }

    assert!(world.use_object(id, chest.0));

    for _ in 0..200 {
        tick(&mut world, &BTreeMap::new());
    }

    // Toxic sludge, five for each level.
    let sludge = crate::registry::key(312);
    let dropped: u32 = world
        .drops()
        .iter()
        .filter(|drop| drop.item == sludge)
        .map(|drop| drop.count)
        .sum();

    assert_eq!(dropped + world.stock(sludge), 25);
    assert!(
        world
            .map()
            .objects()
            .iter()
            .any(|object| object.name == VOID_PORTAL)
    );
}

#[test]
fn time_running_out_ends_the_run_and_leaving_restores_the_overworld() {
    let (mut world, id) = beside_portal();
    let before: Vec<Object> = world.map().objects().to_vec();

    descend(&mut world, id);
    world.leave_void();
    assert!(!world.travel_pending(), "left a run that is not over");

    world.arena.scene.void.as_mut().unwrap().left = 1;
    tick(&mut world, &BTreeMap::new());

    assert!(world.void_view().unwrap().over);

    world.leave_void();
    world.travel();

    assert!(!world.in_void());
    assert!(world.void_view().is_none());
    assert_eq!(world.map().objects(), before);
    assert!(world.clock().is_night());
}

#[test]
fn dying_in_the_void_ends_the_run_and_one_comes_back_with_a_heart() {
    let (mut world, id) = beside_portal();

    descend(&mut world, id);
    world.arena.scene.enemies.truncate(1);

    for _ in 0..10 {
        world.players.get_mut(&id).unwrap().fighter.safe = 0;
        world.wound(id, 10, false);
    }

    tick(&mut world, &BTreeMap::new());
    assert!(world.void_view().unwrap().over);

    for _ in 0..400 {
        tick(&mut world, &BTreeMap::new());
    }

    assert!(world.player(id).unwrap().fighter.dead > 0, "came round");

    world.leave_void();
    world.travel();

    let fighter = &world.player(id).unwrap().fighter;

    assert_eq!((fighter.hp, fighter.dead), (1, 0));
}

#[test]
fn only_the_owner_of_an_obliterator_takes_a_portal_up() {
    let (mut world, _) = beside_portal();

    world.take_portal_up(PORTAL_ID, PORTAL_AT);
    assert!(
        world
            .map()
            .objects()
            .iter()
            .any(|object| object.id == PORTAL_ID)
    );

    world.set_gear("Forager.Obliterator", crate::registry::key(194));
    world.take_portal_up(PORTAL_ID, PORTAL_AT);

    assert!(
        world
            .map()
            .objects()
            .iter()
            .all(|object| object.id != PORTAL_ID)
    );
    assert_eq!(
        world.drops()[0].item,
        crate::registry::key(219),
        "not {NOTHING}"
    );
}

#[test]
fn the_floor_of_a_level_keeps_within_its_field() {
    let (mut world, id) = beside_portal();

    descend(&mut world, id);

    let far = cell(vec2(TILE * 62.0, TILE * 62.0));

    assert_eq!(world.map().tile_at(far).ground, 0);
    assert!(!world.map().walkable(vec2(TILE * 70.0, TILE * 70.0)));
}

#[test]
fn leaving_puts_everybody_back_where_they_left_from() {
    let (mut world, id) = beside_portal();
    let first = world.player(id).unwrap().position;
    let apart = vec2(300.0, 200.0);
    let other = world.join(apart);

    descend(&mut world, id);
    world.place(id, vec2(10.0, 10.0));
    world.place(other, vec2(20.0, 20.0));

    let late = world.join(vec2(30.0, 30.0));

    world.arena.scene.void.as_mut().unwrap().left = 1;
    tick(&mut world, &BTreeMap::new());
    world.leave_void();
    world.travel();

    assert_eq!(world.player(id).unwrap().position, first);
    assert_eq!(world.player(other).unwrap().position, apart);
    assert_eq!(world.player(late).unwrap().position, first);
}
