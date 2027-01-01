use std::collections::BTreeMap;

use crate::{
    Change, Character, Command, Droid, Inventory, Job, Kind, NOTHING, Object, PlayerId, TICK, TILE,
    Toolbar, Vec2, Vitals, World, buff, vec2,
};

use super::gathering::{PLAYER_AT, TREE_AT, swing, tick, tree, world};

const BERRY: &str = "Forager.berry";
const SOUP: &str = "Forager.soup";
const FAIRY: &str = "Forager.bottledfairy";
const LUCK: &str = "Forager.liquidluck";
const SPELLBIND: u16 = 57;
const AUTOMATION: u16 = 11;
/// A potion's five minutes.
const POTION_TICKS: u16 = 300 * 60;

/// A player holding `item`, of which they carry two.
fn holding(item: &str) -> (World, PlayerId) {
    let (mut world, id) = world(Vec::new());
    let mut inventory = Inventory::empty(4);

    assert!(inventory.add(item, 2));
    world.set_inventory(inventory);
    world.set_toolbar(Toolbar {
        gear: Vec::new(),
        items: vec![item.to_owned()],
        selected: 0,
    });

    (world, id)
}

fn carried(world: &World, item: &str) -> u32 {
    world.stock(item)
}

/// A press and a release.
fn press(world: &mut World, id: PlayerId) {
    tick(world, &swing(id, TREE_AT));
    wait(world, 1.0);
}

fn wait(world: &mut World, seconds: f32) {
    for _ in 0..(seconds / TICK) as usize {
        tick(world, &BTreeMap::new());
    }
}

fn skilled(skill: u16) -> Character {
    Character {
        skills: [skill].into(),
        ..Character::default()
    }
}

fn hurt_and_tired(energy: f32, hp: u8) -> Vitals {
    Vitals {
        hp,
        energy,
        ..Vitals::default()
    }
}

#[test]
fn food_fills_hearts_at_once_and_energy_over_time() {
    let (mut world, id) = holding(SOUP);

    world.set_vitals(hurt_and_tired(10.0, 1));
    tick(&mut world, &swing(id, TREE_AT));

    assert_eq!(world.vitals().hp, world.vitals().max_hp, "capped");
    assert_eq!(world.vitals().energy_gain, world.vitals().max_energy);
    assert!(world.vitals().energy < 11.0);

    wait(&mut world, 1.0);

    assert_eq!(world.vitals().energy, 10.0 + 60.0 * 0.25);
    assert_eq!(carried(&world, SOUP), 1);
}

#[test]
fn holding_the_button_eats_only_once() {
    let (mut world, id) = holding(BERRY);

    world.set_vitals(hurt_and_tired(10.0, 3));

    for _ in 0..120 {
        tick(&mut world, &swing(id, TREE_AT));
    }

    assert_eq!(carried(&world, BERRY), 1);
}

#[test]
fn food_that_would_do_nothing_is_kept() {
    let (mut world, id) = holding(BERRY);

    press(&mut world, id);

    assert_eq!(carried(&world, BERRY), 2);
    assert_eq!(world.vitals(), &Vitals::default());
}

#[test]
fn a_potion_starts_its_time_over_and_spellbind_makes_it_longer() {
    let (mut world, id) = holding(LUCK);

    press(&mut world, id);

    assert!(world.vitals().buffs[buff::LUCKY] < POTION_TICKS);

    world.set_character(skilled(SPELLBIND));
    tick(&mut world, &swing(id, TREE_AT));

    assert!(world.vitals().buffs[buff::LUCKY] >= POTION_TICKS + POTION_TICKS / 2 - 1);
    assert_eq!(carried(&world, LUCK), 0);
    assert!(world.vitals().level > 1 || world.vitals().experience > 0.0);
}

#[test]
fn a_shrine_boon_counts_as_the_buff_it_includes_until_it_runs_out() {
    let mut vitals = Vitals::default();

    vitals.buffs[buff::HOARDER] = 1;

    assert!(vitals.has(buff::LUCKY));
    assert!(!vitals.has(buff::WISE));

    let (mut world, _) = world(Vec::new());

    world.set_vitals(vitals);
    tick(&mut world, &BTreeMap::new());

    assert!(!world.has_buff(buff::LUCKY));
}

