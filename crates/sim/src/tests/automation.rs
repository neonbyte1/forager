//! Farming, animals, fishing, markets, machines and the rest of what runs on its
//! own.

use std::collections::BTreeMap;

use crate::registry::{self, id};
use crate::{
    COIN, Change, Character, Dirt, Inventory, Kind, Object, Orb, PlayerId, Toolbar, Upkeep, Vec2,
    World, cell, vec2,
};

use super::gathering::{PLAYER_AT, TREE_AT, lying, swing, tick, tree, world};

const SECOND: u32 = 60;
const BESIDE: Vec2 = TREE_AT;

fn idle(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        tick(world, &BTreeMap::new());
    }
}

fn thing(id: u32, name: &str, position: Vec2) -> Object {
    Object {
        name: name.to_owned(),
        kind: Kind::Other,
        health: 10.0,
        max_health: 10,
        solid: false,
        ..tree(id, position)
    }
}

fn building(id: u32, name: &str, number: u8, position: Vec2) -> Object {
    Object {
        structure: Some(number),
        ..thing(id, name, position)
    }
}

fn carry(world: &mut World, items: &[(u16, u32)]) {
    let mut inventory = Inventory::empty(16);

    for &(item, count) in items {
        assert!(inventory.add(registry::key(item), count));
    }

    inventory.coins = world.inventory().coins;
    world.set_inventory(inventory);
}

/// Puts one item in hand.
fn hold(world: &mut World, item: u16, count: u32) {
    carry(world, &[(item, count)]);
    world.set_toolbar(Toolbar {
        gear: Vec::new(),
        items: vec![registry::key(item).to_owned()],
        selected: 0,
    });
}

fn carried(world: &World, item: u16) -> u32 {
    world.stock(registry::key(item))
}

fn skilled(skills: &[u16]) -> Character {
    Character {
        skills: skills.iter().copied().collect(),
        ..Character::default()
    }
}

fn first(world: &World) -> &Object {
    &world.map().objects()[0]
}

fn upkeep(world: &World) -> Upkeep {
    first(world).upkeep
}

fn press(world: &mut World, id: PlayerId, aim: Vec2) {
    tick(world, &swing(id, aim));
    idle(world, SECOND);
}

fn prototype(name: &str, kind: Kind) -> Object {
    Object {
        name: name.to_owned(),
        kind,
        ..thing(0, name, Vec2::ZERO)
    }
}

const DRY: Dirt = Dirt {
    irrigated: false,
    frame: 0,
};

#[test]
fn a_seed_goes_into_bare_dirt_only_and_within_reach() {
    let (mut world, id) = world(Vec::new());

    world.set_prototypes(vec![prototype("objWheat", Kind::Plant)]);
    hold(&mut world, 106, 3);

    press(&mut world, id, BESIDE);
    assert!(world.map().objects().is_empty(), "no dirt there");
    assert_eq!(carried(&world, 106), 3);

    world.apply(Change::Dug(cell(vec2(160.0, 100.0)), DRY));
    press(&mut world, id, vec2(160.0, 100.0));
    assert!(world.map().objects().is_empty(), "too far");

    world.apply(Change::Dug(cell(BESIDE), DRY));
    press(&mut world, id, BESIDE);
    assert_eq!(first(&world).name, "objWheat");
    assert!(world.grows(first(&world).id));
    assert_eq!(carried(&world, 106), 2);

    press(&mut world, id, BESIDE);
    assert_eq!(world.map().objects().len(), 1, "one plant a tile");
    assert_eq!(carried(&world, 106), 2);
}

#[test]
fn bottled_water_wets_dry_dirt_and_leaves_the_bottle() {
    let (mut world, id) = world(Vec::new());
    let at = cell(BESIDE);

    hold(&mut world, id::BOTTLED_WATER, 1);
    world.apply(Change::Dug(at, DRY));
    press(&mut world, id, BESIDE);

    assert!(world.map().dirt_at(at).unwrap().irrigated);
    assert_eq!(carried(&world, id::BOTTLED_WATER), 0);
    assert_eq!(carried(&world, id::BOTTLE), 1);
}

#[test]
fn dirt_goes_away_after_two_minutes_unless_something_grows_on_it() {
    let bare = cell(vec2(200.0, 200.0));
    let planted = cell(BESIDE);
    let plant = Object {
        kind: Kind::Plant,
        ..thing(0, "objWheat", (planted.as_vec2() + 0.5) * 16.0)
    };
    let (mut world, _) = world(vec![plant]);

    world.apply(Change::Dug(bare, DRY));
    world.apply(Change::Dug(planted, DRY));
    idle(&mut world, 119 * SECOND);
    assert!(world.map().dirt_at(bare).is_some());

    idle(&mut world, 2 * SECOND);
    assert!(world.map().dirt_at(bare).is_none());
    assert!(world.map().dirt_at(planted).is_some());
}

