//! World state and rules. Advances in fixed ticks from player input; knows nothing
//! about windows, files or the network.

use std::collections::BTreeMap;

pub use glam::{Vec2, vec2};

pub use crate::player::{Player, SPEED};

mod player;

/// Seconds simulated by one [`World::step`].
pub const TICK: f32 = 1.0 / TICKS_PER_SECOND;
const TICKS_PER_SECOND: f32 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlayerId(u32);

pub struct World {
    bounds: Vec2,
    players: BTreeMap<PlayerId, Player>,
    next_id: u32,
}

impl World {
    pub const fn new(bounds: Vec2) -> Self {
        Self {
            bounds,
            players: BTreeMap::new(),
            next_id: 0,
        }
    }

    /// Ids are never reused, so a late message cannot act for somebody else.
    pub fn join(&mut self, position: Vec2) -> PlayerId {
        let id = PlayerId(self.next_id);

        self.next_id += 1;
        self.players
            .insert(id, Player::new(position.clamp(Vec2::ZERO, self.bounds)));

        id
    }

    pub fn leave(&mut self, id: PlayerId) {
        self.players.remove(&id);
    }

    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        self.players.get(&id)
    }

    /// Players without an entry in `inputs` stand still.
    pub fn step(&mut self, inputs: &BTreeMap<PlayerId, Vec2>) {
        for (id, player) in &mut self.players {
            let input = inputs.get(id).copied().unwrap_or_default();

            player.update(input, TICK, self.bounds);
        }
    }
}

#[cfg(test)]
mod tests;
