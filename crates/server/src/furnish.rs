//! Combines a world with what only `data.win` knows: what objects look like, what
//! space they take and how they behave.

use forager_assets::Assets;
use forager_sim::{Area, Inventory, Kind, Map, Vec2, World};

use crate::Slot;

const PLAYER_OBJECT: &str = "objPlayer";
const SOLID: &str = "parSolid";
const RESOURCE: &str = "parNatural";
const PLANT: &str = "parHerb";
/// The inventory of a game without a save.
const OPEN_SLOTS: usize = 16;

/// The world of a loaded save and where its player stood.
pub fn world_of(slot: Slot, assets: &Assets) -> (World, Vec2) {
    let mut map = slot.map;

    furnish(&mut map, assets);

    let mut world = stocked(map, slot.inventory, slot.drops);

    world.set_body(player_body(assets));

    (world, slot.player)
}

/// A world holding what a save holds. Drops are numbered in the save's order, which
/// writing back relies on.
pub(crate) fn stocked(map: Map, inventory: Inventory, drops: Vec<(String, u32, Vec2)>) -> World {
    let mut world = World::new(map);

    world.set_inventory(inventory);

    for (item, count, position) in drops {
        world.drop_item(item, count, position);
    }

    // Loading is not something that happened in the game.
    world.take_changes();

    world
}

/// Empty ground of the given size.
pub fn open_world(size: Vec2) -> World {
    let mut world = World::new(Map::open(size));

    world.set_inventory(Inventory::empty(OPEN_SLOTS));

    world
}

/// Fills in each object's sprite, extent and behaviour.
pub fn furnish(map: &mut Map, assets: &Assets) {
    for object in map.objects_mut() {
        let Some(info) = assets.object(&object.name) else {
            continue;
        };

        if object.sprite.is_none() {
            object.sprite = info.sprite.map(str::to_owned);
        }

        object.kind = kind(&info.ancestors);
        object.solid = info.ancestors.contains(&SOLID);

        if let Some(shape) = info.mask.or(info.sprite).or(object.sprite.as_deref()) {
            object.extent = area(assets, shape);
        }
    }
}

/// The space a player takes up.
pub fn player_body(assets: &Assets) -> Area {
    assets
        .object(PLAYER_OBJECT)
        .and_then(|info| info.mask.or(info.sprite))
        .map_or_else(Area::default, |shape| area(assets, shape))
}

fn area(assets: &Assets, sprite: &str) -> Area {
    assets
        .collision_box(sprite)
        .map_or_else(Area::default, |(min, max)| Area {
            min: min.into(),
            max: max.into(),
        })
}

fn kind(ancestors: &[&str]) -> Kind {
    if ancestors.contains(&RESOURCE) {
        Kind::Resource
    } else if ancestors.contains(&PLANT) {
        Kind::Plant
    } else {
        Kind::Other
    }
}

#[cfg(test)]
mod tests;