#[test]
fn a_sprinkler_wets_the_nine_tiles_around_it_and_no_more() {
    let at = vec2(200.0, 200.0);
    let (mut world, _) = world(vec![building(0, "objSprinkler", 16, at)]);
    let near = cell(at) + glam::IVec2::new(1, 1);
    let far = cell(at) + glam::IVec2::new(2, 0);

    world.apply(Change::Dug(near, DRY));
    world.apply(Change::Dug(far, DRY));
    idle(&mut world, 3 * SECOND);

    assert!(world.map().dirt_at(near).unwrap().irrigated);
    assert!(!world.map().dirt_at(far).unwrap().irrigated);
}

#[test]
fn a_chicken_gives_an_egg_and_then_has_to_rest() {
    let (mut world, id) = world(vec![thing(0, "objChicken", BESIDE)]);

    assert!(world.use_object(id, 0));
    assert_eq!(lying(&world, registry::key(id::EGG)), 1);

    let rest = upkeep(&world).pet;

    assert!((30 * SECOND..=90 * SECOND).contains(&rest));
    assert!(!world.use_object(id, 0), "nothing yet");
    assert_eq!(lying(&world, registry::key(id::EGG)), 1);
}

#[test]
fn an_animals_rest_runs_out_twice_as_fast_while_seen() {
    let (mut world, id) = world(vec![thing(0, "objSheep", BESIDE)]);

    assert!(world.use_object(id, 0));

    let rest = upkeep(&world).pet;

    idle(&mut world, 20);
    assert_eq!(upkeep(&world).pet, rest - 40);
}

#[test]
fn feed_fills_an_animal_and_is_used_up() {
    let (mut world, id) = world(vec![thing(0, "objSheep", BESIDE)]);

    hold(&mut world, 87, 2);
    press(&mut world, id, BESIDE);

    let fiber = lying(&world, registry::key(id::FIBER)) + carried(&world, id::FIBER);

    assert!((4..=8).contains(&fiber), "{fiber}");
    assert_eq!(carried(&world, 87), 1);
    assert!(upkeep(&world).pet > 0);
}

#[test]
fn a_bottle_takes_milk_from_a_cow_and_a_butterfly_whole() {
    let (mut world, id) = world(vec![thing(0, "objCow", BESIDE)]);

    hold(&mut world, id::BOTTLE, 2);
    press(&mut world, id, BESIDE);

    assert_eq!(carried(&world, 61), 1);
    assert_eq!(carried(&world, id::BOTTLE), 1);
    assert_eq!(world.map().objects().len(), 1);

    let (mut world, id) = self::world(vec![thing(0, "objButterfly", BESIDE)]);

    hold(&mut world, id::BOTTLE, 1);
    press(&mut world, id, BESIDE);

    assert_eq!(carried(&world, 14), 1);
    assert!(world.map().objects().is_empty());
}

/// Water from the third column east of the player's.
fn shore(world: &mut World) {
    for column in 8..20 {
        for row in 0..12 {
            world
                .map_mut()
                .set_tile((column, row).into(), crate::Tile::default());
        }
    }
}

#[test]
fn a_line_waits_for_a_bite_and_walking_off_lands_it() {
    let (mut world, id) = world(Vec::new());

    shore(&mut world);
    hold(&mut world, id::FISHING_ROD, 1);
    press(&mut world, id, BESIDE);
    assert_eq!(world.scene().bobbers.len(), 1);
    assert_eq!(world.scene().bobbers[0].catch, None);

    // The longest a fish takes to bite; a missed one comes back.
    let mut bitten = false;

    for _ in 0..40 * SECOND {
        idle(&mut world, 1);

        if world.scene().bobbers[0].catch.is_some() {
            bitten = true;

            break;
        }
    }

    assert!(bitten);
    world.place(id, PLAYER_AT - vec2(40.0, 0.0));
    idle(&mut world, 2);

    assert!(world.scene().bobbers.is_empty());
    assert!(!world.drops().is_empty());
}

#[test]
fn nothing_is_cast_where_there_is_no_water() {
    let (mut world, id) = world(Vec::new());

    hold(&mut world, id::FISHING_ROD, 1);
    press(&mut world, id, BESIDE);

    assert!(world.scene().bobbers.is_empty());
}

