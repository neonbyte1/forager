//! Owns the world. Clients send their input and read the state; the same type runs
//! inside the game for solo play and hosting.

use std::collections::BTreeMap;

use forager_sim::{Map, PlayerId, TICK, Vec2, World};

pub use crate::session::{Hosting, MAX_GUESTS};
pub use crate::slot::{Slot, SlotError, load_slot, read_slot};

mod session;
mod slot;

/// Longest pause made up for. After a longer stall the world just continues.
const MAX_CATCH_UP: f32 = 0.25;

pub struct Server {
    world: World,
    inputs: BTreeMap<PlayerId, Vec2>,
    /// Where each player stood one tick ago.
    previous: BTreeMap<PlayerId, Vec2>,
    /// Seconds not yet simulated, always below one tick after [`Server::advance`].
    pending: f32,
}

impl Server {
    pub const fn new(map: Map) -> Self {
        Self {
            world: World::new(map),
            inputs: BTreeMap::new(),
            previous: BTreeMap::new(),
            pending: 0.0,
        }
    }

    pub const fn world(&self) -> &World {
        &self.world
    }

    pub fn join(&mut self, position: Vec2) -> PlayerId {
        self.world.join(position)
    }

    pub fn leave(&mut self, id: PlayerId) {
        self.world.leave(id);
        self.inputs.remove(&id);
        self.previous.remove(&id);
    }

    /// The input stays in effect until it is replaced. Unknown players and values
    /// that are not finite are ignored: input will arrive from the network.
    pub fn set_input(&mut self, id: PlayerId, input: Vec2) {
        if input.is_finite() && self.world.player(id).is_some() {
            self.inputs.insert(id, input);
        }
    }

    /// Where to draw a player: between the last two ticks, by the time not yet
    /// simulated. Screens refresh at other rates than the world ticks, and drawing
    /// the tick positions alone makes movement stutter.
    pub fn shown_position(&self, id: PlayerId) -> Option<Vec2> {
        let current = self.world.player(id)?.position;
        let previous = self.previous.get(&id).copied().unwrap_or(current);

        Some(previous.lerp(current, self.pending / TICK))
    }

    pub fn place(&mut self, id: PlayerId, position: Vec2) {
        self.world.place(id, position);
        self.previous.remove(&id);
    }

    /// Returns how many ticks were simulated.
    pub fn advance(&mut self, elapsed: f32) -> u32 {
        self.pending = (self.pending + elapsed).min(MAX_CATCH_UP);

        let mut ticks = 0;

        while self.pending >= TICK {
            self.previous.clear();
            self.previous.extend(
                self.world
                    .players()
                    .map(|(id, player)| (id, player.position)),
            );
            self.world.step(&self.inputs);
            self.pending -= TICK;
            ticks += 1;
        }

        ticks
    }
}

#[cfg(test)]
mod tests;
