//! World state and rules. Advances in fixed ticks from player input; knows nothing
//! about windows, files or the network.

use std::collections::BTreeMap;

pub use glam::{Vec2, vec2};

pub use crate::map::{Biome, LAND_TILES, LANDS, MAP_TILES, Map, Object, TILE, Tile};
pub use crate::player::{Player, SPEED};

mod map;
mod player;

/// Seconds simulated by one [`World::step`].
pub const TICK: f32 = 1.0 / TICKS_PER_SECOND;
const TICKS_PER_SECOND: f32 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlayerId(u32);

impl PlayerId {
    /// What stands for this player in messages.
    pub const fn number(self) -> u32 {
        self.0
    }
}

pub struct World {
    map: Map,
    players: BTreeMap<PlayerId, Player>,
    next_id: u32,
}

impl World {
    pub const fn new(map: Map) -> Self {
        Self {
            map,
            players: BTreeMap::new(),
            next_id: 0,
        }
    }

    /// Ids are never reused, so a late message cannot act for somebody else.
    pub fn join(&mut self, position: Vec2) -> PlayerId {
        let id = PlayerId(self.next_id);

        self.next_id += 1;
        self.players
            .insert(id, Player::new(position.clamp(Vec2::ZERO, self.map.size())));

        id
    }

    pub fn leave(&mut self, id: PlayerId) {
        self.players.remove(&id);
    }

    pub const fn map(&self) -> &Map {
        &self.map
    }

    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        self.players.get(&id)
    }

    pub fn players(&self) -> impl Iterator<Item = (PlayerId, &Player)> {
        self.players.iter().map(|(&id, player)| (id, player))
    }

    /// Moves a player without regard to the ground, as when a guest is told where
    /// the server has them.
    pub fn place(&mut self, id: PlayerId, position: Vec2) {
        if let Some(player) = self.players.get_mut(&id) {
            player.position = position.clamp(Vec2::ZERO, self.map.size());
        }
    }

    /// Players without an entry in `inputs` stand still.
    pub fn step(&mut self, inputs: &BTreeMap<PlayerId, Vec2>) {
        for (id, player) in &mut self.players {
            let input = inputs.get(id).copied().unwrap_or_default();

            let before = player.position;

            player.update(input, TICK, self.map.size());
            player.position = blocked_by_water(&self.map, before, player.position);
        }
    }
}

/// Where a move ends: water stops it, but a player slides along the shore. One who
/// already stands on water may leave in any direction.
fn blocked_by_water(map: &Map, from: Vec2, to: Vec2) -> Vec2 {
    if map.walkable(to) || !map.walkable(from) {
        return to;
    }

    [vec2(to.x, from.y), vec2(from.x, to.y)]
        .into_iter()
        .find(|&slid| map.walkable(slid))
        .unwrap_or(from)
}

#[cfg(test)]
mod tests;