#[test]
fn a_trap_catches_keeps_the_fish_and_hands_it_over() {
    let (mut world, id) = world(vec![building(0, "objFishTrap", 12, BESIDE)]);

    idle(&mut world, SECOND);

    let catch = upkeep(&world).catch.unwrap();
    let next = world.building(0).unwrap().fish;

    assert!(next >= 60 * SECOND);
    idle(&mut world, SECOND);
    assert_eq!(world.building(0).unwrap().fish, next, "waits to be emptied");

    assert!(world.use_object(id, 0));
    assert_eq!(upkeep(&world).catch, None);
    assert_eq!(lying(&world, registry::key(catch)), 1);
}

fn market() -> (World, PlayerId) {
    let (mut world, id) = world(vec![building(0, "objMarket", 21, vec2(100.0, 132.0))]);

    world.apply(Change::Stock(0, vec![(id::STONE, 5, 3), (id::COAL, 0, 9)]));

    (world, id)
}

#[test]
fn a_market_sells_what_can_be_paid_and_nothing_else() {
    let (mut world, id) = market();

    world.buy(id, 0, 0, false);
    assert_eq!(carried(&world, id::STONE), 0, "no coins");

    let mut inventory = world.inventory().clone();

    inventory.coins = 10.0;
    world.set_inventory(inventory);
    world.buy(id, 0, 1, true);
    assert_eq!(world.inventory().coins, 10.0, "sold out");

    world.buy(id, 0, 0, true);
    assert_eq!(carried(&world, id::STONE), 3);
    assert_eq!(world.inventory().coins, 1.0);
    assert_eq!(world.building(0).unwrap().stock[0], (id::STONE, 2, 3));

    world.place(id, vec2(400.0, 400.0));
    world.buy(id, 0, 0, false);
    assert_eq!(carried(&world, id::STONE), 3, "out of reach");
}

#[test]
fn selling_at_a_market_drops_the_value_in_coins() {
    let (mut world, id) = market();

    carry(&mut world, &[(id::RUBY, 3)]);
    world.sell_at(id, 0, 0, false);
    assert_eq!(carried(&world, id::RUBY), 2);
    assert_eq!(lying(&world, COIN), 50);
    assert_eq!(world.vitals().experience, 0.0);

    world.set_character(skilled(&[25]));
    world.sell_at(id, 0, 0, true);
    assert_eq!(carried(&world, id::RUBY), 0);
    assert_eq!(world.vitals().experience, 18.0);
}

#[test]
fn markets_restock_when_the_timer_runs_out() {
    let (mut world, _) = market();

    world.set_market_restock(2.0);
    idle(&mut world, 1);
    assert_eq!(world.building(0).unwrap().stock[0].0, id::STONE);

    idle(&mut world, 1);
    assert_eq!(world.market_restock(), crate::RESTOCK_TICKS);
    assert_eq!(world.building(0).unwrap().stock.len(), 3);
}

#[test]
fn a_bank_makes_a_coin_every_ten_seconds_and_hands_them_out() {
    let (mut world, id) = world(vec![building(0, "objBank", 22, vec2(100.0, 132.0))]);

    idle(&mut world, 21 * SECOND);
    assert_eq!(upkeep(&world).stored, 2);
    assert_eq!(world.bank_coins(), 2);

    assert!(world.use_object(id, 0));
    assert_eq!(upkeep(&world).stored, 0);
    assert_eq!(lying(&world, COIN), 2);
}

#[test]
fn a_slot_machine_takes_its_price_and_stops_reel_by_reel() {
    let (mut world, id) = world(vec![building(0, "objSlotMachine", 24, vec2(100.0, 132.0))]);

    assert!(!world.play_slots(id, 0), "cannot pay");

    let mut inventory = world.inventory().clone();

    inventory.coins = 250.0;
    world.set_inventory(inventory);
    assert!(world.play_slots(id, 0));
    assert_eq!(world.inventory().coins, 150.0);
    assert!(!world.play_slots(id, 0), "one game at a time");

    let before = world.slot_games()[0].reels;

    world.stop_reel(id);
    idle(&mut world, SECOND);

    let game = &world.slot_games()[0];

    assert_eq!(game.reels[0], before[0]);
    world.stop_reel(id);
    world.stop_reel(id);
    assert!(world.slot_games().is_empty());
}

fn vault() -> (World, PlayerId) {
    let mut object = building(0, "objVault", 20, vec2(100.0, 132.0));

    object.storage = vec![None; 6];
    object.locks = vec![None; 6];

    world(vec![object])
}

