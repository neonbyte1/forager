//! What a guest and the server say to each other, and how it is encoded.
//!
//! Everything received is from another machine and is checked before it is used.

use forager_sim::{
    Area, Change, Drop, Inventory, MAP_TILES, Map, Object, TILE, Tile, Vec2, World, vec2,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// Raised whenever a message changes. Stays the first field of [`ClientMessage::Hello`],
/// so that any two versions can tell that they differ.
pub const VERSION: u16 = 2;
/// Far above any inventory in the game.
const MAX_SLOTS: usize = 256;
/// The fingerprint of a player's `data.win`.
pub type GameId = [u8; 32];

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum ClientMessage {
    Hello {
        version: u16,
        game: GameId,
    },
    /// The direction held and where the pickaxe is swung, until the next one.
    Input {
        x: f32,
        y: f32,
        swing: Option<(f32, f32)>,
    },
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum ServerMessage {
    Welcome {
        you: u32,
        world: WorldData,
    },
    Refused(Refusal),
    /// Every player in the world.
    State(Vec<PlayerState>),
    /// What happened to the world, in order.
    Changes(Vec<WireChange>),
}

/// A [`Change`] on the wire.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum WireChange {
    Struck(u32),
    Removed(u32),
    Dropped(DropData),
    Taken(u32),
    Inventory(InventoryData),
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct DropData {
    id: u32,
    item: String,
    count: u32,
    x: f32,
    y: f32,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct InventoryData {
    slots: Vec<Option<(String, u32)>>,
    coins: f64,
}

impl From<&Drop> for DropData {
    fn from(drop: &Drop) -> Self {
        Self {
            id: drop.id,
            item: drop.item.clone(),
            count: drop.count,
            x: drop.position.x,
            y: drop.position.y,
        }
    }
}

impl DropData {
    fn into_drop(self) -> Option<Drop> {
        let position = vec2(self.x, self.y);

        position.is_finite().then_some(Drop {
            id: self.id,
            item: self.item,
            count: self.count,
            position,
        })
    }
}

impl From<&Inventory> for InventoryData {
    fn from(inventory: &Inventory) -> Self {
        Self {
            slots: inventory.slots.clone(),
            coins: inventory.coins,
        }
    }
}

impl InventoryData {
    fn into_inventory(self) -> Option<Inventory> {
        (self.slots.len() <= MAX_SLOTS && self.coins.is_finite()).then_some(Inventory {
            slots: self.slots,
            coins: self.coins,
        })
    }
}

impl From<&Change> for WireChange {
    fn from(change: &Change) -> Self {
        match change {
            Change::Struck(id) => Self::Struck(*id),
            Change::Removed(id) => Self::Removed(*id),
            Change::Dropped(drop) => Self::Dropped(drop.into()),
            Change::Taken(id) => Self::Taken(*id),
            Change::Inventory(inventory) => Self::Inventory(inventory.into()),
        }
    }
}

impl WireChange {
    /// `None` if the values make no sense.
    pub fn into_change(self) -> Option<Change> {
        Some(match self {
            Self::Struck(id) => Change::Struck(id),
            Self::Removed(id) => Change::Removed(id),
            Self::Dropped(drop) => Change::Dropped(drop.into_drop()?),
            Self::Taken(id) => Change::Taken(id),
            Self::Inventory(inventory) => Change::Inventory(inventory.into_inventory()?),
        })
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Refusal {
    Version,
    GameFiles,
    Full,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct PlayerState {
    pub number: u32,
    pub x: f32,
    pub y: f32,
    pub facing_left: bool,
    pub walking: bool,
}

/// A [`World`] without its players, on the wire. Guests look up what `data.win` says
/// about the objects themselves.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct WorldData {
    size: (f32, f32),
    /// Ground and decoration of each tile; empty for open ground.
    tiles: Vec<(u8, u8)>,
    bridges: Vec<(i32, i32)>,
    objects: Vec<ObjectData>,
    drops: Vec<DropData>,
    inventory: InventoryData,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct ObjectData {
    id: u32,
    name: String,
    sprite: Option<String>,
    frame: u8,
    x: f32,
    y: f32,
}

impl WorldData {
    pub fn of(world: &World) -> Self {
        let map = world.map();

        Self {
            drops: world.drops().iter().map(DropData::from).collect(),
            inventory: world.inventory().into(),
            size: map.size().into(),
            tiles: map
                .tiles()
                .iter()
                .map(|tile| (tile.ground, tile.detail))
                .collect(),
            bridges: map.bridges().map(Into::into).collect(),
            objects: map
                .objects()
                .iter()
                .map(|object| ObjectData {
                    id: object.id,
                    name: object.name.clone(),
                    sprite: object.sprite.clone(),
                    frame: object.frame,
                    x: object.position.x,
                    y: object.position.y,
                })
                .collect(),
        }
    }

    /// `None` if the data does not describe a world.
    pub fn into_world(mut self) -> Option<World> {
        let drops = std::mem::take(&mut self.drops);
        let inventory = std::mem::replace(&mut self.inventory, (&Inventory::default()).into());
        let mut world = World::new(self.into_map()?);

        world.set_inventory(inventory.into_inventory()?);

        for drop in drops {
            world.apply(Change::Dropped(drop.into_drop()?));
        }

        Some(world)
    }

    fn into_map(self) -> Option<Map> {
        let size = Vec2::from(self.size);
        let largest = MAP_TILES as f32 * TILE;

        if !size.is_finite() || size.min_element() <= 0.0 || size.max_element() > largest {
            return None;
        }

        if self.tiles.is_empty() {
            return Some(Map::open(size));
        }

        let objects = self
            .objects
            .into_iter()
            .map(|object| {
                let position = vec2(object.x, object.y);

                position.is_finite().then_some(Object {
                    id: object.id,
                    health: 0.0,
                    kind: forager_sim::Kind::Other,
                    extent: Area::default(),
                    solid: false,
                    name: object.name,
                    sprite: object.sprite,
                    frame: object.frame,
                    position,
                })
            })
            .collect::<Option<_>>()?;
        let tiles = self
            .tiles
            .into_iter()
            .map(|(ground, detail)| Tile { ground, detail })
            .collect();
        // The centre of each cell.
        let bridges: Vec<Vec2> = self
            .bridges
            .into_iter()
            .map(|(column, row)| (vec2(column as f32, row as f32) + 0.5) * TILE)
            .collect();

        Map::overworld(tiles, &bridges, objects)
    }
}

pub fn encode<T: Serialize>(message: &T) -> Result<Vec<u8>, postcard::Error> {
    postcard::to_stdvec(message)
}

/// Refuses bytes left over after the message.
pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, postcard::Error> {
    let (message, rest) = postcard::take_from_bytes(bytes)?;

    if rest.is_empty() {
        Ok(message)
    } else {
        Err(postcard::Error::DeserializeBadEncoding)
    }
}

#[cfg(test)]
mod tests;
