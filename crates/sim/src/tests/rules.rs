use std::collections::BTreeMap;

use crate::{
    ALTAR, Area, CHEST_SMALL, Object, PlayerId, RAINBOW, Species, TILE, Toolbar, Vec2, World, vec2,
};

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
fn a_blood_altar_takes_a_heart_for_one_of_its_boons() {
    let (mut world, id) = world(vec![thing(0, ALTAR, PLAYER_AT + vec2(16.0, 0.0))]);

    assert!(world.use_object(id, 0));

    let offer = world.map().objects()[0].upkeep.offer.expect("two boons");

    assert!(world.choose_boon(id, 0, offer[0]));
    assert_eq!(world.vitals().max_hp, 2);
    assert_eq!(hp(&world, id), 2);
    assert!(world.take_save_request());
    // It stays for another time.
    assert_eq!(world.map().objects()[0].name, ALTAR);
    assert!(world.map().objects()[0].upkeep.offer.is_none());
}

#[test]
fn lost_mushrooms_come_back_round_the_rainbow() {
    let (mut world, _) = world(vec![thing(0, RAINBOW, PLAYER_AT + vec2(200.0, 0.0))]);

    world.set_prototypes(vec![thing(0, crate::MUSHROOM, Vec2::ZERO)]);
    idle(&mut world, 1);

    let mut colours: Vec<u8> = world
        .map()
        .objects()
        .iter()
        .filter(|object| object.name == crate::MUSHROOM)
        .map(|object| object.frame)
        .collect();

    colours.sort_unstable();
    assert_eq!(colours, [0, 1, 2, 3, 4, 5]);
}

#[test]
fn small_chests_of_the_desert_hold_an_orb_and_those_of_a_volcano_burn() {
    let side = crate::LAND_TILES as f32 * TILE;
    let overworld = Vec2::splat(side * 7.0);
    let land = |biome| {
        (0..7 * 7)
            .map(|number| (number % 7, number / 7))
            .find(|&(x, y)| crate::Biome::of_land(x, y) == biome)
            .map(|(x, y)| (vec2(x as f32, y as f32) + 0.5) * side)
            .expect("every biome has a land")
    };
    let weathered = |biome| {
        let mut chest = thing(0, CHEST_SMALL, land(biome));

        crate::weather_chest(&mut chest, overworld);

        chest
    };

    assert_eq!(
        weathered(crate::Biome::Desert).sprite.as_deref(),
        Some("sprTreasureChestSkull")
    );
    assert!(weathered(crate::Biome::Volcano).riddle.burn > 0);
    assert_eq!(weathered(crate::Biome::Grass).riddle.burn, 0);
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
