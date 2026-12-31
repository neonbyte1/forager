//! What a guest and the server say to each other, and how it is encoded.
//!
//! Everything received is from another machine and is checked before it is used.

use forager_sim::{MAP_TILES, Map, Object, TILE, Tile, Vec2, vec2};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// Raised whenever a message changes. Stays the first field of [`ClientMessage::Hello`],
/// so that any two versions can tell that they differ.
pub const VERSION: u16 = 1;
/// The fingerprint of a player's `data.win`.
pub type GameId = [u8; 32];

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum ClientMessage {
    Hello {
        version: u16,
        game: GameId,
    },
    /// The direction held, until the next one.
    Input {
        x: f32,
        y: f32,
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

/// A [`Map`] on the wire.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct WorldData {
    size: (f32, f32),
    /// Ground and decoration of each tile; empty for open ground.
    tiles: Vec<(u8, u8)>,
    bridges: Vec<(i32, i32)>,
    objects: Vec<ObjectData>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct ObjectData {
    name: String,
    sprite: Option<String>,
    frame: u8,
    x: f32,
    y: f32,
}

impl WorldData {
    pub fn of(map: &Map) -> Self {
        Self {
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
    pub fn into_map(self) -> Option<Map> {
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
