use std::collections::BTreeMap;

use crate::{
    Area, Blow, Change, Command, Door, FROZEN_SMALL, Finds, ICE, Inventory, Kind, MAP_TILES, Map,
    Object, PlayerId, ROOM_OBJECTS, Room, ShotKind, Species, Tile, Toolbar, Upkeep, Vec2, Weapon,
    World, vec2,
};

use super::gathering::tick;

/// The corner of the room, clear of the overworld.
const AT: Vec2 = vec2(2000.0, 0.0);
const SIZE: Vec2 = vec2(1400.0, 1500.0);
/// Where the player stands, from the corner.
const STAND: Vec2 = vec2(200.0, 200.0);
const ENTRANCE: u32 = 0;
const OUTSIDE: Vec2 = vec2(100.0, 100.0);

fn object(name: &str, at: Vec2, half: f32, solid: bool) -> Object {
    Object {
        id: 0,
        name: name.to_owned(),
        sprite: None,
        frame: 0,
        position: AT + at,
        health: 10.0,
        kind: Kind::Other,
        extent: Area {
            min: Vec2::splat(-half),
            max: Vec2::splat(half),
        },
        silhouette: None,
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

fn solid(name: &str, at: Vec2) -> Object {
    object(name, at, 8.0, true)
}

fn loose(name: &str, at: Vec2) -> Object {
    object(name, at, 8.0, false)
}

fn foe(species: Species, at: Vec2) -> Object {
    loose(species.object_name(), at)
}

/// A dungeon of one part holding what is listed with its number in the room, and a
/// player in it. The objects' ids follow their order.
fn dungeon(things: Vec<(u32, Object)>) -> (World, PlayerId) {
    let tiles = vec![
        Tile {
            ground: 1,
            detail: 0
        };
        MAP_TILES * MAP_TILES
    ];
    let mut entrance = loose("objEntrance", OUTSIDE - AT);

    entrance.id = ENTRANCE;
    entrance.door = Some(Door::Into(0));

    let mut map = Map::overworld(tiles, &[], vec![entrance]).unwrap();
    let area = Area {
        min: AT,
        max: AT + SIZE,
    };
    let mut room = Room {
        area,
        entry: AT + STAND,
        zones: vec![area],
        ..Room::default()
    };
    let objects = things
        .into_iter()
        .zip(ROOM_OBJECTS..)
        .map(|((instance, mut object), id)| {
            object.id = id;
            room.instances.insert(id, instance);

            object
        })
        .collect();

    map.add_room(room, objects);

    let mut world = World::new(map);

    world.set_prototypes(
        [crate::CHEST, crate::CHEST_SMALL]
            .map(|name| solid(name, Vec2::ZERO))
            .to_vec(),
    );
    world.set_inventory(Inventory::empty(6));

    let id = world.join(AT + STAND);

    (world, id)
}

const fn nth(number: u32) -> u32 {
    ROOM_OBJECTS + number
}

fn found(world: &World, number: u32) -> Option<&Object> {
    world
        .map()
        .objects()
        .iter()
        .find(|object| object.id == nth(number))
}

fn run(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        tick(world, &BTreeMap::new());
    }
}

fn kill(world: &mut World, species: Species) {
    let blow = Blow {
        weapon: Weapon::Other,
        by: None,
    };

    while let Some(index) = world
        .enemies()
        .iter()
        .position(|enemy| enemy.species == species)
    {
        world.damage_enemy(index, f32::MAX, blow);
        tick(world, &BTreeMap::new());
    }
}

fn give(world: &mut World, item: &str, count: u32) {
    let mut inventory = world.inventory().clone();

    assert!(inventory.add(item, count));
    world.set_inventory(inventory);
}

/// Puts a sword in hand and swings it at a place in the room.
fn slash(world: &mut World, id: PlayerId, aim: Vec2) {
    world.set_gear("Forager.Sword", "Forager.slimesword");
    world.set_toolbar(Toolbar {
        gear: vec!["Forager.Sword".to_owned()],
        items: Vec::new(),
        selected: 0,
    });

    tick(
        world,
        &BTreeMap::from([(
            id,
            Command {
                direction: Vec2::ZERO,
                swing: Some(AT + aim),
                pointer: None,
            },
        )]),
    );
    run(world, 40);
}

fn shoot_fire(world: &mut World, from: Vec2, way: Vec2) {
    world.hurl(ShotKind::Fireball, AT + from, way * 2.0, 1);
    run(world, 40);
}

/// Goes out of the dungeon and in again.
fn visit_again(world: &mut World, id: PlayerId) {
    world.place(id, OUTSIDE);
    assert!(world.use_object(id, ENTRANCE));
}

#[test]
fn an_enemy_door_opens_a_second_after_the_last_it_lists_dies() {
    let (mut world, _) = dungeon(vec![
        (100_267, solid("objDungeonDoor", vec2(600.0, 600.0))),
        (100_171, foe(Species::ThunderSpirit, vec2(900.0, 900.0))),
        (100_172, foe(Species::Skeleton, vec2(950.0, 900.0))),
    ]);

    kill(&mut world, Species::ThunderSpirit);
    run(&mut world, 90);
    assert!(found(&world, 0).is_some(), "one it lists still lives");

    kill(&mut world, Species::Skeleton);
    run(&mut world, 50);
    assert!(found(&world, 0).is_some(), "it takes a second");

    run(&mut world, 15);
    assert!(found(&world, 0).is_none());
}

#[test]
fn a_key_door_opens_only_to_the_carrier_of_its_colour() {
    let near = STAND + vec2(20.0, 0.0);
    let mut green = loose("objBossKey", STAND);

    // Green, and not frozen.
    green.frame = 2;
    green.riddle.thawed = ICE;

    let mut red = green.clone();

    red.frame = 1;

    let (mut world, id) = dungeon(vec![
        (101_431, solid("objDungeonDoor", near + vec2(8.0, 0.0))),
        (101_186, red),
        (101_129, green),
    ]);

    assert!(world.use_object(id, nth(1)));
    world.place(id, AT + near);
    run(&mut world, 5);
    assert!(found(&world, 0).is_some(), "the red key is no use");

    world.place(id, AT + STAND);
    assert!(world.use_object(id, nth(2)));
    run(&mut world, 5);
    assert!(found(&world, 0).is_some(), "not touching it");

    world.place(id, AT + near);
    run(&mut world, 1);
    assert!(found(&world, 0).is_none());
    assert!(found(&world, 2).is_none(), "the key is used up");
    assert!(found(&world, 1).is_some());
}

#[test]
fn a_key_follows_its_player_and_stays_behind_when_they_leave() {
    let mut white = loose("objBossKey", STAND);

    white.riddle.thawed = ICE;

    let (mut world, id) = dungeon(vec![(100_283, white)]);

    assert!(world.use_object(id, nth(0)));
    world.place(id, AT + vec2(600.0, 200.0));
    run(&mut world, 240);

    let followed = found(&world, 0).unwrap().position;

    assert!(followed.distance(AT + vec2(600.0, 200.0)) < 20.0);

    world.place(id, OUTSIDE);
    run(&mut world, 60);
    assert_eq!(found(&world, 0).unwrap().position, followed);
}

#[test]
fn a_cube_by_any_receptor_of_a_barrier_opens_it_for_the_visit() {
    // The barrier of the tomb with receptors on both sides, and one of its wires.
    let (mut world, id) = dungeon(vec![
        (100_234, solid("objElectricBarrier", vec2(600.0, 600.0))),
        (100_227, solid("objReceptor", vec2(600.0, 650.0))),
        (100_394, solid("objReceptor", vec2(600.0, 550.0))),
        (
            100_356,
            loose("objElectricityConnector", vec2(616.0, 600.0)),
        ),
        (100_136, solid("objElectricCube", vec2(700.0, 650.0))),
    ]);

    // Just out of reach.
    world.apply(Change::Moved(nth(4), AT + vec2(640.0, 650.0)));
    run(&mut world, 2);
    assert_eq!(found(&world, 0).unwrap().frame, 0);
    assert!(found(&world, 0).unwrap().solid);

    world.apply(Change::Moved(nth(4), AT + vec2(624.0, 650.0)));
    run(&mut world, 2);
    assert_eq!(found(&world, 0).unwrap().frame, 7);
    assert!(!found(&world, 0).unwrap().solid);
    assert_eq!(found(&world, 1).unwrap().frame, 8);
    assert_eq!(found(&world, 2).unwrap().frame, 0);
    assert_eq!(found(&world, 3).unwrap().frame, 8, "the wire lights up");

    // Using a cube that was moved puts it back; the receptor stays charged.
    world.place(id, AT + vec2(624.0, 674.0));
    assert!(world.use_object(id, nth(4)));
    run(&mut world, 2);
    assert_eq!(found(&world, 4).unwrap().position, AT + vec2(700.0, 650.0));
    assert!(!found(&world, 0).unwrap().solid);

    visit_again(&mut world, id);
    run(&mut world, 2);
    assert!(found(&world, 0).unwrap().solid);
}

#[test]
fn a_watcher_rests_once_its_receptor_is_powered() {
    let things = vec![
        (100_250, foe(Species::Watcher, STAND + vec2(80.0, 0.0))),
        (100_223, solid("objReceptor", vec2(600.0, 600.0))),
        (100_136, solid("objElectricCube", vec2(800.0, 600.0))),
    ];
    let (mut world, id) = dungeon(things.clone());

    run(&mut world, 300);
    assert!(world.player(id).unwrap().fighter.hp < 3);

    let (mut world, id) = dungeon(things);

    world.apply(Change::Moved(nth(2), AT + vec2(620.0, 600.0)));
    run(&mut world, 1);
    world.apply(Change::Moved(nth(2), AT + vec2(800.0, 600.0)));
    run(&mut world, 300);
    assert_eq!(world.player(id).unwrap().fighter.hp, 3);
    assert!(world.scene().beams.is_empty());
}

#[test]
fn a_laser_turned_by_mirrors_melts_an_ice_door() {
    let mirror = solid("objMirror", STAND + vec2(0.0, -24.0));
    let mut emitter = loose("objLaserEmitter", STAND + vec2(100.0, -24.0));

    // Shoots west.
    emitter.frame = 2;

    let (mut world, id) = dungeon(vec![
        (100_935, mirror),
        (100_918, emitter),
        (100_932, solid("objDungeonDoor", STAND + vec2(0.0, -200.0))),
    ]);

    run(&mut world, 600);
    assert_eq!(found(&world, 0).unwrap().frame, 4, "lit, facing east");
    assert!(found(&world, 2).is_some());

    // One hit turns it north, towards the door.
    slash(&mut world, id, STAND + vec2(0.0, -30.0));
    assert_eq!(found(&world, 0).unwrap().frame, 5);

    let thawed = found(&world, 2).unwrap().riddle.thawed;

    assert!(thawed > 0.0);
    run(&mut world, 400);
    assert!(found(&world, 2).is_none());
}

#[test]
fn a_frozen_key_opens_nothing_until_it_was_carried_into_a_laser() {
    let mut emitter = loose("objLaserEmitter", STAND + vec2(100.0, 100.0));

    // Shoots west, below where the player stands at first.
    emitter.frame = 2;

    let door = STAND + vec2(28.0, 0.0);
    let (mut world, id) = dungeon(vec![
        (101_097, loose("objBossKey", STAND)),
        (101_099, solid("objDungeonDoor", door)),
        (100_918, emitter),
    ]);

    assert!(world.use_object(id, nth(0)));
    world.place(id, AT + door - vec2(8.0, 0.0));
    run(&mut world, 60);
    assert!(found(&world, 1).is_some(), "still frozen");

    world.place(id, AT + STAND + vec2(0.0, 116.0));
    run(&mut world, 600);
    assert!(found(&world, 0).unwrap().riddle.thawed >= ICE);

    world.place(id, AT + door - vec2(8.0, 0.0));
    run(&mut world, 60);
    assert!(found(&world, 1).is_none());
}

#[test]
fn a_wall_falls_to_an_explosion_alone_and_reveals_what_it_hid() {
    let wall = STAND + vec2(30.0, 0.0);
    let (mut world, id) = dungeon(vec![
        (100_253, solid("objBreakableWall", wall)),
        (100_023, loose("objDungeonRoom", STAND)),
    ]);

    run(&mut world, 5);
    assert_eq!(found(&world, 1).unwrap().frame, 0, "the wall hides it");

    slash(&mut world, id, wall);
    assert!(found(&world, 0).is_some(), "a sword is not enough");
    assert!(world.finds().secrets.is_empty());

    give(&mut world, "Forager.bomb", 1);
    world.drop_bomb(id);
    run(&mut world, 200);
    assert!(found(&world, 0).is_none());
    assert_eq!(world.finds().secrets, [100_253]);
    assert_eq!(found(&world, 1).unwrap().frame, 1);

    visit_again(&mut world, id);
    assert!(found(&world, 0).is_none(), "broken for good");
}

#[test]
fn a_fireball_burns_a_vined_wall_until_the_next_visit() {
    let (mut world, id) = dungeon(vec![(
        101_422,
        solid("objVinedWall", STAND + vec2(60.0, 0.0)),
    )]);

    shoot_fire(&mut world, STAND + vec2(30.0, 0.0), Vec2::X);
    assert!(found(&world, 0).is_some(), "burns a while");
    run(&mut world, 100);
    assert!(found(&world, 0).is_none());

    visit_again(&mut world, id);
    assert!(found(&world, 0).is_some());
}

#[test]
fn all_braziers_alight_pay_three_chests_once() {
    let (mut world, _) = dungeon(vec![
        (
            101_413,
            solid("objFireTempleBrazier", STAND + vec2(100.0, 0.0)),
        ),
        (
            101_414,
            solid("objFireTempleBrazier", STAND + vec2(-100.0, 0.0)),
        ),
    ]);
    let chests = |world: &World| {
        world
            .map()
            .objects()
            .iter()
            .filter(|object| object.name == crate::CHEST_SMALL)
            .count()
    };

    shoot_fire(&mut world, STAND + vec2(60.0, 0.0), Vec2::X);
    assert_eq!(found(&world, 0).unwrap().frame, 1);
    assert_eq!(chests(&world), 0);

    shoot_fire(&mut world, STAND + vec2(-60.0, 0.0), -Vec2::X);
    assert_eq!(chests(&world), 3);

    shoot_fire(&mut world, STAND + vec2(-60.0, 0.0), -Vec2::X);
    assert_eq!(chests(&world), 3);
}

#[test]
fn the_temples_pillars_pay_only_in_their_order() {
    let pillars = [101_154, 101_151, 101_149, 101_150, 101_153, 101_152];
    let things = pillars
        .iter()
        .enumerate()
        .map(|(number, &instance)| {
            let at = STAND + vec2(number as f32 * 20.0 - 50.0, 24.0);

            (instance, solid("objRunicPillar", at))
        })
        .collect();
    let (mut world, id) = dungeon(things);
    let press = |world: &mut World, number: u32| {
        world.place(id, found(world, number).unwrap().position - vec2(0.0, 24.0));
        assert!(world.use_object(id, nth(number)));
    };

    for number in [1, 0, 2, 3, 4, 5] {
        press(&mut world, number);
    }

    assert_eq!(world.puzzles()[5], 0);
    assert!((0..6).all(|number| found(&world, number).unwrap().frame == 0));

    for number in 0..6 {
        press(&mut world, number);
    }

    assert_eq!(world.puzzles()[5], 6);
    assert_eq!(
        world
            .map()
            .objects()
            .iter()
            .filter(|object| object.name == crate::CHEST_SMALL)
            .count(),
        3
    );

    // The progress is the save's: they stay down.
    visit_again(&mut world, id);
    assert!((0..6).all(|number| found(&world, number).unwrap().frame != 0));
}

#[test]
fn a_minecart_takes_its_rider_to_the_end_and_back() {
    // The first cart of the cave, on its path from (280,840) to (280,1032).
    let (mut world, id) = dungeon(vec![(101_057, solid("objMinecart", vec2(280.0, 840.0)))]);
    let walk = BTreeMap::from([(
        id,
        Command {
            direction: Vec2::X,
            swing: None,
            pointer: None,
        },
    )]);

    world.place(id, AT + vec2(280.0, 820.0));
    assert!(world.use_object(id, nth(0)));

    for _ in 0..40 {
        tick(&mut world, &walk);
    }

    let cart = found(&world, 0).unwrap().position;

    assert_eq!(
        world.player(id).unwrap().position,
        cart,
        "no getting off on the way"
    );

    run(&mut world, 60);
    assert_eq!(found(&world, 0).unwrap().position, AT + vec2(280.0, 1032.0));
    assert!(!world.player(id).unwrap().fighter.riding);

    world.place(id, AT + vec2(280.0, 1012.0));
    assert!(world.use_object(id, nth(0)));
    run(&mut world, 100);
    assert_eq!(world.player(id).unwrap().position, AT + vec2(280.0, 840.0));
}

#[test]
fn a_minecart_stops_at_what_is_in_the_way() {
    let (mut world, id) = dungeon(vec![
        (101_057, solid("objMinecart", vec2(280.0, 840.0))),
        (100_929, solid("objDungeonDoor", vec2(280.0, 900.0))),
    ]);

    world.place(id, AT + vec2(280.0, 820.0));
    assert!(world.use_object(id, nth(0)));
    run(&mut world, 100);

    let stopped = found(&world, 0).unwrap().position;

    assert!(stopped.y < AT.y + 900.0);
    assert!(!world.player(id).unwrap().fighter.riding);

    assert!(world.use_object(id, nth(0)));
    run(&mut world, 100);
    assert_eq!(found(&world, 0).unwrap().position, AT + vec2(280.0, 840.0));
}

#[test]
fn a_turret_shoots_only_while_somebody_is_in_its_part() {
    let mut turret = solid("objFireTurret", STAND + vec2(0.0, 500.0));

    turret.frame = 1;

    let (mut world, id) = dungeon(vec![(101_391, turret)]);

    run(&mut world, 250);
    assert!(
        world
            .scene()
            .shots
            .iter()
            .any(|shot| shot.hostile && shot.velocity.y < 0.0)
    );

    world.place(id, OUTSIDE);
    run(&mut world, 400);
    assert!(world.scene().shots.is_empty());
}

#[test]
fn a_fairy_heals_half_or_goes_into_a_bottle_held_out() {
    let (mut world, id) = dungeon(vec![
        (1, loose("objFairy", STAND)),
        (2, loose("objFairy", STAND)),
    ]);

    assert!(world.use_object(id, nth(0)));
    assert!(found(&world, 0).is_some(), "nothing to heal");

    assert!(world.hurt_player(id, 2));
    assert!(world.use_object(id, nth(0)));
    assert_eq!(world.player(id).unwrap().fighter.hp, 3);
    assert!(found(&world, 0).is_none());

    give(&mut world, "Forager.bottle", 1);
    world.set_toolbar(Toolbar {
        gear: Vec::new(),
        items: vec!["Forager.bottle".to_owned()],
        selected: 0,
    });
    assert!(world.use_object(id, nth(1)));
    assert!(found(&world, 1).is_none());
    assert_eq!(world.stock("Forager.bottledfairy"), 1);
    assert_eq!(world.stock("Forager.bottle"), 0);
}

#[test]
fn a_small_chest_opens_once_and_is_remembered() {
    let (mut world, id) = dungeon(vec![(
        100_260,
        solid("objTreasureChestSmall", STAND + vec2(0.0, 20.0)),
    )]);

    assert!(world.use_object(id, nth(0)));
    assert_eq!(
        world.finds(),
        &Finds {
            chests: vec![100_260],
            secrets: Vec::new(),
            chests_opened: 1,
        }
    );

    visit_again(&mut world, id);
    assert!(found(&world, 0).is_none());
}

#[test]
fn a_frozen_chest_stays_shut() {
    let (mut world, id) = dungeon(vec![(
        101_094,
        solid(FROZEN_SMALL, STAND + vec2(0.0, 20.0)),
    )]);

    assert!(world.use_object(id, nth(0)));
    assert!(found(&world, 0).is_some());
    assert!(world.finds().chests.is_empty());
}

#[test]
fn a_big_chest_takes_a_key_and_is_there_again_next_time() {
    let mut chest = solid("objTreasureChest", STAND + vec2(0.0, 20.0));

    chest.sprite = Some("sprTreasureChestBLue".to_owned());

    let (mut world, id) = dungeon(vec![(100_278, chest)]);

    assert!(world.use_object(id, nth(0)));
    assert!(found(&world, 0).is_some(), "locked");
    assert!(!world.owns("Forager.ThunderRod"));

    give(&mut world, "Forager.key", 2);
    assert!(world.use_object(id, nth(0)));
    assert!(found(&world, 0).is_none());
    assert!(world.owns("Forager.ThunderRod"));
    assert_eq!(world.stock("Forager.key"), 1);
    assert_eq!(world.finds(), &Finds::default(), "nothing of it is saved");

    // The rod is owned now: something else comes out, and the skeleton key needs none.
    visit_again(&mut world, id);
    world.set_gear("Forager.SkeletonKey", "Forager.skullkey");
    assert!(world.use_object(id, nth(0)));
    assert!(found(&world, 0).is_none());
    assert_eq!(world.stock("Forager.key"), 1);
}

#[test]
fn a_dungeon_starts_over_only_once_nobody_is_in_it() {
    let (mut world, id) = dungeon(vec![
        (100_267, solid("objDungeonDoor", vec2(600.0, 600.0))),
        (100_136, solid("objElectricCube", vec2(700.0, 650.0))),
    ]);
    let guest = world.join(OUTSIDE);

    run(&mut world, 70);
    world.apply(Change::Moved(nth(1), AT + vec2(800.0, 800.0)));

    assert!(world.use_object(guest, ENTRANCE));
    assert!(found(&world, 0).is_none(), "the first is still inside");
    assert_eq!(found(&world, 1).unwrap().position, AT + vec2(800.0, 800.0));

    world.place(guest, OUTSIDE);
    world.take_changes();
    visit_again(&mut world, id);
    assert!(found(&world, 0).is_some());
    assert_eq!(found(&world, 1).unwrap().position, AT + vec2(700.0, 650.0));
    assert!(world.take_changes().contains(&Change::Reset(0)));
}

#[test]
fn a_mirror_follows_what_changed_in_a_dungeon() {
    let things = || {
        vec![
            (100_267, solid("objDungeonDoor", vec2(600.0, 600.0))),
            (
                100_260,
                solid("objTreasureChestSmall", STAND + vec2(0.0, 20.0)),
            ),
        ]
    };
    let (mut world, id) = dungeon(things());
    let (mut mirror, _) = dungeon(things());

    run(&mut world, 70);
    assert!(world.use_object(id, nth(1)));

    for change in world.take_changes() {
        mirror.apply(change);
    }

    assert!(found(&mirror, 0).is_none() && found(&mirror, 1).is_none());

    // One who joins now hears what is gone.
    let (mut late, _) = dungeon(things());

    for change in world.room_state().collect::<Vec<_>>() {
        late.apply(change);
    }

    assert!(found(&late, 0).is_none() && found(&late, 1).is_none());

    visit_again(&mut world, id);

    for change in world.take_changes() {
        mirror.apply(change);
    }

    assert!(found(&mirror, 0).is_some(), "the door is back");
    assert!(found(&mirror, 1).is_none(), "the chest is not");
}

#[test]
fn a_boss_leaves_a_chest_and_takes_its_room_with_it() {
    let (mut world, _) = dungeon(vec![
        (100_310, foe(Species::ThunderBoss, vec2(900.0, 900.0))),
        (100_159, foe(Species::ThunderSpirit, vec2(950.0, 900.0))),
    ]);

    kill(&mut world, Species::ThunderBoss);

    assert!(world.enemies().is_empty());
    assert!(
        world
            .map()
            .objects()
            .iter()
            .any(|object| object.name == crate::CHEST)
    );
}
