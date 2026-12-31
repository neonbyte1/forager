//! The world's ground and what stands on it.
//!
//! The overworld is 7×7 lands of 12×12 tiles. Saves store tiles column by column.

use std::collections::BTreeSet;

use glam::{IVec2, Vec2};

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
    /// Whether players cannot walk through it.
    pub solid: bool,
}

impl Object {
    /// Where the object is, in world pixels.
    pub fn area(&self) -> Area {
        self.extent.at(self.position)
    }
}

pub struct Map {
    size: Vec2,
    /// Column by column; empty for open ground without water.
    tiles: Vec<Tile>,
    bridges: BTreeSet<(i32, i32)>,
    objects: Vec<Object>,
}

impl Map {
    /// Plain ground everywhere, for playing without a save.
    pub const fn open(size: Vec2) -> Self {
        Self {
            size,
            tiles: Vec::new(),
            bridges: BTreeSet::new(),
            objects: Vec::new(),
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
        })
    }

    pub const fn size(&self) -> Vec2 {
        self.size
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

    pub(crate) fn remove(&mut self, id: u32) {
        self.objects.retain(|object| object.id != id);
    }

    /// Whether `body` moving `from` one place `to` another would walk into something.
    /// What it already overlaps does not hold it.
    pub fn obstructed(&self, body: Area, from: Vec2, to: Vec2) -> bool {
        let (before, after) = (body.at(from), body.at(to));

        self.objects.iter().any(|object| {
            object.solid && object.area().overlaps(after) && !object.area().overlaps(before)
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

    pub fn walkable(&self, position: Vec2) -> bool {
        if self.tiles.is_empty() {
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

fn cell(position: Vec2) -> IVec2 {
    (position / TILE).floor().as_ivec2()
}
