use crate::{
    Area, Inventory, Kind, MAP_TILES, Map, Object, PlayerId, Progress, SKILL_HIDDEN, SKILL_OPEN,
    Tile, Upkeep, Vec2, Vitals, World, vec2,
};

use super::gathering::BODY;

/// The land a game starts on, and its first tile.
const HOME: (usize, usize) = (3, 3);
/// In the middle of the home land, clear of the tiles the tests build on.
const PLAYER_AT: Vec2 = vec2(680.0, 680.0);
const WOOD: &str = "Forager.wood";
const STONE: &str = "Forager.stone";
const SLOTS: usize = 16;

fn thing(name: &str, kind: Kind, solid: bool, half: f32) -> Object {
    Object {
        silhouette: None,
        id: 0,
        name: name.to_owned(),
        sprite: None,
        frame: 0,
        position: Vec2::ZERO,
        health: 1.0,
        kind,
        extent: Area {
            min: Vec2::splat(-half),
            max: Vec2::splat(half),
        },
        solid,
        job: None,
        storage: Vec::new(),
        locks: Vec::new(),
        door: None,
        hidden: false,
        riddle: Default::default(),
        upkeep: Upkeep::default(),
        xp: 0,
        max_health: 0,
        structure: None,
    }
}

/// The home land of a new game on open water, with rich players on it.
fn island() -> (World, PlayerId) {
    let mut tiles = vec![Tile::default(); MAP_TILES * MAP_TILES];

    for column in 36..48 {
        for row in 36..48 {
            tiles[column * MAP_TILES + row].ground = 1;
        }
    }

    let mut world = World::new(Map::overworld(tiles, &[], Vec::new()).unwrap());

    world.set_body(BODY);
    world.set_prototypes(vec![
        thing("objFurnace", Kind::Other, true, 15.0),
        thing("objBridge", Kind::Other, false, 8.0),
        thing("objTorch", Kind::Other, true, 7.0),
        thing("objVault", Kind::Other, true, 15.0),
        thing("objBush", Kind::Plant, false, 6.0),
        thing("objRock", Kind::Resource, true, 6.0),
        thing("objTree", Kind::Resource, true, 6.0),
    ]);

    let mut progress = Progress {
        lands: Progress::land_bit(HOME.0, HOME.1),
        ..Progress::default()
    };

    progress.structures.insert(20);
    world.set_progress(progress);

    let mut inventory = Inventory::empty(SLOTS);

    inventory.coins = 1000.0;

    for item in [WOOD, STONE] {
        assert!(inventory.add(item, 200));
    }

    world.set_inventory(inventory);

    let id = world.join(PLAYER_AT);

    (world, id)
}

#[test]
fn a_skill_costs_a_point_and_opens_its_neighbours() {
    let (mut world, _) = island();

    // No point yet.
    assert!(!world.learn(0));

    world.set_vitals(Vitals {
        points: 2,
        ..Vitals::default()
    });

    // Hidden.
    assert!(!world.learn(1));
    assert!(world.learn(0));
    assert!(!world.learn(0));
    assert_eq!(world.progress().skills[1], SKILL_OPEN);
    assert_eq!(world.progress().skills[5], SKILL_HIDDEN);
    assert!(world.learn(1));

    assert!(world.progress().structures.contains(&30));
    assert_eq!(world.progress().learned, 2);
    assert_eq!(world.vitals().points, 0);
}

#[test]
fn gathering_and_economy_give_slots_and_coins_at_once() {
    let (mut world, _) = island();

    world.set_vitals(Vitals {
        points: 3,
        ..Vitals::default()
    });

    assert!(world.learn(16));
    assert_eq!(world.inventory().coins, 1040.0);
    assert!(world.learn(32));
    assert!(world.learn(33));
    assert_eq!(world.inventory().slots.len(), SLOTS + 4);
}