#[test]
fn only_swings_at_something_tire() {
    let (mut world, id) = world(vec![tree(0, TREE_AT)]);

    tick(&mut world, &swing(id, PLAYER_AT - vec2(50.0, 0.0)));
    assert_eq!(world.vitals().energy, Vitals::default().energy);

    wait(&mut world, 1.0);
    tick(&mut world, &swing(id, TREE_AT));
    assert!((Vitals::default().energy - world.vitals().energy - 0.37).abs() < 1e-4);
}

#[test]
fn running_out_of_energy_costs_a_heart_and_gives_half_back() {
    let (mut world, _) = world(Vec::new());

    world.set_vitals(hurt_and_tired(0.0, 3));
    tick(&mut world, &BTreeMap::new());

    assert_eq!(world.vitals().hp, 2);
    assert_eq!(world.vitals().energy_gain, world.vitals().max_energy / 2.0);

    wait(&mut world, 3.0);

    assert_eq!(world.vitals().hp, 2);
}

#[test]
fn losing_the_last_heart_kills_unless_a_bottled_fairy_helps() {
    let (mut world, _) = holding(FAIRY);

    world.set_vitals(hurt_and_tired(0.0, 1));
    tick(&mut world, &BTreeMap::new());

    // Half of the three hearts, rounded up.
    assert_eq!(world.vitals().hp, 2);
    assert_eq!(carried(&world, FAIRY), 1);
    assert_eq!(carried(&world, "Forager.bottle"), 1);

    assert_eq!(world.deaths(), 0);

    let (mut without, id) = self::world(Vec::new());

    without.set_vitals(hurt_and_tired(0.0, 1));
    tick(&mut without, &BTreeMap::new());

    assert_eq!(without.vitals().hp, 0);
    assert!(without.player(id).unwrap().fighter.dead > 0);
    assert_eq!(without.deaths(), 1);
}

#[test]
fn experience_levels_up_and_the_next_level_takes_more() {
    let (mut world, _) = world(Vec::new());

    world.gain_experience(80.0 + 92.0 + 1.0);

    let vitals = world.vitals();

    assert_eq!((vitals.level, vitals.points), (3, 2));
    assert_eq!(vitals.next_level, 106.0);
    assert!((vitals.experience - 1.0).abs() < 1e-3);
}

fn obelisk(id: u32, sprite: &str, position: Vec2) -> Object {
    Object {
        name: "objObelisk".to_owned(),
        sprite: Some(sprite.to_owned()),
        kind: Kind::Other,
        ..tree(id, position)
    }
}

#[test]
fn one_obelisk_buff_runs_at_a_time() {
    let (mut world, id) = world(vec![
        obelisk(0, "sprObeliskMining", TREE_AT),
        obelisk(1, "sprObeliskCrafting", PLAYER_AT - vec2(16.0, 0.0)),
    ]);

    assert!(world.use_object(id, 0));
    assert!(!world.use_object(id, 1));
    assert!(world.has_buff(buff::MINING));
    assert!(!world.has_buff(buff::CRAFTING));
}

fn shrine(position: Vec2) -> Object {
    Object {
        name: "objShrine".to_owned(),
        kind: Kind::Other,
        ..tree(0, position)
    }
}

#[test]
fn a_shrine_gives_one_of_its_two_boons_and_then_rests() {
    let (mut world, id) = world(vec![shrine(TREE_AT)]);

    assert!(world.use_object(id, 0));

    let offer = world.map().objects()[0].upkeep.offer.unwrap();

    assert_ne!(offer[0], offer[1]);

    // Asking again does not roll again.
    assert!(world.use_object(id, 0));
    assert_eq!(world.map().objects()[0].upkeep.offer, Some(offer));

    let other = (13..=20).find(|boon| !offer.contains(boon)).unwrap();

    assert!(!world.choose_boon(id, 0, other));
    assert!(world.choose_boon(id, 0, offer[0]));
    assert!(world.has_buff(offer[0].into()));
    assert!(!world.choose_boon(id, 0, offer[1]));
    assert!(!world.use_object(id, 0));
}

#[test]
fn a_droid_harvests_near_its_owner_only() {
    let far = PLAYER_AT + vec2(250.0, 0.0);
    let (mut world, _) = world(vec![tree(0, PLAYER_AT + vec2(100.0, 0.0)), tree(1, far)]);

    world.set_droids(vec![Droid::new(0, PLAYER_AT)], 0);
    wait(&mut world, 20.0);

    let left: Vec<u32> = world.map().objects().iter().map(|tree| tree.id).collect();

    assert_eq!(left, [1]);
}

