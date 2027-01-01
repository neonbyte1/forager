//! What a guest and the server say to each other, and how it is encoded.
//!
//! Everything received is from another machine and is checked before it is used.

use forager_sim::{
    Area, Change, Character, Drop, Inventory, Job, MAP_TILES, Map, Object, PICKAXE, ROOM_OBJECTS,
    Storage, TILE, Tile, Vec2, World, vec2,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// Raised whenever a message changes. Stays the first field of [`ClientMessage::Hello`],
/// so that any two versions can tell that they differ.
pub const VERSION: u16 = 4;
/// Far above any vault in the game.
const MAX_VAULT: usize = 64;
/// Far above the size of the skill grid.
const MAX_SKILLS: usize = 256;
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
    /// Go through the door or dig at this object.
    Use {
        object: u32,
    },
    /// Craft `amount` of an item at the furnace or forge `station`.
    Order {
        station: u32,
        item: String,
        amount: u32,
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
    Switched(u32, u8),
    Struck(u32),
    Removed(u32),
    Dropped(DropData),
    Taken(u32),
    Inventory(InventoryData),
    Station(u32, JobData),
    Storage(u32, Storage),
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct JobData {
    item: String,
    last: String,
    remaining: u32,
    progress: f32,
}

impl From<&Job> for JobData {
    fn from(job: &Job) -> Self {
        Self {
            item: job.item.clone(),
            last: job.last.clone(),
            remaining: job.remaining,
            progress: job.progress,
        }
    }
}

impl JobData {
    fn into_job(self) -> Option<Job> {
        self.progress.is_finite().then_some(Job {
            item: self.item,
            last: self.last,
            remaining: self.remaining,
            progress: self.progress,
        })
    }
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
            Change::Switched(id, frame) => Self::Switched(*id, *frame),
            Change::Removed(id) => Self::Removed(*id),
            Change::Dropped(drop) => Self::Dropped(drop.into()),
            Change::Taken(id) => Self::Taken(*id),
            Change::Inventory(inventory) => Self::Inventory(inventory.into()),
            Change::Station(id, job) => Self::Station(*id, job.into()),
            Change::Storage(id, storage) => Self::Storage(*id, storage.clone()),
        }
    }
}

impl WireChange {
    /// `None` if the values make no sense.
    pub fn into_change(self) -> Option<Change> {
        Some(match self {
            Self::Struck(id) => Change::Struck(id),
            Self::Switched(id, frame) => Change::Switched(id, frame),
            Self::Removed(id) => Change::Removed(id),
            Self::Dropped(drop) => Change::Dropped(drop.into_drop()?),
            Self::Taken(id) => Change::Taken(id),
            Self::Inventory(inventory) => Change::Inventory(inventory.into_inventory()?),
            Self::Station(id, job) => Change::Station(id, job.into_job()?),
            Self::Storage(id, storage) => {
                Change::Storage(id, (storage.len() <= MAX_VAULT).then_some(storage)?)
            }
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
    /// Seconds left of the pickaxe swing, and its direction.
    pub swing_left: f32,
    pub swing_angle: f32,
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
    tool: String,
    /// Ticks a swing takes, and the learned skills: a guest shows both.
    attack_ticks: f32,
    skills: Vec<u16>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct ObjectData {
    id: u32,
    job: Option<JobData>,
    storage: Storage,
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
            tool: world.tool().to_owned(),
            attack_ticks: world.character().attack_ticks,
            skills: world.character().skills.iter().copied().collect(),
            size: map.overworld_size().into(),
            tiles: map
                .tiles()
                .iter()
                .map(|tile| (tile.ground, tile.detail))
                .collect(),
            bridges: map.bridges().map(Into::into).collect(),
            objects: map
                .objects()
                .iter()
                // Guests build the rooms and what is in them from their own game.
                .filter(|object| object.id < ROOM_OBJECTS)
                .map(|object| ObjectData {
                    id: object.id,
                    job: object.job.as_ref().map(JobData::from),
                    storage: object.storage.clone(),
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
        let tool = std::mem::take(&mut self.tool);
        let attack_ticks = self.attack_ticks;
        let skills = std::mem::take(&mut self.skills);
        let inventory = std::mem::replace(&mut self.inventory, (&Inventory::default()).into());
        let mut world = World::new(self.into_map()?);

        world.set_inventory(inventory.into_inventory()?);
        world.set_gear(PICKAXE, &tool);

        if !attack_ticks.is_finite() || attack_ticks <= 0.0 || skills.len() > MAX_SKILLS {
            return None;
        }

        world.set_character(Character {
            attack_ticks,
            skills: skills.into_iter().collect(),
            ..Character::default()
        });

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

                if !position.is_finite() || object.storage.len() > MAX_VAULT {
                    return None;
                }

                let job = match object.job {
                    Some(job) => Some(job.into_job()?),
                    None => None,
                };

                Some(Object {
                    id: object.id,
                    job,
                    storage: object.storage,
                    door: None,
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