#[test]
fn a_vault_takes_one_or_a_stack_and_gives_them_back() {
    let (mut world, id) = vault();

    carry(&mut world, &[(id::STONE, 5)]);
    world.store(id, 0, 0, false);
    assert_eq!(first(&world).storage[0].as_ref().unwrap().1, 1);

    world.store(id, 0, 0, true);
    assert_eq!(first(&world).storage[0].as_ref().unwrap().1, 5);
    assert_eq!(world.inventory().slots[0], None);

    world.withdraw(id, 0, 0, false);
    assert_eq!(world.inventory().slots[0].as_ref().unwrap().1, 1);
}

#[test]
fn a_slot_of_a_vault_is_locked_only_with_the_skill_and_then_refuses_others() {
    let (mut world, id) = vault();

    carry(&mut world, &[(id::STONE, 1), (id::COAL, 1)]);
    world.store(id, 0, 0, true);
    world.lock_slot(id, 0, 0);
    assert_eq!(first(&world).locks[0], None);

    world.set_character(skilled(&[22]));
    world.lock_slot(id, 0, 0);
    assert_eq!(first(&world).locks[0].as_deref(), Some("Forager.stone"));

    world.withdraw(id, 0, 0, true);
    world.store(id, 0, 1, true);
    assert_eq!(first(&world).storage[0], None, "kept for stone");
}

#[test]
fn a_mining_rod_wears_down_rocks_in_its_radius_only() {
    let mut near = tree(1, vec2(340.0, 300.0));
    let mut far = tree(2, vec2(500.0, 300.0));

    near.health = 40.0;
    far.health = 40.0;

    let rod = building(0, "objMiningRod", 4, vec2(300.0, 300.0));
    let (mut world, _) = world(vec![rod, near, far]);

    idle(&mut world, 5 * SECOND);

    assert!(world.map().objects()[1].health < 40.0);
    assert_eq!(world.map().objects()[2].health, 40.0);
}

#[test]
fn a_quarry_counts_up_to_its_rocks() {
    let mut quarry = building(0, "objQuarry", 18, vec2(300.0, 300.0));

    quarry.upkeep.work = crate::QUARRY_START;

    let (mut world, _) = world(vec![quarry]);

    idle(&mut world, SECOND);
    assert_eq!(upkeep(&world).work, crate::QUARRY_START + 60);

    idle(&mut world, 5 * SECOND);
    assert!(upkeep(&world).work < crate::QUARRY_START, "starts over");
}

#[test]
fn nuclear_machinery_turns_a_furnace_but_not_a_vault() {
    let (mut world, id) = world(vec![building(0, "objFurnace", 1, BESIDE)]);

    hold(&mut world, id::NUCLEAR_MACHINERY, 2);
    press(&mut world, id, BESIDE);
    assert!(upkeep(&world).nuclear);
    assert_eq!(first(&world).structure, Some(81));
    assert_eq!(first(&world).sprite.as_deref(), Some("sprNuclearFurnace"));
    assert_eq!(carried(&world, id::NUCLEAR_MACHINERY), 1);

    press(&mut world, id, BESIDE);
    assert_eq!(carried(&world, id::NUCLEAR_MACHINERY), 1, "only once");

    let (mut world, id) = self::world(vec![building(0, "objVault", 20, BESIDE)]);

    hold(&mut world, id::NUCLEAR_MACHINERY, 1);
    press(&mut world, id, BESIDE);
    assert_eq!(carried(&world, id::NUCLEAR_MACHINERY), 1);
}

#[test]
fn a_spirit_orb_is_spent_on_one_offer_and_hearts_stop_at_eighteen() {
    let (mut world, id) = world(Vec::new());
    let energy = world.vitals().max_energy;

    carry(&mut world, &[(192, 2)]);
    world.spend_orb(id, Orb::Stamina);
    assert_eq!(world.vitals().max_energy, energy + 24.0);
    assert_eq!(carried(&world, 192), 1);

    let mut vitals = *world.vitals();

    vitals.max_hp = 18;
    world.set_vitals(vitals);
    world.spend_orb(id, Orb::Heart);
    assert_eq!(world.vitals().max_hp, 18);
    assert_eq!(carried(&world, 192), 1);
}

#[test]
fn an_atomic_bomb_falls_and_flattens_what_grows_but_spares_buildings() {
    let rock = tree(0, vec2(300.0, 100.0));
    let vault = building(1, "objVault", 20, vec2(200.0, 100.0));
    let (mut world, id) = world(vec![rock, vault]);

    hold(&mut world, id::ATOMIC_BOMB, 1);
    tick(&mut world, &swing(id, BESIDE));
    assert!(world.atomic_bomb().is_some());
    assert_eq!(world.map().objects().len(), 2);

    idle(&mut world, 2 * SECOND);
    assert!(world.atomic_bomb().is_none());
    assert_eq!(world.map().objects().len(), 1);
    assert_eq!(world.map().objects()[0].name, "objVault");
}

