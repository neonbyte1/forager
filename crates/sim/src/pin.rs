//! The recipe pinned to the screen, which the players share.

use crate::{Change, World, registry};

/// What is pinned: an item's recipe, or what a structure costs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pin {
    Item(u16),
    Structure(u8),
}

impl Pin {
    /// Whether the game has such a thing.
    pub fn exists(self) -> bool {
        match self {
            Self::Item(number) => registry::item_number(number).is_some(),
            Self::Structure(number) => registry::structure_number(number).is_some(),
        }
    }
}

impl World {
    pub const fn pin(&self) -> Option<Pin> {
        self.pin
    }

    /// Pins a recipe, or takes it off; one the game lacks is not pinned.
    pub fn set_pin(&mut self, pin: Option<Pin>) {
        let pin = pin.filter(|pin| pin.exists());

        if pin != self.pin {
            self.pin = pin;
            self.changes.push(Change::Pin(pin));
        }
    }

    /// An ordered item is no longer pinned.
    pub(crate) fn unpin_item(&mut self, number: u16) {
        if self.pin == Some(Pin::Item(number)) {
            self.set_pin(None);
        }
    }
}

#[cfg(test)]
mod tests;
