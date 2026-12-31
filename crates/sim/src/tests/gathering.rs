use std::collections::BTreeMap;

use crate::{
    Area, COIN, Change, Command, DAMAGE, Inventory, Kind, MAP_TILES, Map, Object, PlayerId, REACH,
    SWING_SECONDS, TICK, Tile, Vec2, World, vec2,
};

const PLAYER_AT: Vec2 = vec2(100.0, 100.0);
/// Just east of the player.
const TREE_AT: Vec2 = vec2(116.0, 100.0);
const SLOTS: usize = 2;
const BODY: Area = Area {
    min: vec2(-4.0, -3.0),
    max: vec2(4.0, 3.0),
};

fn tree(id: u32, position: Vec2) -> Object {
    Object {
        id,
        name: "objTree".to_owned(),
        sprite: None,
        frame: 0,
        position,
        health: DAMAGE * 2.0,
        kind: Kind::Resource,
        extent: Area {
            min: vec2(-5.0, -5.0),
            max: vec2(5.0, 5.0),
        },
        solid: true,
    }
}

fn world(objects: Vec<Object>) -> (World, PlayerId) {
    let tiles = vec![
        Tile {
            ground: 1,
            detail: 0
        };
        MAP_TILES * MAP_TILES
    ];
    let mut world = World::new(Map::overworld(tiles, &[], objects).unwrap());

    world.set_body(BODY);
    world.set_inventory(Inventory::empty(SLOTS));

    let id = world.join(PLAYER_AT);

    (world, id)
}

fn swing(id: PlayerId, aim: Vec2) -> BTreeMap<PlayerId, Command> {
    BTreeMap::from([(
        id,
        Command {
            direction: Vec2::ZERO,
            swing: Some(aim),
        },
    )])
}

/// Long enough for one more swing.
fn wait(world: &mut World) {
    for _ in 0..=(SWING_SECONDS / TICK) as usize {
        world.gather(&BTreeMap::new());
    }
}

#[test]
fn a_tree_falls_after_enough_swings_and_its_wood_is_picked_up() {
    let (mut world, id) = world(vec![tree(0, TREE_AT)]);

    world.gather(&swing(id, TREE_AT));
    assert_eq!(world.take_changes(), [Change::Struck(0)]);

    wait(&mut world);
    world.gather(&swing(id, TREE_AT));

    assert!(world.map().objects().is_empty());
    assert!(world.drops().is_empty());
    assert_eq!(
        world.inventory().slots[0],
        Some(("Forager.wood".to_owned(), 3))
    );
}

#[test]
fn holding_the_button_does_not_swing_faster() {
    let (mut world, id) = world(vec![tree(0, TREE_AT)]);

    world.gather(&swing(id, TREE_AT));
    world.gather(&swing(id, TREE_AT));

    assert_eq!(world.map().objects()[0].health, DAMAGE);
}

#[test]
fn nothing_out_of_reach_or_away_from_the_aim_is_hit() {
    let far = PLAYER_AT + vec2(REACH + 40.0, 0.0);
    let (mut world, id) = world(vec![tree(0, far), tree(1, TREE_AT)]);

    // Aimed at the far tree, and then far from the near one.
    world.gather(&swing(id, far));
    wait(&mut world);
    world.gather(&swing(id, PLAYER_AT - vec2(40.0, 0.0)));

    assert!(world.take_changes().is_empty());
}

#[test]
fn a_solid_tree_stops_a_player() {
    let (mut world, id) = world(vec![tree(0, TREE_AT)]);
    let right = BTreeMap::from([(
        id,
        Command {
            direction: Vec2::X,
            swing: None,
        },
    )]);

    for _ in 0..60 {
        world.step(&right);
    }

    let player = world.player(id).unwrap().position;

    assert!(player.x + BODY.max.x <= world.map().objects()[0].area().min.x);
    assert!(player.x > PLAYER_AT.x);
}

#[test]
fn a_full_inventory_leaves_the_item_and_changes_nothing() {
    let (mut world, _) = world(Vec::new());
    let mut full = Inventory::empty(1);

    assert!(full.add("Forager.stone", 1));
    world.set_inventory(full.clone());
    world.drop_item("Forager.wood".to_owned(), 1, PLAYER_AT);
    world.gather(&BTreeMap::new());

    assert_eq!(world.inventory(), &full);
    assert_eq!(world.drops().len(), 1);
}

#[test]
fn items_stack_and_coins_take_no_slot() {
    let mut inventory = Inventory::empty(1);

    assert!(inventory.add("Forager.wood", 2));
    assert!(inventory.add("Forager.wood", 3));
    assert!(inventory.add(COIN, 4));
    assert!(!inventory.add("Forager.stone", 1));

    assert_eq!(inventory.slots, [Some(("Forager.wood".to_owned(), 5))]);
    assert_eq!(inventory.coins, 4.0);
}

#[test]
fn a_mirror_follows_the_world_it_copies() {
    let (mut owner, id) = world(vec![tree(0, TREE_AT)]);
    let (mut mirror, _) = world(vec![tree(0, TREE_AT)]);

    owner.gather(&swing(id, TREE_AT));
    wait(&mut owner);
    owner.gather(&swing(id, TREE_AT));

    for change in owner.take_changes() {
        mirror.apply(change);
    }

    assert!(mirror.map().objects().is_empty());
    assert_eq!(mirror.drops(), owner.drops());
    assert_eq!(mirror.inventory(), owner.inventory());
}
