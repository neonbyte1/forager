//! Owns the world. Clients send their input and read the state; the same type runs
//! inside the game for solo play and hosting.

use std::collections::BTreeMap;

use forager_sim::{PlayerId, TICK, Vec2, World};

/// Longest pause made up for. After a longer stall the world just continues.
const MAX_CATCH_UP: f32 = 0.25;

pub struct Server {
    world: World,
    inputs: BTreeMap<PlayerId, Vec2>,
    /// Seconds not yet simulated, always below one tick after [`Server::advance`].
    pending: f32,
}

impl Server {
    pub const fn new(bounds: Vec2) -> Self {
        Self {
            world: World::new(bounds),
            inputs: BTreeMap::new(),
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
    }

    /// The input stays in effect until it is replaced. Unknown players and values
    /// that are not finite are ignored: input will arrive from the network.
    pub fn set_input(&mut self, id: PlayerId, input: Vec2) {
        if input.is_finite() && self.world.player(id).is_some() {
            self.inputs.insert(id, input);
        }
    }

    pub fn advance(&mut self, elapsed: f32) {
        self.pending = (self.pending + elapsed).min(MAX_CATCH_UP);

        while self.pending >= TICK {
            self.world.step(&self.inputs);
            self.pending -= TICK;
        }
    }
}

#[cfg(test)]
mod tests;
