//! Combines a world with what only `data.win` knows: what objects look like, what
//! space they take and how they behave.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use forager_assets::Assets;
use forager_sim::{
    Area, Biome, Door, Droid, ENEMY_SPRITES, GATE, Kind, LAND_TILES, LANTERN_DOWN, Layer, Map,
    Mask, Object, Outline, ROOM_OBJECTS, Room, Silhouette, TILE, Upkeep, Vec2, World, ZONE, dress,
    registry, spawnable, vec2, weather_chest,
};

use crate::Slot;

const PLAYER_OBJECT: &str = "objPlayer";
const DROP_OBJECT: &str = "parResource";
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
const SKELETON_WALL: &str = "objSkellieCollision";
const TUNNEL: &str = "objTunnel";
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
    world.set_middle(player_middle(assets));
    world.set_drop_box(drop_box(assets));
    world.set_prototypes(prototypes(assets));
    world.set_enemy_silhouettes(enemy_silhouettes(assets));
    world.set_frame_counts(frame_counts(assets));
    world.adopt_pet(player);
    world.take_changes();
    world.take_sounds();

    // Without them no land can be bought.
    if let Some(layouts) = crate::layouts(assets) {
        world.set_layouts(layouts);
    }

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

    let mut weather = world.weather_timers();

    for (timer, saved) in weather.iter_mut().zip(slot.weather) {
        *timer = saved.unwrap_or(*timer);
    }

    world.set_weather_timers(weather);
    world.set_sockets(&slot.sockets);
    world.set_character(slot.character);
    world.set_toolbar(slot.toolbar);
    world.set_vitals(slot.vitals);
    world.set_slime_ritual(slot.slime_ritual);
    world.set_bombs(slot.bombs);
    world.set_progress(slot.progress);
    world.set_market_restock(slot.economy.market_restock);
    world.set_bank_coins(slot.economy.bank_coins);
    world.set_pet_type(slot.economy.pet_type);

    for (id, building) in slot.buildings {
        world.set_building(id, building);
    }

    for id in slot.sprouts {
        world.sprout(id);
    }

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

    let saga = slot.saga;

    world.set_feats(saga.feats);
    world.set_outfit(saga.outfit);
    world.set_bundles(saga.bundles);
    world.set_scroll_timer(saga.scroll_timer);
    world.set_hints(saga.hints);
    world.set_playtime(saga.playtime);

    for (id, person) in slot.people {
        world.set_person(id, person);
    }

    for (id, offers) in slot.traders {
        world.restock_saved_trader(id, &offers);
    }

    for (id, endured) in slot.bosses {
        world.set_boss_deaths(id, endured);
    }

    for id in slot.bearers {
        world.set_chest_bearer(id);
    }

    // Chests of gear that is owned are not there.
    world.drop_claimed_chests();

    for (item, count, position, collect) in slot.drops {
        world.restore(item, count, position, collect);
    }

    // What follows loading in the original: unlocks are given again and what
    // structures cost is worked out anew.
    world.apply_patches();
    world.recount_scaling();

    // Loading is not something that happened in the game.
    // Once everything it could hold is there.
    world.lock_toolbar(slot.toolbar_locked);
    world.set_pin(slot.pin);
    world.take_changes();
    world.take_sounds();

    world
}

/// Builds the inside of every building there can be and makes its entrances lead
/// there, also those of lands bought later. Host and guests build the same from
/// their own game files.
pub fn add_rooms(map: &mut Map, assets: &Assets) {
    let mut built: Vec<String> = Vec::new();
    let mut next_id = ROOM_OBJECTS;
    let mut outlines = BTreeMap::new();
    let towers = [Biome::Graveyard, Biome::Desert, Biome::Snow, Biome::Volcano]
        .map(|biome| (SPACE_TOWER, Some(biome), format!("rm{biome:?}SpaceTower")));
    let entrances = ENTRANCES
        .into_iter()
        .map(|(object, room)| (object, None, room.to_owned()))
        .chain(towers);

    for (entrance, biome, name) in entrances {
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

                        // A room may give a wall or door the picture of its dungeon.
                        if let Some(sprite) = object.sprite.as_deref()
                            && let Some(found) = outline(assets, &mut outlines, sprite)
                        {
                            object.extent = scaled(found.extent, placed.scale);
                            object.silhouette = Some(found);
                        }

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

        map.add_entrance(entrance, biome, number);
    }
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
    // Blocks that show nothing: the game colours a doorway from code, which drawn
    // plain is a white square over the way through.
    let marker = name == DOORWAY || name == SKELETON_WALL;
    let shape = info.mask.or(info.sprite);
    let mut extent = shape.map_or_else(Area::default, |shape| area(assets, shape));

    // Walls are one block stretched to size. A flipped one takes the same space.
    extent = scaled(extent, scale);

    let object = Object {
        id,
        name: name.to_owned(),
        sprite: info
            .sprite
            .filter(|_| !wall && !marker && info.visible)
            .map(str::to_owned),
        frame: 0,
        position,
        health: 1.0,
        kind: kind(&info.ancestors),
        extent,
        silhouette: None,
        // A tunnel is walled off to all but a minecart.
        solid: wall || name == TUNNEL || info.ancestors.contains(&SOLID),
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

    (marker || object.solid || object.sprite.is_some() || object.door.is_some()).then_some(object)
}

/// The picture of a rune tablet by the biome it stands in.
const fn rune_of(biome: Biome) -> Option<u8> {
    match biome {
        Biome::Snow => Some(0),
        Biome::Graveyard => Some(1),
        Biome::Desert => Some(2),
        Biome::Volcano => Some(3),
        Biome::Grass => None,
    }
}

/// Fills in each object's sprite, extent and behaviour.
pub fn furnish(map: &mut Map, assets: &Assets) {
    let overworld = map.overworld_size();
    let mut outlines = BTreeMap::new();

    for object in map.objects_mut() {
        weather_chest(object, overworld);

        if object.name == RUNE_HINT {
            let land = (object.position / (TILE * LAND_TILES as f32)).as_uvec2();

            if let Some(frame) = rune_of(Biome::of_land(land.x as usize, land.y as usize)) {
                object.frame = frame;
            }
        }

        let Some(info) = assets.object(&object.name) else {
            continue;
        };

        // Weathering may have given a small chest its picture already.
        if object.sprite.is_none() {
            object.sprite = info
                .sprite
                .or(unnamed_sprite(&object.name))
                .map(str::to_owned);
        }

        object.kind = kind(&info.ancestors);
        // An open gate lets through.
        object.solid =
            info.ancestors.contains(&SOLID) && !(object.name == GATE && object.frame & 1 == 1);

        if object.structure.is_none() && info.ancestors.contains(&STRUCTURE) {
            object.structure =
                registry::structure_of_object(&object.name).map(|structure| structure.number);
        }

        // The save keeps no experience for plants but the cactus.
        if object.kind == Kind::Plant && object.xp == 0 {
            object.xp = PLANT_EXPERIENCE;
        }

        if let Some(shape) = info.mask.or(info.sprite).or(object.sprite.as_deref()) {
            object.extent = area(assets, shape);
            object.silhouette = outline(assets, &mut outlines, shape);
        }
    }
}

/// The picture of what the game's files give none.
fn unnamed_sprite(name: &str) -> Option<&'static str> {
    (name == RUNE_HINT).then_some(RUNE_SPRITE)
}

