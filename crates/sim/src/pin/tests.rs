use crate::tests::gathering::{PLAYER_AT, world};
use crate::{PICKAXE, Pin, Species, Toolbar, World};

const BERRY: &str = "Forager.berry";
const SWORD: &str = "Forager.Sword";

fn bar(world: &World) -> Vec<&str> {
    world.hotbar(PLAYER_AT).collect()
}

#[test]
fn a_locked_hotbar_keeps_what_it_held() {
    let (mut world, _) = world(Vec::new());
    let mut inventory = world.inventory().clone();

    assert!(inventory.add(BERRY, 2));
    world.set_inventory(inventory);
    world.set_toolbar(Toolbar {
        gear: vec![PICKAXE.to_owned()],
        items: vec![BERRY.to_owned()],
        selected: 0,
    });

    let before: Vec<String> = bar(&world).into_iter().map(str::to_owned).collect();

    world.lock_toolbar(true);
    world.flag_item(BERRY, false);
    world.toggle_gear(PICKAXE);

    assert_eq!(bar(&world), before);
    // Flagging does nothing while locked; the gear box only shows later.
    assert_eq!(world.toolbar().items, [BERRY]);
    assert!(world.toolbar().gear.is_empty());

    world.lock_toolbar(false);

    assert_eq!(bar(&world), [BERRY]);
}

#[test]
fn only_gear_that_can_be_held_takes_a_place() {
    let (mut world, _) = world(Vec::new());
    let before = world.toolbar().clone();

    world.toggle_gear("Forager.Backpack");
    world.toggle_gear("no such category");

    assert_eq!(world.toolbar(), &before);

    world.set_toolbar(Toolbar {
        gear: Vec::new(),
        items: Vec::new(),
        selected: 0,
    });
    world.toggle_gear(SWORD);

    assert_eq!(world.toolbar().gear, [SWORD]);
}

#[test]
fn only_what_exists_is_pinned_and_ordering_it_takes_the_pin_off() {
    let (mut world, _) = world(Vec::new());

    world.set_pin(Some(Pin::Item(u16::MAX)));
    assert_eq!(world.pin(), None);

    world.set_pin(Some(Pin::Item(1)));
    world.unpin_item(2);
    assert_eq!(world.pin(), Some(Pin::Item(1)));

    world.unpin_item(1);
    assert_eq!(world.pin(), None);
}

#[test]
fn a_boss_of_a_save_keeps_the_deaths_it_saw() {
    let (mut world, _) = world(Vec::new());

    assert!(world.summon_overlord(Species::SlimeKing, PLAYER_AT));

    let king = world.enemies()[0].id;

    world.set_boss_deaths(king, 3);

    assert_eq!(
        world.boss_lives().collect::<Vec<_>>(),
        [(Species::SlimeKing, 2)]
    );
    assert_eq!(World::deaths_before(&world.enemies()[0], 7), 4);

    world.set_boss_deaths(king, 5);

    assert!(world.enemies().is_empty());
}
