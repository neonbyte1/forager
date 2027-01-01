use std::collections::BTreeMap;

use crate::{
    Area, Change, IVec2, Inventory, Kind, Layouts, MAP_TILES, Map, Object, PlayerId, Progress,
    RAILROAD, SKILL_HIDDEN, SKILL_LEARNED, SKILL_OPEN, Tile, Upkeep, Vec2, Vitals, World, vec2,
};

use super::gathering::{BODY, swing, tick};

/// The land a game starts on, and its first tile.
const HOME: (usize, usize) = (3, 3);
const HOME_CORNER: IVec2 = IVec2::new(36, 36);
/// In the middle of the home land, clear of the tiles the tests build on.
const PLAYER_AT: Vec2 = vec2(680.0, 680.0);
const WOOD: &str = "Forager.wood";
const STONE: &str = "Forager.stone";
const BRIDGE: u8 = 11;
const FURNACE: u8 = 1;
const TORCH_ITEM: &str = "Forager.torch";
const SLOTS: usize = 16;

pub(super) fn layouts() -> Layouts {
    let block = "............\n".repeat(12);
    let text = vec![block; 54].join("#\n");

    Layouts::parse(&text, ["first", "second"]).unwrap()
}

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
    world.set_layouts(layouts());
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

fn cost_of(world: &World, structure: u8) -> Vec<(u16, u32)> {
    world.structure_cost(structure)
}

fn rest(world: &mut World) {
    for _ in 0..20 {
        tick(world, &BTreeMap::new());
    }
}

#[test]
fn land_costs_its_base_price_by_biome_and_less_with_colonization() {
    let (mut world, _) = island();

    // The desert land at column 5 is 4 times its base of 14.
    assert_eq!(world.land_price(5, 3), 140 * 4);
    assert_eq!(world.land_price(2, 3), 50);

    let mut progress = world.progress().clone();

    progress.skills[30] = SKILL_LEARNED;
    world.set_progress(progress);

    assert_eq!(world.land_price(2, 3), 35);
}

#[test]
fn only_lands_beside_an_owned_one_are_offered() {
    let (world, _) = island();
    let offered: Vec<(usize, usize)> = world
        .land_offers()
        .iter()
        .map(|offer| (offer.column, offer.row))
        .collect();

    assert_eq!(offered, [(2, 3), (3, 2), (3, 4), (4, 3)]);
}

#[test]
fn buying_a_land_takes_the_price_and_grounds_it() {
    let (mut world, id) = island();

    assert!(world.buy_land(id, 2, 3));

    assert_eq!(world.inventory().coins, 950.0);
    assert!(world.progress().owns_land(2, 3));
    assert_ne!(world.map().tile(30, 40).unwrap().ground, 0);
    assert!(
        world
            .take_changes()
            .iter()
            .any(|change| matches!(change, Change::Tiles(_)))
    );
    assert!(world.take_save_request());
}

