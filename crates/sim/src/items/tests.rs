use crate::{Map, PlayerId, Toolbar, Vec2, World};

const STONE: &str = "Forager.stone";
const WOOD: &str = "Forager.wood";

fn world() -> (World, PlayerId) {
    let mut world = World::new(Map::open(Vec2::splat(320.0)));
    let player = world.join(Vec2::splat(160.0));
    let mut inventory = world.inventory().clone();

    inventory.slots = vec![None; 4];
    inventory.add(WOOD, 3);
    inventory.add(STONE, 5);
    world.set_inventory(inventory);
    world.take_changes();

    (world, player)
}

fn carried(world: &World) -> Vec<Option<(&str, u32)>> {
    world
        .inventory()
        .slots
        .iter()
        .map(|slot| slot.as_ref().map(|(item, count)| (item.as_str(), *count)))
        .collect()
}

#[test]
fn discarding_takes_all_of_one_item_and_nothing_else() {
    let (mut world, player) = world();

    world.discard(player, WOOD);

    assert_eq!(carried(&world), [None, Some((STONE, 5)), None, None]);
}

#[test]
fn swapping_past_the_inventory_changes_nothing() {
    let (mut world, _) = world();

    world.swap_slots(0, 4);

    assert_eq!(
        carried(&world),
        [Some((WOOD, 3)), Some((STONE, 5)), None, None]
    );
    assert!(world.take_changes().is_empty());
}

#[test]
fn selling_takes_the_skill_for_it() {
    let (mut world, player) = world();

    world.sell(player, WOOD);

    assert_eq!(world.stock(WOOD), 3);
    assert!(world.take_changes().is_empty());
}

#[test]
fn only_real_items_are_flagged_for_the_hotbar_and_once() {
    let (mut world, _) = world();

    world.set_toolbar(Toolbar {
        gear: Vec::new(),
        items: Vec::new(),
        selected: 0,
    });
    world.flag_item("Forager.nothing", true);
    world.flag_item(WOOD, true);
    world.flag_item(WOOD, true);

    assert_eq!(world.toolbar().items, [WOOD]);

    world.flag_item(WOOD, false);

    assert!(world.toolbar().items.is_empty());
}

#[test]
fn putting_down_what_is_not_carried_builds_nothing() {
    let (mut world, player) = world();

    assert!(!world.put_down(player, "Forager.furnace", crate::IVec2::ZERO));
    assert!(world.map().objects().is_empty());
}
