//! Combines a world with what only `data.win` knows: what objects look like, what
//! space they take and how they behave.

use std::time::{SystemTime, UNIX_EPOCH};

use forager_assets::Assets;
use forager_sim::{
    Area, Biome, Door, Droid, Kind, LAND_TILES, LANTERN_DOWN, Layer, Map, Object, ROOM_OBJECTS,
    Room, SPAWNABLE, TILE, Upkeep, Vec2, World, ZONE, dress, registry, vec2,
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
const DOORWAY: &str = "objDungeonDoorway";
/// Degrees.
const QUARTER_TURN: f32 = 90.0;
const SKULL_MAZE: &str = "rmSkullMaze";
/// The skeletons of the skull maze that are the big kind, from its corner.
const BIG_SKELETONS: [(f32, f32); 4] = [
    (832.0, 1192.0),
    (1152.0, 176.0),
    (1216.0, 176.0),
    (840.0, 880.0),
];
/// Where the first room starts, well clear of the overworld, and the room between two.
const ROOMS_LEFT: f32 = 2000.0;
const ROOM_SPACING: f32 = 2000.0;
const SOLID: &str = "parSolid";
const RESOURCE: &str = "parNatural";
const PLANT: &str = "parHerb";
const STRUCTURE: &str = "parStructure";
const PLANT_EXPERIENCE: u32 = 1;
/// A tablet whose object names no sprite.
const RUNE_HINT: &str = "objRunicHint";
const RUNE_SPRITE: &str = "sprRuneHints";

/// The world of a loaded save and where its player stood.
pub fn world_of(slot: Slot, assets: &Assets) -> (World, Vec2) {
    let player = slot.player;
    let mut slot = slot;

    furnish(&mut slot.map, assets);
    add_rooms(&mut slot.map, assets);

    let mut world = stocked(slot);

    world.set_body(player_body(assets));
    world.set_prototypes(prototypes(assets));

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
    world.set_puzzles(slot.puzzles);
    world.set_finds(slot.finds);
    world.set_clock(slot.clock);
    world.set_sockets(&slot.sockets);
    world.set_character(slot.character);
    world.set_toolbar(slot.toolbar);
    world.set_vitals(slot.vitals);

    let (free, assigned) = slot.droids;

    world.set_droids(
        free.into_iter()
            .map(|skin| Droid::new(skin, slot.player))
            .collect(),
        assigned,
    );

    for (category, item) in slot.gear {
        world.set_gear(&category, &item);
    }

    for (item, count, position, collect) in slot.drops {
        world.lay(item, count, position, collect);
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
                    ..Room::default()
                };
                let mut objects = Vec::new();

                for placed in data.instances {
                    let position = corner + Vec2::from(placed.position);

                    if placed.object == PLAYER_OBJECT {
                        room.entry = position;

                        continue;
                    }

                    // A tinted block the game colours from code; drawn plain it is a
                    // white square over the way through.
                    if placed.object == DOORWAY {
                        continue;
                    }

                    let found = if placed.object == ZONE {
                        let half = Vec2::from(placed.scale) * TILE * 0.5;

                        room.zones.push(Area {
                            min: position - half,
                            max: position + half,
                        });

                        Some(zone_marker(position, half, next_id))
                    } else {
                        room_object(assets, &placed.object, position, placed.scale, next_id)
                    };

                    if let Some(mut object) = found {
                        let quarter = (placed.rotation / QUARTER_TURN).round().rem_euclid(4.0);

                        dress(
                            &mut object,
                            placed.instance,
                            &name,
                            quarter as u8,
                            placed.scale.0 < 0.0,
                        );

                        if object.name == LANTERN && LANTERNS_OUT.contains(&placed.position) {
                            object.frame = LANTERN_DOWN;
                        }

                        room.instances.insert(next_id, placed.instance);

                        if name == SKULL_MAZE && BIG_SKELETONS.contains(&placed.position) {
                            room.large.insert(next_id);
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

/// The marker of a part of a dungeon, which the world lights up when entered.
fn zone_marker(position: Vec2, half: Vec2, id: u32) -> Object {
    Object {
        id,
        name: ZONE.to_owned(),
        sprite: None,
        frame: 0,
        position,
        health: 1.0,
        kind: Kind::Other,
        extent: Area {
            min: -half,
            max: half,
        },
        silhouette: None,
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

    // Walls are one block stretched to size. A flipped one takes the same space.
    extent.min *= Vec2::from(scale).abs();
    extent.max *= Vec2::from(scale).abs();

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
        silhouette: None,
        solid: wall || info.ancestors.contains(&SOLID),
        job: None,
        storage: Vec::new(),
        locks: Vec::new(),
        door: (name == WAY_OUT).then_some(Door::Out),
        hidden: false,
        riddle: Default::default(),
        upkeep: Upkeep::default(),
        xp: 0,
        max_health: 0,
        structure: None,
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
            let unnamed = (object.name == RUNE_HINT).then_some(RUNE_SPRITE);

            object.sprite = info.sprite.or(unnamed).map(str::to_owned);
        }

        object.kind = kind(&info.ancestors);
        object.solid = info.ancestors.contains(&SOLID);

        if object.structure.is_none() && info.ancestors.contains(&STRUCTURE) {
            object.structure =
                registry::structure_of_object(&object.name).map(|structure| structure.number);
        }

        // The save keeps no experience for plants.
        if object.kind == Kind::Plant {
            object.xp = PLANT_EXPERIENCE;
        }

        if let Some(shape) = info.mask.or(info.sprite).or(object.sprite.as_deref()) {
            object.extent = area(assets, shape);
        }
    }
}

/// An example of everything a world may spawn, for [`World::set_prototypes`].
pub fn prototypes(assets: &Assets) -> Vec<Object> {
    SPAWNABLE
        .iter()
        .filter_map(|&name| {
            let info = assets.object(name)?;
            let shape = info.mask.or(info.sprite);

            Some(Object {
                id: 0,
                name: name.to_owned(),
                sprite: info.sprite.map(str::to_owned),
                frame: 0,
                position: Vec2::ZERO,
                health: 1.0,
                kind: kind(&info.ancestors),
                extent: shape.map_or_else(Area::default, |shape| area(assets, shape)),
                silhouette: None,
                solid: info.ancestors.contains(&SOLID),
                job: None,
                storage: Vec::new(),
                locks: Vec::new(),
                door: None,
                hidden: false,
                riddle: Default::default(),
                upkeep: Upkeep::default(),
                xp: 0,
                max_health: 0,
                structure: registry::structure_of_object(name)
                    .filter(|_| info.ancestors.contains(&STRUCTURE))
                    .map(|structure| structure.number),
            })
        })
        .collect()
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
