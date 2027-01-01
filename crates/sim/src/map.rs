//! The world's ground and what stands on it.
//!
//! The overworld is 7×7 lands of 12×12 tiles. Saves store tiles column by column.

use crate::mask::{Outline, Shape};
use std::collections::{BTreeMap, BTreeSet};

use glam::{IVec2, Vec2};

use crate::craft::{Job, Storage};

/// Pixels along the side of a tile.
pub const TILE: f32 = 16.0;
/// Tiles along the side of a land.
pub const LAND_TILES: usize = 12;
/// Lands along the side of the overworld.
pub const LANDS: usize = 7;
/// Tiles along the side of the overworld.
pub const MAP_TILES: usize = LAND_TILES * LANDS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Biome {
    Grass,
    Graveyard,
    Desert,
    Snow,
    Volcano,
}

impl Biome {
    /// Which biome a land belongs to. Inferred from the objects in real saves; the
    /// game keeps the table in its code, and the southern lands are unconfirmed.
    pub const fn of_land(column: usize, row: usize) -> Self {
        const WEST_END: usize = 2;
        const EAST_START: usize = 5;
        const NORTH_END: usize = 2;
        const SOUTH_START: usize = 5;

        if column < WEST_END {
            Self::Graveyard
        } else if column >= EAST_START {
            Self::Desert
        } else if row < NORTH_END {
            Self::Snow
        } else if row >= SOUTH_START {
            Self::Volcano
        } else {
            Self::Grass
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tile {
    /// Which edge shape of the ground to draw; 0 is water.
    pub ground: u8,
    /// Decoration on top of the ground; 0 is none.
    pub detail: u8,
}

/// A rectangle in world pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub min: Vec2,
    pub max: Vec2,
}

impl Area {
    pub fn at(self, position: Vec2) -> Self {
        Self {
            min: self.min + position,
            max: self.max + position,
        }
    }

    /// Touching edges do not overlap.
    pub fn overlaps(self, other: Self) -> bool {
        self.min.cmplt(other.max).all() && other.min.cmplt(self.max).all()
    }

    pub fn contains(self, point: Vec2) -> bool {
        point.cmpge(self.min).all() && point.cmplt(self.max).all()
    }

    /// The distance between the closest points of two areas.
    pub fn gap(self, other: Self) -> f32 {
        (self.min - other.max)
            .max(other.min - self.max)
            .max(Vec2::ZERO)
            .length()
    }

    /// Zero inside.
    pub fn distance(self, point: Vec2) -> f32 {
        point.distance(point.clamp(self.min, self.max))
    }
}

/// How an object behaves. The save does not say; it comes from `data.win`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Other,
    /// Trees, rocks and the like.
    Resource,
    /// Plants that are walked through.
    Plant,
}

/// The inside of a building or a dungeon, laid out beside the overworld so that
/// everything else works in it unchanged.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Room {
    pub area: Area,
    /// Where someone coming in stands.
    pub entry: Vec2,
    /// Farthest first.
    pub layers: Vec<Layer>,
    /// Sprites placed for looks alone, by their origin.
    pub decor: Vec<(String, Vec2)>,
    /// The parts of a dungeon; enemies act while a player is in theirs.
    pub zones: Vec<Area>,
    /// The number `data.win` gives each object of the room, by the object's id.
    pub instances: BTreeMap<u32, u32>,
    /// Objects that are the bigger kind of their sort.
    pub large: BTreeSet<u32>,
}

/// Tiles of one tileset, row by row from the room's corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub tileset: String,
    pub columns: usize,
    pub tiles: Vec<u32>,
}

/// A dug tile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dirt {
    /// Dug with a shovel that waters what it digs.
    pub irrigated: bool,
    /// Which picture of the dirt sprite is shown.
    pub frame: u8,
}

/// Where using an object leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    /// Into the room with this number.
    Into(usize),
    /// Back to where the player came from.
    Out,
}

/// Ids of objects in rooms start here; those of a save count up from zero.
pub const ROOM_OBJECTS: u32 = 1_000_000;

