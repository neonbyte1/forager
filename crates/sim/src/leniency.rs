//! The mercies of `secretSettings.ini`, which belong to whoever owns the world.

use crate::World;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Leniency {
    /// `invulnerableAnimals`: nothing hurts animals, and walkers go after players
    /// alone, not after animals or structures.
    pub animals: bool,
    /// `invulnerableBridges`: blows leave bridges whole.
    pub bridges: bool,
}

impl World {
    pub const fn set_leniency(&mut self, leniency: Leniency) {
        self.leniency = leniency;
    }
}
