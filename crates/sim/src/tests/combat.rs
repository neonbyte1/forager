use std::collections::{BTreeMap, BTreeSet};

use crate::{
    Area, Character, Clock, Command, Enemy, Impact, Inventory, Kind, MAP_TILES, Map, Mask, Object,
    PlayerId, Pose, Progress, Room, ShotKind, Silhouette, Species, Tile, Toolbar, Upkeep, Vec2,
    World, vec2,
};

use super::gathering::{PLAYER_AT, swing, tick, tree, world};

const ARROW: &str = "Forager.arrow";
const NIGHT: u8 = 3;
const BOMB: &str = "Forager.bomb";
/// A dungeon's corner, clear of the overworld.
const ROOM_AT: Vec2 = vec2(2000.0, 0.0);
const EXTENT: Area = Area {
    min: vec2(-5.0, -8.0),
    max: vec2(5.0, 2.0),
};

fn foe(id: u32, species: Species, position: Vec2) -> Object {
    Object {
        silhouette: None,
        id,
        name: species.object_name().to_owned(),
        sprite: None,
        frame: 0,
        position,
        health: species.stats().health,
        kind: Kind::Other,
        extent: EXTENT,
        solid: false,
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

fn wall(id: u32, position: Vec2, half: Vec2) -> Object {
    Object {
        name: "parSolid".to_owned(),
        extent: Area {
            min: -half,
            max: half,
        },
        solid: true,
        ..foe(id, Species::Spikes, position)
    }
}

/// Skeletons of the overworld go back into the ground by day.
fn after_dark(mut world: World) -> World {
    world.set_clock(Clock::new(NIGHT, 0).unwrap());

    world
}

fn against(species: Species, away: f32) -> (World, PlayerId) {
    let (world, id) = world(vec![foe(0, species, PLAYER_AT + vec2(away, 0.0))]);

    (after_dark(world), id)
}

/// Puts a piece of gear in hand.
fn wielding(world: &mut World, category: &str, item: &str) {
    world.set_gear(category, item);
    world.set_toolbar(Toolbar {
        gear: vec![category.to_owned()],
        items: Vec::new(),
        selected: 0,
    });
}

fn carrying(world: &mut World, item: &str, count: u32) {
    let mut inventory = Inventory::empty(4);

    assert!(inventory.add(item, count));
    world.set_inventory(inventory);
}

fn idle(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        tick(world, &BTreeMap::new());
    }
}

/// Runs until the condition holds, which it has to within `ticks`.
fn until(world: &mut World, ticks: u32, done: impl Fn(&World) -> bool) -> u32 {
    (0..ticks)
        .find(|_| {
            tick(world, &BTreeMap::new());

            done(world)
        })
        .expect("never happened")
}

fn hold(world: &mut World, id: PlayerId, aim: Vec2, ticks: u32) {
    for _ in 0..ticks {
        tick(world, &swing(id, aim));
    }
}

fn hp(world: &World, id: PlayerId) -> u8 {
    world.player(id).unwrap().fighter.hp
}

fn count(world: &World, species: Species) -> usize {
    world
        .enemies()
        .iter()
        .filter(|enemy| enemy.species == species)
        .count()
}

fn only(world: &World) -> &Enemy {
    &world.enemies()[0]
}

#[test]
fn a_blow_leaves_a_player_safe_for_two_seconds() {
    let (mut world, id) = world(Vec::new());

    assert!(world.hurt_player(id, 1));
    assert!(!world.hurt_player(id, 1));
    assert_eq!(hp(&world, id), 2);
    assert_eq!(world.vitals().hp, 2);

    idle(&mut world, 119);
    assert!(!world.hurt_player(id, 1));
    idle(&mut world, 1);
    assert!(world.hurt_player(id, 1));
    assert_eq!(world.vitals().hp, 1);
}

#[test]
fn a_dead_player_returns_home_with_all_hearts_after_three_seconds() {
    let (mut world, id) = world(Vec::new());
    let guest = world.join(PLAYER_AT);

    world.place(guest, PLAYER_AT + vec2(200.0, 0.0));
    assert!(world.hurt_player(guest, 5));
    assert_eq!(hp(&world, guest), 0);
    assert_eq!(world.vitals().hp, 3, "the save's player is untouched");
    assert!(!world.hurt_player(guest, 1));

    let walk = BTreeMap::from([(
        guest,
        Command {
            direction: Vec2::X,
            swing: None,
            pointer: None,
        },
    )]);

    tick(&mut world, &walk);
    assert_eq!(
        world.player(guest).unwrap().position,
        PLAYER_AT + vec2(200.0, 0.0)
    );

    idle(&mut world, 179);

    assert_eq!(hp(&world, guest), 3);
    assert_eq!(world.player(guest).unwrap().position, PLAYER_AT);
    assert_eq!(world.deaths(), 1);
    assert_eq!(hp(&world, id), 3);
}

#[test]
fn a_roll_dashes_ahead_and_wards_off_blows_for_a_moment() {
    let (mut world, id) = world(Vec::new());

    world.roll(id, None);
    assert!(!world.hurt_player(id, 1));

    let speed = world.character().max_speed;

    tick(&mut world, &BTreeMap::new());

    let moved = world.player(id).unwrap().position.x - PLAYER_AT.x;

    assert!(moved > speed * 3.0);
    idle(&mut world, 30);
    assert!(world.hurt_player(id, 1));

    let rolled = world.player(id).unwrap().position;

    // It has to rest before the next.
    world.roll(id, None);
    tick(&mut world, &BTreeMap::new());
    assert_eq!(world.player(id).unwrap().position, rolled);
}

#[test]
fn a_sword_kills_what_stands_in_front_and_brings_loot_and_experience() {
    let (world, id) = world(vec![
        foe(0, Species::Skeleton, PLAYER_AT + vec2(24.0, 0.0)),
        foe(1, Species::Skeleton, PLAYER_AT - vec2(40.0, 0.0)),
    ]);
    let mut world = after_dark(world);

    wielding(&mut world, "Forager.Sword", "Forager.demonsword");
    tick(&mut world, &swing(id, PLAYER_AT + vec2(30.0, 0.0)));
    assert_eq!(world.enemies()[0].health, 2.5);
    assert_eq!(world.enemies()[1].health, 6.0, "behind the player");

    idle(&mut world, 30);
    world.set_vitals(Default::default());

    // Far enough that the first one is still in the box.
    let first = only(&world).position;

    world.place(id, first - vec2(24.0, 0.0));
    tick(&mut world, &swing(id, first));

    assert_eq!(count(&world, Species::Skeleton), 1);
    assert_eq!(world.vitals().experience, 6.0);
    assert!(
        world.drops().iter().any(|drop| drop.item == "Forager.bone")
            || world.stock("Forager.bone") > 0
    );
    assert!(
        world.drops().iter().any(|drop| drop.item == "Forager.coin")
            || world.inventory().coins > 0.0,
        "a golden sword or better shakes coins loose"
    );
}

#[test]
fn a_pickaxe_swing_hits_an_enemy_within_reach_only() {
    let (mut world, id) = against(Species::Skeleton, 20.0);
    let aim = only(&world).position;

    tick(&mut world, &swing(id, aim));
    assert_eq!(only(&world).health, 5.0);
    assert!(world.vitals().energy < world.vitals().max_energy);

    let (mut world, id) = against(Species::Skeleton, 60.0);
    let aim = only(&world).position;

    tick(&mut world, &swing(id, aim));
    assert_eq!(only(&world).health, 6.0);
}

#[test]
fn an_arrow_flies_after_a_full_draw_and_costs_one_arrow() {
    let (mut world, id) = against(Species::Demon, 80.0);
    let aim = only(&world).position - vec2(0.0, 3.0);

    wielding(&mut world, "Forager.Bow", "Forager.slimebow");
    carrying(&mut world, ARROW, 2);

    hold(&mut world, id, aim, 29);
    tick(&mut world, &BTreeMap::new());
    assert!(world.scene().shots.is_empty(), "let go too early");
    assert_eq!(world.stock(ARROW), 2);

    hold(&mut world, id, aim, 30);
    tick(&mut world, &BTreeMap::new());
    assert_eq!(world.scene().shots.len(), 1);
    assert_eq!(world.stock(ARROW), 1);

    until(&mut world, 30, |world| only(world).health < 24.0);
    assert_eq!(only(&world).health, 21.0);

    // The bow rests for a second.
    hold(&mut world, id, aim, 20);
    tick(&mut world, &BTreeMap::new());
    assert_eq!(world.stock(ARROW), 1);
}

#[test]
fn the_archery_skill_looses_three_arrows_and_no_arrows_none() {
    let (mut world, id) = world(Vec::new());
    let aim = PLAYER_AT + vec2(100.0, 0.0);

    world.set_character(Character {
        skills: [40].into(),
        ..Character::default()
    });
    wielding(&mut world, "Forager.Bow", "Forager.slimebow");

    hold(&mut world, id, aim, 40);
    tick(&mut world, &BTreeMap::new());
    assert!(world.scene().shots.is_empty());

    carrying(&mut world, ARROW, 1);
    hold(&mut world, id, aim, 30);
    tick(&mut world, &BTreeMap::new());
    assert_eq!(world.scene().shots.len(), 3);
    assert_eq!(world.stock(ARROW), 0);
    assert!(
        world
            .impacts()
            .iter()
            .any(|impact| matches!(impact, Impact::Arrow { direction, .. } if direction.x > 0.9))
    );
}

#[test]
fn a_new_ice_rod_casts_at_once_and_freezes_what_it_hits() {
    let (mut world, id) = against(Species::Demon, 90.0);
    let aim = only(&world).position - vec2(0.0, 3.0);

    wielding(&mut world, "Forager.IceRod", "Forager.icerod");
    tick(&mut world, &swing(id, aim));
    assert_eq!(world.scene().shots.len(), 1);

    for _ in 0..200 {
        tick(&mut world, &swing(id, aim));

        if only(&world).frozen > 0 {
            break;
        }
    }

    assert!(only(&world).frozen > 0);
    assert_eq!(only(&world).health, 23.0);

    let at = only(&world).position;

    idle(&mut world, 30);
    assert_eq!(only(&world).position, at);
}

#[test]
fn an_ice_bolt_passes_what_grows_and_what_ice_breaks_and_meets_animals_first() {
    let thing = |id, name: &str, away: f32, kind: Kind| Object {
        name: name.to_owned(),
        kind,
        extent: EXTENT,
        ..foe(id, Species::Spikes, PLAYER_AT + vec2(away, 0.0))
    };
    let (mut world, id) = world(vec![
        thing(0, "objCotton", 40.0, Kind::Plant),
        Object {
            solid: true,
            ..thing(1, crate::dungeon::WALL, 60.0, Kind::Other)
        },
        // The tree comes first in the list and still gives way.
        thing(2, "objTree", 90.0, Kind::Resource),
        thing(3, "objCow", 90.0, Kind::Other),
    ]);
    let aim = PLAYER_AT + vec2(90.0, -3.0);

    wielding(&mut world, "Forager.IceRod", "Forager.icerod");

    for _ in 0..200 {
        tick(&mut world, &swing(id, aim));

        if world
            .map()
            .objects()
            .iter()
            .any(|object| object.riddle.frozen > 0)
        {
            break;
        }
    }

    let frozen: Vec<u32> = world
        .map()
        .objects()
        .iter()
        .filter(|object| object.riddle.frozen > 0)
        .map(|object| object.id)
        .collect();

    assert_eq!(frozen, [3]);
}

#[test]
fn a_fireball_explodes_on_what_it_meets() {
    let (mut world, id) = against(Species::ElectricSpikes, 70.0);
    let aim = only(&world).position - vec2(0.0, 3.0);

    wielding(&mut world, "Forager.FireRod", "Forager.firerod");
    hold(&mut world, id, aim, 185);
    until(&mut world, 120, |world| !world.scene().blasts.is_empty());
    assert!(only(&world).health <= 13.0);
}

#[test]
fn thunder_burns_along_its_beam_until_something_solid() {
    let (mut world, id) = world(vec![
        foe(0, Species::Watcher, PLAYER_AT + vec2(40.0, 0.0)),
        wall(1, PLAYER_AT + vec2(60.0, 0.0), vec2(4.0, 40.0)),
        foe(2, Species::Watcher, PLAYER_AT + vec2(90.0, 0.0)),
    ]);
    let aim = PLAYER_AT + vec2(100.0, 0.0);

    wielding(&mut world, "Forager.ThunderRod", "Forager.thunderrod");

    let (near, far) = (world.enemies()[0].health, world.enemies()[1].health);

    hold(&mut world, id, aim - vec2(0.0, 3.0), 20);

    assert!((near - world.enemies()[0].health - 20.0 * 0.3).abs() < 0.01);
    assert_eq!(world.enemies()[1].health, far);

    // The charge of a new rod lasts three seconds, and an emptied one locks.
    hold(&mut world, id, aim - vec2(0.0, 3.0), 170);
    assert!(world.scene().beams.is_empty());
}

#[test]
fn a_bomb_hurts_everything_around_it_once_its_fuse_is_out() {
    let (mut world, id) = world(vec![
        foe(0, Species::ElectricSpikes, PLAYER_AT + vec2(40.0, 0.0)),
        tree(1, PLAYER_AT - vec2(40.0, 0.0)),
    ]);

    carrying(&mut world, BOMB, 2);
    world.set_toolbar(Toolbar {
        gear: Vec::new(),
        items: vec![BOMB.to_owned()],
        selected: 0,
    });

    // Holding puts down only one.
    hold(&mut world, id, PLAYER_AT, 60);
    assert_eq!(world.scene().bombs.len(), 1);
    assert_eq!(world.stock(BOMB), 1);

    // The fuse burns 151 ticks, 60 of which have passed.
    idle(&mut world, 90);
    assert_eq!(hp(&world, id), 3);
    assert_eq!(world.scene().bombs.len(), 1);
    idle(&mut world, 1);

    assert!(world.scene().bombs.is_empty());
    assert_eq!(hp(&world, id), 2);
    assert_eq!(only(&world).health, 1.0);
    idle(&mut world, 120);
    assert!(world.map().objects().is_empty(), "burnt down");
}

#[test]
fn a_skeleton_walks_up_and_strikes() {
    let (mut world, id) = against(Species::Skeleton, 60.0);

    // It climbs out of the ground first.
    idle(&mut world, 56);
    assert_eq!(only(&world).position, PLAYER_AT + vec2(60.0, 0.0));

    until(&mut world, 400, |world| only(world).pose == Pose::Windup);
    assert!(only(&world).position.x < PLAYER_AT.x + 30.0);
    assert_eq!(hp(&world, id), 3);
    until(&mut world, 60, |world| hp(world, id) == 2);
}

#[test]
fn walkers_find_their_way_around_a_wall() {
    let (mut world, id) = world(vec![
        foe(0, Species::Demon, PLAYER_AT + vec2(64.0, 0.0)),
        wall(1, PLAYER_AT + vec2(32.0, 0.0), vec2(6.0, 40.0)),
    ]);

    until(&mut world, 600, |world| hp(world, id) < 3);
}

#[test]
fn an_archer_shoots_from_a_distance() {
    let (mut world, id) = against(Species::Archer, 90.0);

    until(&mut world, 400, |world| {
        world
            .scene()
            .shots
            .iter()
            .any(|shot| shot.kind == ShotKind::BoneArrow)
    });
    assert!(only(&world).position.x > PLAYER_AT.x + 40.0);
    until(&mut world, 60, |world| hp(world, id) == 1);
}

#[test]
fn a_slime_leaps_at_a_player_and_a_spirit_dashes_through() {
    let (mut world, id) = against(Species::Slime, 50.0);

    until(&mut world, 900, |world| hp(world, id) < 3);

    let (mut world, id) = dungeon(Species::ThunderSpirit, vec2(50.0, 0.0));

    until(&mut world, 900, |world| hp(world, id) < 3);
}

#[test]
fn a_watcher_fires_a_beam_unless_it_is_kept_from_it() {
    // Outdoors it only sees what comes close.
    let (mut world, id) = against(Species::Watcher, 100.0);

    idle(&mut world, 200);
    assert_eq!(hp(&world, id), 3);

    let (mut world, id) = against(Species::Watcher, 50.0);

    until(&mut world, 200, |world| hp(world, id) == 2);
    assert_eq!(only(&world).position, PLAYER_AT + vec2(50.0, 0.0));

    // Only a dungeon enemy has a number to be named by.
    let (mut world, id) = dungeon(Species::Watcher, vec2(100.0, 0.0));

    world.set_stilled(900, true);
    world.set_stilled(901, true);
    idle(&mut world, 300);
    assert_eq!(hp(&world, id), 3);
    world.set_stilled(900, false);
    until(&mut world, 300, |world| hp(world, id) == 2);
}

#[test]
fn spikes_take_three_hearts_and_wizrob_ice_holds_a_player() {
    let (mut world, id) = against(Species::Spikes, 0.0);

    tick(&mut world, &BTreeMap::new());
    assert_eq!(hp(&world, id), 0);

    let (mut world, id) = against(Species::Wizrob, 80.0);

    until(&mut world, 300, |world| world.scene().shots.len() == 5);
    until(&mut world, 60, |world| {
        world.player(id).unwrap().fighter.frozen > 0
    });
    assert_eq!(hp(&world, id), 2);
}

#[test]
fn a_floating_skull_spits_fire() {
    let (mut world, id) = against(Species::FloatingSkull, 60.0);

    until(&mut world, 400, |world| hp(world, id) < 3);
}

/// A room with one enemy in a zone, and a player just inside it.
fn dungeon(species: Species, from_player: Vec2) -> (World, PlayerId) {
    let tiles = vec![
        Tile {
            ground: 1,
            detail: 0
        };
        MAP_TILES * MAP_TILES
    ];
    let mut map = Map::overworld(tiles, &[], Vec::new()).unwrap();
    let start = ROOM_AT + vec2(100.0, 100.0);
    let zone = Area {
        min: ROOM_AT + vec2(40.0, 40.0),
        max: ROOM_AT + vec2(360.0, 360.0),
    };
    let room = Room {
        area: Area {
            min: ROOM_AT,
            max: ROOM_AT + vec2(400.0, 400.0),
        },
        entry: start,
        zones: vec![zone],
        instances: BTreeMap::from([(1_000_000, 900), (1_000_001, 901)]),
        ..Room::default()
    };
    let mut enemy = foe(1_000_000, species, start + from_player);
    let mut other = foe(
        1_000_001,
        Species::ElectricSpikes,
        start + vec2(200.0, 200.0),
    );

    enemy.extent = EXTENT;
    other.extent = EXTENT;
    map.add_room(room, vec![enemy, other]);

    let mut world = World::new(map);

    world.set_body(Area {
        min: vec2(-4.0, -6.0),
        max: vec2(4.0, 2.0),
    });

    let id = world.join(start);

    (world, id)
}

#[test]
fn dungeon_enemies_act_only_while_a_player_is_in_their_part() {
    let (mut world, id) = dungeon(Species::Skeleton, vec2(50.0, 0.0));
    let at = only(&world).position;

    world.place(id, ROOM_AT + vec2(20.0, 100.0));
    idle(&mut world, 200);
    assert_eq!(only(&world).position, at);

    world.place(id, ROOM_AT + vec2(100.0, 100.0));
    idle(&mut world, 300);
    assert_ne!(only(&world).position, at);
}

#[test]
fn a_boss_takes_its_room_with_it() {
    let (mut world, id) = dungeon(Species::DemonBoss, vec2(30.0, 0.0));
    let aim = only(&world).position;

    wielding(&mut world, "Forager.Obliterator", "Forager.obliterator");
    assert!(world.enemy_alive(901));
    tick(&mut world, &swing(id, aim));

    assert!(world.enemies().is_empty());
    assert!(!world.enemy_alive(901));

    let mut slain = world.slain().to_vec();

    slain.sort_unstable();
    assert_eq!(slain, [900, 901]);
    assert!(world.drops().iter().any(|drop| drop.item == "Forager.ruby"));
}

#[test]
fn a_demon_boss_calls_skulls() {
    let (mut world, _) = dungeon(Species::DemonBoss, vec2(150.0, 0.0));

    idle(&mut world, 601);
    assert_eq!(count(&world, Species::FloatingSkull), 2);
}

#[test]
fn enemies_turn_up_outdoors_where_they_belong() {
    let (mut world, id) = world(Vec::new());

    world.set_progress(Progress {
        lands: (1 << 49) - 1,
        ..Progress::default()
    });

    let at = world.player(id).unwrap().position;
    let mut seen = BTreeSet::new();

    // Long enough for hundreds of tries.
    for _ in 0..200_000 {
        world.gather(&BTreeMap::new());

        for enemy in world.enemies() {
            if seen.insert(enemy.id) {
                assert!(matches!(
                    enemy.species,
                    Species::Slime
                        | Species::Boar
                        | Species::Demon
                        | Species::Watcher
                        | Species::Wizrob
                ));
                assert!(enemy.position.distance(at) >= 40.0, "{:?}", enemy.species);
            }
        }
    }

    assert!(!seen.is_empty());
}

#[test]
fn a_lone_player_stays_down_as_long_as_the_game_over_screen_lasts() {
    let (mut world, id) = world(Vec::new());

    assert!(world.hurt_player(id, 5));
    idle(&mut world, 389);
    assert_eq!(hp(&world, id), 0, "company would have them up by now");

    idle(&mut world, 1);
    assert_eq!(hp(&world, id), 3);
}

#[test]
fn a_boar_takes_the_box_and_mask_of_its_picture() {
    let (mut world, _) = against(Species::Boar, 300.0);
    let standing = Area {
        min: vec2(-10.0, -6.0),
        max: vec2(12.0, 10.0),
    };
    let corner = only(&world).position + standing.min + vec2(0.5, 0.5);
    let pixels = (0..22 * 16).map(|number| number != 0).collect();

    assert!(!only(&world).area().contains(corner));

    world.set_enemy_silhouettes(vec![(
        "sprBoarIdle".to_owned(),
        Silhouette {
            extent: standing,
            masks: vec![Mask::new(22, 16, pixels).unwrap()],
        },
    )]);

    let boar = only(&world);

    assert_eq!(boar.area(), standing.at(boar.position));
    assert!(boar.area().contains(corner));
    assert!(!boar.shape().contains(corner));
}

/// The original finds an enemy by the item that shares its number, and crashes on
/// a saved boss it cannot find.
#[test]
fn a_boss_is_saved_under_the_item_of_its_enemy_number() {
    for (species, number) in [
        (Species::SlimeKing, 1),
        (Species::SkeletonKing, 6),
        (Species::DarkBeet, 16),
        (Species::ToxicGuardian, 19),
    ] {
        let item = crate::registry::item_number(number).unwrap();

        assert_eq!(species.save_tag(), item.key);
    }
}