#[test]
fn a_land_is_not_sold_for_too_little_or_from_within_or_away_from_the_others() {
    let (mut world, id) = island();

    assert!(!world.buy_land(id, 0, 0));
    assert!(!world.buy_land(id, HOME.0, HOME.1));

    world.place(id, vec2(2.5 * 192.0, 3.5 * 192.0));

    assert!(!world.buy_land(id, 2, 3));

    world.place(id, PLAYER_AT);
    world.set_inventory(Inventory::empty(SLOTS));

    assert!(!world.buy_land(id, 2, 3));
    assert!(!world.progress().owns_land(2, 3));
    assert_eq!(world.map().tile(30, 40).unwrap().ground, 0);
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

#[test]
fn building_takes_the_cost_and_makes_the_next_one_dearer() {
    let (mut world, id) = island();

    assert_eq!(cost_of(&world, FURNACE), [(1, 10)]);
    assert!(world.build(id, FURNACE, HOME_CORNER));

    assert_eq!(world.stock(STONE), 190);
    // 11.5 rounds to the even.
    assert_eq!(cost_of(&world, FURNACE), [(1, 12)]);

    let furnace = &world.map().objects()[0];

    assert_eq!(furnace.position, vec2(592.0, 592.0));
    assert_eq!(furnace.structure, Some(FURNACE));
    assert!(furnace.job.is_some());
    // Ten blows of the basic pickaxe.
    assert_eq!(furnace.health, 10.0);
}

#[test]
fn a_discount_skill_takes_a_quarter_of_the_base_cost() {
    let (mut world, _) = island();
    let mut progress = world.progress().clone();

    progress.skills[2] = SKILL_LEARNED;
    world.set_progress(progress);

    assert_eq!(cost_of(&world, FURNACE), [(1, 8)]);
}

#[test]
fn nothing_is_built_on_water_on_others_on_players_or_while_locked() {
    let (mut world, id) = island();
    let locked = 21;

    // Far outside, as a forged message could ask.
    assert!(!world.can_place(FURNACE, IVec2::MAX));
    // Half over water.
    assert!(!world.build(id, FURNACE, HOME_CORNER - IVec2::X));
    assert!(!world.build(id, locked, HOME_CORNER));
    // Over the player.
    assert!(!world.build(id, FURNACE, crate::cell(PLAYER_AT)));
    assert!(world.build(id, FURNACE, HOME_CORNER));
    rest(&mut world);
    // Over the furnace.
    assert!(!world.build(id, FURNACE, HOME_CORNER));
    assert_eq!(world.stock(STONE), 190);
}

#[test]
fn only_bridges_go_over_water() {
    let (mut world, id) = island();
    let water = IVec2::new(35, 40);

    assert!(!world.can_place(BRIDGE, HOME_CORNER));
    assert!(world.build(id, BRIDGE, water));
    assert!(world.map().bridged(water));
    assert!(!world.can_place(BRIDGE, water));
    assert_eq!(world.stock(WOOD), 196);
}

#[test]
fn a_demolished_structure_gives_back_what_was_paid() {
    let (mut world, id) = island();
    let corner = crate::cell(PLAYER_AT) + IVec2::new(1, -1);

    assert!(world.build(id, FURNACE, corner));
    rest(&mut world);

    // Ten blows.
    for _ in 0..600 {
        let aim = PLAYER_AT + vec2(20.0, 0.0);

        tick(&mut world, &swing(id, aim));

        if world.map().objects().is_empty() {
            break;
        }
    }

    assert!(world.map().objects().is_empty());

    let dropped: u32 = world
        .drops()
        .iter()
        .filter(|drop| drop.item == STONE)
        .map(|drop| drop.count)
        .sum();

    assert_eq!(dropped, 10);
    assert_eq!(world.progress().scaling[usize::from(FURNACE)], 1.0);
}

#[test]
fn a_repair_kit_mends_what_is_near_and_is_used_up() {
    let (mut world, id) = island();

    assert!(world.build(id, FURNACE, HOME_CORNER));

    let furnace = world.map().objects()[0].id;

    world.harm_structure(furnace, 4.0);

    assert!(!world.repair(id));
    assert_eq!(world.map().objects()[0].health, 6.0);

    let mut inventory = world.inventory().clone();

    assert!(inventory.add("Forager.repairkit", 1));
    world.set_inventory(inventory);

    assert!(world.repair(id));
    assert_eq!(world.map().objects()[0].health, 10.0);
    assert_eq!(world.stock("Forager.repairkit"), 0);
}

#[test]
fn a_torch_put_down_comes_back_when_broken() {
    let (mut world, id) = island();
    let mut inventory = Inventory::empty(SLOTS);

    assert!(inventory.add(TORCH_ITEM, 1));
    world.set_inventory(inventory);
    world.place_held(id, PLAYER_AT, PLAYER_AT + vec2(24.0, 0.0), TORCH_ITEM);

    assert_eq!(world.stock(TORCH_ITEM), 0);

    let torch = world.map().objects()[0].id;

    world.harm_structure(torch, f32::INFINITY);

    assert!(world.drops().iter().any(|drop| drop.item == TORCH_ITEM));
}

#[test]
fn a_floor_is_laid_on_bare_ground_only_and_a_pickaxe_takes_it_up() {
    let (mut world, id) = island();
    let mut inventory = Inventory::empty(SLOTS);
    let aim = PLAYER_AT + vec2(20.0, 0.0);

    assert!(inventory.add("Forager.railroad", 2));
    world.set_inventory(inventory);
    world.place_held(id, PLAYER_AT, aim, "Forager.railroad");
    world.place_held(id, PLAYER_AT, aim, "Forager.railroad");

    assert_eq!(world.map().floor_at(crate::cell(aim)), Some(RAILROAD));
    assert_eq!(world.stock("Forager.railroad"), 1);

    tick(&mut world, &swing(id, aim));

    assert_eq!(world.map().floor_at(crate::cell(aim)), None);
    assert!(
        world
            .drops()
            .iter()
            .any(|drop| drop.item == "Forager.railroad")
    );
}

#[test]
fn natural_things_appear_only_on_owned_land_and_stop_at_the_cap() {
    let (mut world, _) = island();

    for _ in 0..60_000 {
        world.gather(&BTreeMap::new());
    }

    let naturals: Vec<&Object> = world
        .map()
        .objects()
        .iter()
        .filter(|object| object.kind == Kind::Resource)
        .collect();

    assert_eq!(naturals.len(), 24);
    assert!(naturals.iter().all(|object| {
        let home = Area {
            min: vec2(576.0, 576.0),
            max: vec2(769.0, 769.0),
        };

        home.contains(object.position) && object.position.distance(PLAYER_AT) >= 40.0
    }));
}

#[test]
fn a_planted_crop_grows_a_picture_at_a_time() {
    let (mut world, _) = island();

    world.spawn("objBush", vec2(640.0, 640.0), 0);

    let bush = world.map().objects()[0].id;

    assert!(world.grows(bush));

    // Two minutes a picture.
    for _ in 0..7200 {
        tick(&mut world, &BTreeMap::new());
    }

    assert_eq!(world.map().objects()[0].frame, 1);
}