#[test]
fn a_dye_colours_and_the_remover_is_kept() {
    let (mut world, id) = world(vec![thing(0, "objWell", BESIDE)]);

    hold(&mut world, 220, 1);
    press(&mut world, id, BESIDE);
    assert!(upkeep(&world).dye.is_some());
    assert_eq!(carried(&world, 220), 0);
    assert_eq!(carried(&world, id::BOTTLE), 1);

    hold(&mut world, 231, 1);
    press(&mut world, id, BESIDE);
    assert_eq!(upkeep(&world).dye, None);
    assert_eq!(carried(&world, 231), 1);
}

#[test]
fn a_gate_opens_and_shuts_and_fences_join_it() {
    let (mut world, id) = world(Vec::new());

    world.set_prototypes(vec![
        Object {
            solid: true,
            ..prototype("objGate", Kind::Other)
        },
        prototype("objFence", Kind::Other),
    ]);

    let mut inventory = Inventory::empty(4);

    // Wooden fence and gate.
    assert!(inventory.add(registry::key(199), 1));
    assert!(inventory.add(registry::key(200), 1));
    world.set_inventory(inventory);

    assert!(world.put_down(id, registry::key(199), cell(vec2(104.0, 116.0))));
    assert!(world.put_down(id, registry::key(200), cell(vec2(120.0, 116.0))));

    let fence = &world.map().objects()[0];
    let gate = &world.map().objects()[1];
    let (gate_id, closed) = (gate.id, gate.frame);

    assert_eq!(fence.frame, 2, "joined to the east");
    assert!(gate.solid);
    world.place(id, vec2(122.0, 104.0));
    assert!(world.use_object(id, gate_id));
    assert_eq!(world.map().objects()[1].frame, closed + 1);
    assert!(!world.map().objects()[1].solid);
}

#[test]
fn a_locomotive_follows_the_rails_to_their_end() {
    let start = vec2(104.0, 120.0);
    let (mut world, id) = world(vec![building(0, "objLocomotive", 41, start)]);

    for column in 0..6 {
        world.apply(Change::Floor(
            cell(start) + glam::IVec2::new(column, 0),
            Some(crate::RAILROAD),
        ));
    }

    assert!(world.use_object(id, 0));

    let east = crate::Command {
        direction: vec2(1.0, 0.0),
        ..crate::Command::default()
    };

    tick(&mut world, &BTreeMap::from([(id, east)]));
    idle(&mut world, SECOND);
    assert_eq!(first(&world).position, start + vec2(80.0, 0.0));
    assert_eq!(world.player(id).unwrap().position, first(&world).position);

    assert!(world.use_object(id, 0), "gets off");
    assert!(!world.is_driving(id));
}

#[test]
fn a_deer_leaves_single_finds_and_teaches() {
    let mut deer = thing(0, "objMagicDeer", BESIDE);

    deer.health = 1.0;
    deer.xp = 20;

    let (mut world, id) = world(vec![deer]);

    press(&mut world, id, BESIDE);

    assert!(world.map().objects().is_empty());
    assert!(world.drops().iter().all(|drop| drop.count <= 8));
    assert!(world.vitals().experience >= 20.0);
}

#[test]
fn a_droid_empties_a_trap_and_collects_from_an_animal() {
    let mut sheep = thing(0, "objSheep", BESIDE);
    let mut trap = building(1, "objFishTrap", 12, vec2(140.0, 100.0));

    sheep.upkeep.pet = 0;
    trap.upkeep.catch = Some(67);

    let (mut world, _) = world(vec![sheep, trap]);

    // Long before the next catch.
    world.set_building(
        1,
        crate::Building {
            fish: 100 * SECOND,
            ..crate::Building::default()
        },
    );

    world.set_droids(
        vec![
            crate::Droid::new(1, PLAYER_AT),
            crate::Droid::new(2, PLAYER_AT),
        ],
        0,
    );
    idle(&mut world, 2 * SECOND);

    assert!(world.map().objects()[0].upkeep.pet > 0);
    assert_eq!(world.map().objects()[1].upkeep.catch, None);
}

#[test]
fn a_thunder_charge_speeds_a_station_only_while_it_lasts() {
    let (mut world, _) = world(vec![building(0, "objBank", 22, vec2(300.0, 300.0))]);

    world.electrify(0);
    idle(&mut world, 1);
    assert!(world.is_charged(0));

    idle(&mut world, 5);
    assert!(!world.is_charged(0));
}
