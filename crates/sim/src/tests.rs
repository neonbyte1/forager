use std::collections::BTreeMap;

use super::{Command, MAP_TILES, Map, TILE, Tile, Vec2, World, vec2};

#[test]
fn input_moves_only_its_own_player() {
    let mut world = World::new(Map::open(vec2(100.0, 100.0)));
    let first = world.join(vec2(50.0, 50.0));
    let second = world.join(vec2(20.0, 20.0));

    world.step(&BTreeMap::from([(first, walk(1.0, 0.0))]));

    assert!(world.player(first).unwrap().position.x > 50.0);
    assert_eq!(world.player(second).unwrap().position, vec2(20.0, 20.0));
}

#[test]
fn joining_outside_the_world_lands_inside() {
    let mut world = World::new(Map::open(vec2(100.0, 100.0)));
    let id = world.join(vec2(-5.0, 500.0));

    assert_eq!(world.player(id).unwrap().position, vec2(0.0, 100.0));
}

#[test]
fn ids_are_not_reused() {
    let mut world = World::new(Map::open(Vec2::ONE));
    let first = world.join(Vec2::ZERO);

    world.leave(first);

    assert_ne!(world.join(Vec2::ZERO), first);
    assert!(world.player(first).is_none());
}

/// Land only in the first column of tiles, with one bridge east of its first tile.
fn shore() -> Map {
    let mut tiles = vec![Tile::default(); MAP_TILES * MAP_TILES];

    for tile in &mut tiles[..MAP_TILES] {
        tile.ground = 1;
    }

    Map::overworld(tiles, &[vec2(TILE * 1.5, TILE * 0.5)], Vec::new()).unwrap()
}

#[test]
fn water_stops_a_player_who_slides_along_the_shore() {
    let mut world = World::new(shore());
    let start = vec2(TILE - 0.1, TILE * 3.0);
    let id = world.join(start);

    world.step(&BTreeMap::from([(id, walk(1.0, 1.0))]));

    let position = world.player(id).unwrap().position;

    assert_eq!(position.x, start.x);
    assert!(position.y > start.y);
}

#[test]
fn a_bridge_carries_a_player_over_water() {
    let mut world = World::new(shore());
    let id = world.join(vec2(TILE - 0.1, TILE * 0.5));

    world.step(&BTreeMap::from([(id, walk(1.0, 0.0))]));

    assert!(world.player(id).unwrap().position.x > TILE);
}

#[test]
fn a_player_on_water_can_still_get_out() {
    let mut world = World::new(shore());
    let start = vec2(TILE * 5.0, TILE * 5.0);
    let id = world.join(start);

    world.step(&BTreeMap::from([(id, walk(-1.0, 0.0))]));

    assert!(world.player(id).unwrap().position.x < start.x);
}

#[test]
fn refuses_an_overworld_of_the_wrong_size() {
    let tiles = vec![Tile::default(); MAP_TILES * MAP_TILES - 1];

    assert!(Map::overworld(tiles, &[], Vec::new()).is_none());
}

fn walk(x: f32, y: f32) -> Command {
    Command {
        direction: vec2(x, y),
        swing: None,
        pointer: None,
    }
}

mod automation;
mod combat;
mod dungeons;
pub(crate) mod gathering;
mod gear;
mod living;
mod modes;
mod parity;
mod progression;
mod puzzles;
mod rest;
mod rules;
mod sounds;
mod story;