/// What is kept about a structure besides its work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Upkeep {
    /// The look of the droid tending it.
    pub droid: Option<u16>,
    /// Ticks it still works faster.
    pub boost: u32,
    /// Ticks until a shrine offers boons again.
    pub cooldown: u32,
    /// The two boons a shrine shows.
    pub offer: Option<[u8; 2]>,
    /// Turned into a nuclear machine, which runs on fuel cells.
    pub nuclear: bool,
    pub fuel_cells: u16,
    /// Ticks the cell in use still lasts; below zero when none is left.
    pub fuel_timer: i32,
}

/// What a puzzle object remembers besides the picture it shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Riddle {
    pub solved: bool,
    /// The item lying in it.
    pub socket: Option<String>,
    /// How much of a frozen chest's ice is gone.
    pub thawed: f32,
    /// Ticks it still burns.
    pub burn: u16,
}

/// Something placed in the world.
#[derive(Clone, Debug, PartialEq)]
pub struct Object {
    /// Stays the same while the world runs.
    pub id: u32,
    /// The game's object name, such as `objTree`.
    pub name: String,
    /// Missing where the save leaves it to the object's default.
    pub sprite: Option<String>,
    pub frame: u8,
    pub position: Vec2,
    pub health: f32,
    pub kind: Kind,
    /// Relative to the position; the space the object takes up.
    pub extent: Area,
    /// Set where only some of that space collides.
    pub silhouette: Outline,
    /// Whether players cannot walk through it.
    pub solid: bool,
    /// What a furnace or forge is doing.
    pub job: Option<Job>,
    /// What a vault holds; empty for everything else.
    pub storage: Storage,
    /// The item each slot of a vault is kept for.
    pub locks: Vec<Option<String>>,
    /// Set for entrances and exits.
    pub door: Option<Door>,
    /// A dig spot of a puzzle, which nothing shows.
    pub hidden: bool,
    pub riddle: Riddle,
    pub upkeep: Upkeep,
    /// Experience for breaking it.
    pub xp: u32,
    /// Full health, for what was spawned and has to be saved whole.
    pub max_health: u32,
    /// The number of the structure a building is, which the builder scroll speeds
    /// up.
    pub structure: Option<u8>,
}

impl Object {
    /// Where the object is, in world pixels.
    pub fn area(&self) -> Area {
        self.extent.at(self.position)
    }

    /// What of the area collides.
    pub fn shape(&self) -> Shape<'_> {
        Shape::of(self.silhouette.as_deref(), self.area(), self.frame)
    }
}

pub struct Map {
    size: Vec2,
    /// Column by column; empty for open ground without water.
    tiles: Vec<Tile>,
    bridges: BTreeSet<(i32, i32)>,
    objects: Vec<Object>,
    rooms: Vec<Room>,
    /// Cells that were dug up.
    dirt: BTreeMap<(i32, i32), Dirt>,
    /// Cells with a floor on them.
    floors: BTreeSet<(i32, i32)>,
}

impl Map {
    /// Plain ground everywhere, for playing without a save.
    pub const fn open(size: Vec2) -> Self {
        Self {
            size,
            tiles: Vec::new(),
            bridges: BTreeSet::new(),
            objects: Vec::new(),
            rooms: Vec::new(),
            dirt: BTreeMap::new(),
            floors: BTreeSet::new(),
        }
    }

    /// The overworld from its tiles, or `None` if there are not exactly
    /// [`MAP_TILES`] squared of them.
    pub fn overworld(tiles: Vec<Tile>, bridges: &[Vec2], objects: Vec<Object>) -> Option<Self> {
        if tiles.len() != MAP_TILES * MAP_TILES {
            return None;
        }

        Some(Self {
            size: Vec2::splat(MAP_TILES as f32 * TILE),
            tiles,
            bridges: bridges.iter().map(|&at| cell(at).into()).collect(),
            objects,
            rooms: Vec::new(),
            dirt: BTreeMap::new(),
            floors: BTreeSet::new(),
        })
    }

    pub const fn size(&self) -> Vec2 {
        self.size
    }

