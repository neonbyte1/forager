//! Combines a world with what only `data.win` knows: what objects look like, what
//! space they take and how they behave.

use std::time::{SystemTime, UNIX_EPOCH};

use forager_assets::Assets;
use forager_sim::{
    Area, Biome, Door, Kind, LAND_TILES, LANTERN_DOWN, Layer, Map, Object, ROOM_OBJECTS, Room,
    TILE, Vec2, World, vec2,
};

use crate::Slot;

const PLAYER_OBJECT: &str = "objPlayer";
const WALL: &str = "parSolid";
const WAY_OUT: &str = "objDoorBackToGame";
const SPACE_TOWER: &str = "objSpaceTower";
/// Which object opens which room. Space towers depend on their biome.
const ENTRANCES: [(&str, &str); 7] = [
    ("objMuseum", "rmMuseum"),
    ("objDruidTree", "rmDruidTreeInterior"),
    ("objWizardTower", "rmWizardTowerInterior"),
    ("objAncientTombEntrance", "rmAncientTomb"),
    ("objFireTempleEntrance", "rmFireTemple"),
    ("objCrystalCaveEntrance", "rmCrystalCave"),
    ("objSkullMazeEntrance", "rmSkullMaze"),
];
/// The lanterns of the volcano tower that are out on entering, from its corner.
const LANTERNS_OUT: [(f32, f32); 19] = [
    (384.0, 304.0),
    (336.0, 304.0),
    (240.0, 304.0),
    (240.0, 352.0),
    (288.0, 352.0),
    (432.0, 352.0),
    (480.0, 352.0),
    (432.0, 400.0),
    (240.0, 400.0),
    (288.0, 448.0),
    (384.0, 496.0),
    (432.0, 496.0),
    (480.0, 496.0),
    (240.0, 496.0),
    (240.0, 544.0),
    (288.0, 544.0),
    (336.0, 544.0),
    (432.0, 544.0),
    (480.0, 544.0),
];
const LANTERN: &str = "objVolcanoPushDownPillar";
/// Where the first room starts, well clear of the overworld, and the room between two.
const ROOMS_LEFT: f32 = 2000.0;
const ROOM_SPACING: f32 = 2000.0;
const SOLID: &str = "parSolid";
const RESOURCE: &str = "parNatural";
const PLANT: &str = "parHerb";

/// The world of a loaded save and where its player stood.
pub fn world_of(slot: Slot, assets: &Assets) -> (World, Vec2) {
    let player = slot.player;
    let mut slot = slot;

    furnish(&mut slot.map, assets);
    add_rooms(&mut slot.map, assets);

    let mut world = stocked(slot);

    world.set_body(player_body(assets));

    // Loot must differ from run to run; where it starts does not matter.
    if let Ok(since) = SystemTime::now().duration_since(UNIX_EPOCH) {
        world.reseed(since.as_nanos() as u64);
    }

    (world, player)
}

/// A world holding what a save holds. Drops are numbered in the save's order, which
/// writing back relies on.
pub(crate) fn stocked(slot: Slot) -> World {
    let mut world = World::new(slot.map);

    world.set_inventory(slot.inventory);
    world.set_pillars(slot.pillars);
    world.set_sockets(&slot.sockets);
    world.set_character(slot.character);

    for (category, item) in slot.gear {
        world.set_gear(&category, &item);
    }

    for (item, count, position) in slot.drops {
        world.drop_item(item, count, position);
    }

    // Loading is not something that happened in the game.
    world.take_changes();

    world
}

/// Builds the inside of every building that stands in the world and makes its
/// entrance lead there. Host and guests build the same from their own game files.
pub fn add_rooms(map: &mut Map, assets: &Assets) {
    let entrances: Vec<(usize, String)> = map
        .objects()
        .iter()
        .enumerate()
        .filter_map(|(index, object)| Some((index, room_of(&object.name, object.position)?)))
        .collect();
    let mut built: Vec<String> = Vec::new();
    let mut next_id = ROOM_OBJECTS;

    for (entrance, name) in entrances {
        let number = match built.iter().position(|done| *done == name) {
            Some(number) => number,
            None => {
                let Ok(data) = assets.room(&name) else {
                    continue;
                };
                let corner = vec2(ROOMS_LEFT + built.len() as f32 * ROOM_SPACING, 0.0);
                let size = vec2(data.width as f32, data.height as f32);
                let mut room = Room {
                    area: Area {
                        min: corner,
                        max: corner + size,
                    },
                    entry: corner + size * 0.5,
                    layers: data
                        .layers
                        .into_iter()
                        .map(|layer| Layer {
                            tileset: layer.tileset,
                            columns: layer.columns as usize,
                            tiles: layer.tiles,
                        })
                        .collect(),
                    decor: data
                        .decor
                        .into_iter()
                        .map(|placed| (placed.sprite, corner + Vec2::from(placed.position)))
                        .collect(),
                };
                let mut objects = Vec::new();

                for placed in data.instances {
                    let position = corner + Vec2::from(placed.position);

                    if placed.object == PLAYER_OBJECT {
                        room.entry = position;

                        continue;
                    }

                    if let Some(mut object) =
                        room_object(assets, &placed.object, position, placed.scale, next_id)
                    {
                        if object.name == LANTERN && LANTERNS_OUT.contains(&placed.position) {
                            object.frame = LANTERN_DOWN;
                        }

                        objects.push(object);
                        next_id += 1;
                    }
                }

                map.add_room(room, objects);
                built.push(name);

                built.len() - 1
            }
        };

        map.objects_mut()[entrance].door = Some(Door::Into(number));
    }
}

fn room_of(object: &str, position: Vec2) -> Option<String> {
    if object == SPACE_TOWER {
        let land = (position / (TILE * LAND_TILES as f32)).as_uvec2();
        let biome = match Biome::of_land(land.x as usize, land.y as usize) {
            Biome::Graveyard => "Graveyard",
            Biome::Desert => "Desert",
            Biome::Snow => "Snow",
            Biome::Volcano => "Volcano",
            Biome::Grass => return None,
        };

        return Some(format!("rm{biome}SpaceTower"));
    }

    ENTRANCES
        .iter()
        .find(|(name, _)| *name == object)
        .map(|&(_, room)| room.to_owned())
}

/// An object as a room places it, or `None` for markers that neither show nor block.
fn room_object(
    assets: &Assets,
    name: &str,
    position: Vec2,
    scale: (f32, f32),
    id: u32,
) -> Option<Object> {
    let info = assets.object(name)?;
    let wall = name == WALL;
    let shape = info.mask.or(info.sprite);
    let mut extent = shape.map_or_else(Area::default, |shape| area(assets, shape));

    // Walls are one block stretched to size.
    extent.min *= Vec2::from(scale);
    extent.max *= Vec2::from(scale);

    let object = Object {
        id,
        name: name.to_owned(),
        sprite: info
            .sprite
            .filter(|_| !wall && info.visible)
            .map(str::to_owned),
        frame: 0,
        position,
        health: 1.0,
        kind: kind(&info.ancestors),
        extent,
        solid: wall || info.ancestors.contains(&SOLID),
        job: None,
        storage: Vec::new(),
        door: (name == WAY_OUT).then_some(Door::Out),
    };

    (object.solid || object.sprite.is_some() || object.door.is_some()).then_some(object)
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