#[test]
fn what_a_droid_breaks_comes_by_itself_only_with_automation() {
    let harvest = |character: Character| {
        let at = PLAYER_AT + vec2(100.0, 0.0);
        let (mut world, _) = world(vec![tree(0, at)]);
        let mut full = Inventory::empty(1);

        assert!(full.add("Forager.stone", 1));
        // No room, so that the droid leaves the drops where they fall.
        world.set_inventory(full);
        world.set_character(character);
        world.set_droids(vec![Droid::new(0, PLAYER_AT)], 0);
        wait(&mut world, 20.0);

        world
            .drops()
            .iter()
            .map(|drop| drop.collect)
            .collect::<Vec<_>>()
    };

    assert!(
        harvest(Character::default())
            .iter()
            .all(|&collect| !collect)
    );
    assert!(!harvest(skilled(AUTOMATION)).is_empty());
    assert!(harvest(skilled(AUTOMATION)).iter().all(|&collect| collect));
}

fn furnace() -> Object {
    Object {
        name: "objFurnace".to_owned(),
        kind: Kind::Other,
        job: Some(Job {
            infinite: false,
            item: "Forager.brick".to_owned(),
            last: NOTHING.to_owned(),
            remaining: 1,
            progress: 0.0,
        }),
        ..tree(0, TREE_AT)
    }
}

#[test]
fn a_droid_in_a_station_speeds_it_and_can_be_taken_back() {
    let (mut world, id) = world(vec![furnace()]);

    assert!(!world.toggle_droid(id, 0), "none to put in");

    world.set_droids(vec![Droid::new(7, PLAYER_AT)], 0);
    assert!(world.toggle_droid(id, 0));
    assert_eq!((world.droids().len(), world.assigned_droids()), (0, 1));

    // Work is done once in twenty ticks, at twice the speed.
    for _ in 0..20 {
        tick(&mut world, &BTreeMap::new());
    }

    assert_eq!(
        world.map().objects()[0].job.as_ref().unwrap().progress,
        40.0
    );

    assert!(world.toggle_droid(id, 0));
    assert_eq!(world.droids()[0].skin, 7);
    assert_eq!(world.assigned_droids(), 0);
}

#[test]
fn each_droid_owned_makes_the_next_dearer() {
    let (mut world, id) = world(vec![Object {
        name: "objFactory".to_owned(),
        job: Some(Job::default()),
        kind: Kind::Other,
        ..tree(0, TREE_AT)
    }]);
    let mut parts = Inventory::empty(2);

    assert!(parts.add("Forager.electronics", 5));
    assert!(parts.add("Forager.fiberglass", 5));
    world.set_inventory(parts);
    world.set_droids(vec![Droid::new(0, PLAYER_AT)], 1);

    // Two owned: six of each.
    assert!(!world.order(id, 0, "Forager.droid", Some(1)));

    world.set_droids(vec![Droid::new(0, PLAYER_AT)], 0);

    assert!(world.order(id, 0, "Forager.droid", Some(1)));
    assert_eq!(world.stock("Forager.electronics"), 2);
}

#[test]
fn a_scroll_spawns_on_free_ground_with_ids_of_their_own() {
    let (mut world, id) = holding("Forager.druidscroll");
    let grown = |name: &str| Object {
        name: name.to_owned(),
        kind: Kind::Plant,
        solid: false,
        ..tree(0, Vec2::ZERO)
    };

    let graveyard = PLAYER_AT + vec2(0.0, 12.0 * TILE);

    world.place(id, graveyard);
    world.set_prototypes(vec![grown("objPumpkin"), grown("objNightshade")]);
    press(&mut world, id);

    let spawned: Vec<&Object> = world.map().objects().iter().collect();
    let ids: std::collections::BTreeSet<u32> = spawned.iter().map(|object| object.id).collect();

    assert!(spawned.len() > 100);
    assert_eq!(ids.len(), spawned.len());
    assert!(
        spawned
            .iter()
            .all(|object| object.position.distance(graveyard) > 8.0)
    );
    assert!(
        world
            .take_changes()
            .iter()
            .any(|change| matches!(change, Change::Spawned(_)))
    );
}

#[test]
fn use_items_are_not_swung_in_a_mirror_without_effect() {
    let (mut world, id) = holding(BERRY);

    world.step(&BTreeMap::from([(
        id,
        Command {
            direction: Vec2::ZERO,
            swing: Some(TREE_AT),
            pointer: None,
        },
    )]));

    assert!(
        !world.player(id).unwrap().swing.started,
        "nothing to eat for"
    );
}