    pub fn rooms(&self) -> &[Room] {
        &self.rooms
    }

    /// Adds a room and what stands in it. The map grows to hold it.
    pub fn add_room(&mut self, room: Room, objects: Vec<Object>) {
        self.size = self.size.max(room.area.max);
        self.rooms.push(room);
        self.objects.extend(objects);
    }

    /// The area a position belongs to: a room, else the overworld.
    pub fn region(&self, position: Vec2) -> Area {
        self.rooms
            .iter()
            .map(|room| room.area)
            .find(|area| area.contains(position))
            .unwrap_or_else(|| Area {
                min: Vec2::ZERO,
                max: self.overworld_size(),
            })
    }

    /// Without the rooms.
    pub fn overworld_size(&self) -> Vec2 {
        if self.tiles.is_empty() {
            self.size
        } else {
            Vec2::splat(MAP_TILES as f32 * TILE)
        }
    }

    pub fn objects(&self) -> &[Object] {
        &self.objects
    }

    /// For filling in what only `data.win` knows.
    pub fn objects_mut(&mut self) -> &mut [Object] {
        &mut self.objects
    }

    pub(crate) fn object_mut(&mut self, index: usize) -> &mut Object {
        &mut self.objects[index]
    }

    pub(crate) fn object_by_id(&mut self, id: u32) -> Option<&mut Object> {
        self.objects.iter_mut().find(|object| object.id == id)
    }

    pub(crate) fn add_object(&mut self, object: Object) {
        self.objects.push(object);
    }

    pub(crate) fn remove(&mut self, id: u32) {
        self.objects.retain(|object| object.id != id);
    }

    /// Whether `body` moving `from` one place `to` another would walk into something.
    /// What it already overlaps does not hold it.
    pub fn obstructed(&self, body: Area, from: Vec2, to: Vec2) -> bool {
        let (before, after) = (body.at(from), body.at(to));

        self.objects.iter().any(|object| {
            object.solid && object.shape().overlaps(after) && !object.shape().overlaps(before)
        })
    }

    /// Column by column, empty for open ground.
    pub fn tiles(&self) -> &[Tile] {
        &self.tiles
    }

    /// Cells holding a bridge.
    pub fn bridges(&self) -> impl Iterator<Item = IVec2> {
        self.bridges.iter().map(|&at| at.into())
    }

    /// `None` outside the map and on open ground.
    pub fn tile(&self, column: usize, row: usize) -> Option<Tile> {
        if column >= MAP_TILES || row >= MAP_TILES {
            return None;
        }

        self.tiles.get(column * MAP_TILES + row).copied()
    }

    /// Cells that were dug up.
    pub fn dirt(&self) -> impl Iterator<Item = (IVec2, Dirt)> {
        self.dirt.iter().map(|(&at, &dirt)| (at.into(), dirt))
    }

    pub fn dirt_at(&self, at: IVec2) -> Option<Dirt> {
        self.dirt.get(&at.into()).copied()
    }

    pub fn set_dirt(&mut self, at: IVec2, dirt: Dirt) {
        self.dirt.insert(at.into(), dirt);
    }

    pub fn set_floor(&mut self, at: IVec2) {
        self.floors.insert(at.into());
    }

    pub fn floored(&self, at: IVec2) -> bool {
        self.floors.contains(&at.into())
    }

    pub fn walkable(&self, position: Vec2) -> bool {
        // Rooms are walled by solid objects, not by their tiles.
        if self.tiles.is_empty() || self.rooms.iter().any(|room| room.area.contains(position)) {
            return true;
        }

        let at = cell(position);
        let ground = usize::try_from(at.x)
            .ok()
            .zip(usize::try_from(at.y).ok())
            .and_then(|(column, row)| self.tile(column, row))
            .is_some_and(|tile| tile.ground != 0);

        ground || self.bridges.contains(&at.into())
    }
}

/// The column and row of the tile a position is in.
pub fn cell(position: Vec2) -> IVec2 {
    (position / TILE).floor().as_ivec2()
}