/// An example of everything a world may spawn, for [`World::set_prototypes`].
pub fn prototypes(assets: &Assets) -> Vec<Object> {
    let mut outlines = BTreeMap::new();

    spawnable()
        .filter_map(|name| {
            let info = assets.object(name)?;
            let sprite = info
                .sprite
                .filter(|_| info.visible)
                .or(unnamed_sprite(name));
            let shape = info.mask.or(info.sprite).or(sprite);

            Some(Object {
                id: 0,
                name: name.to_owned(),
                sprite: sprite.map(str::to_owned),
                frame: 0,
                position: Vec2::ZERO,
                health: 1.0,
                kind: kind(&info.ancestors),
                extent: shape.map_or_else(Area::default, |shape| area(assets, shape)),
                silhouette: shape.and_then(|shape| outline(assets, &mut outlines, shape)),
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

/// How many pictures each spawnable object's sprite has.
pub fn frame_counts(assets: &Assets) -> Vec<(String, u8)> {
    spawnable()
        .filter_map(|name| {
            let sprite = assets.object(name)?.sprite?;
            let frames = assets.frame_count(sprite)?;

            Some((name.to_owned(), u8::try_from(frames).unwrap_or(u8::MAX)))
        })
        .collect()
}

/// The middle of a player's sprite, relative to their position.
pub fn player_middle(assets: &Assets) -> Vec2 {
    assets
        .object(PLAYER_OBJECT)
        .and_then(|info| info.sprite)
        .and_then(|sprite| assets.centre(sprite))
        .map_or(Vec2::ZERO, Vec2::from)
}

/// The space a drop takes up.
pub fn drop_box(assets: &Assets) -> Area {
    assets
        .object(DROP_OBJECT)
        .and_then(|info| info.mask.or(info.sprite))
        .map_or_else(Area::default, |shape| area(assets, shape))
}

/// The space a player takes up.
pub fn player_body(assets: &Assets) -> Area {
    assets
        .object(PLAYER_OBJECT)
        .and_then(|info| info.mask.or(info.sprite))
        .map_or_else(Area::default, |shape| area(assets, shape))
}

/// The shapes of the pictures enemies are shown with.
pub fn enemy_silhouettes(assets: &Assets) -> Vec<(String, Silhouette)> {
    ENEMY_SPRITES
        .into_iter()
        .map(|sprite| (sprite.to_owned(), silhouette(assets, sprite)))
        .collect()
}

/// The box of a sprite and, where it collides pixel by pixel, its masks.
fn silhouette(assets: &Assets, sprite: &str) -> Silhouette {
    let masks = assets.precise_masks(sprite).unwrap_or_default();

    Silhouette {
        extent: area(assets, sprite),
        masks: masks
            .into_iter()
            .filter_map(|(width, height, pixels)| Mask::new(width, height, pixels))
            .collect(),
    }
}

/// What the objects shown with a sprite keep of its shape, which is nothing where
/// the box says it all. `outlines` holds what was already read.
fn outline(assets: &Assets, outlines: &mut BTreeMap<String, Outline>, sprite: &str) -> Outline {
    if let Some(known) = outlines.get(sprite) {
        return known.clone();
    }

    let found = silhouette(assets, sprite);
    let found = (!found.masks.is_empty()).then(|| Arc::new(found));

    outlines.insert(sprite.to_owned(), found.clone());

    found
}

fn scaled(mut extent: Area, scale: (f32, f32)) -> Area {
    extent.min *= Vec2::from(scale).abs();
    extent.max *= Vec2::from(scale).abs();

    extent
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
