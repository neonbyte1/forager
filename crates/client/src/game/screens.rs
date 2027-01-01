//! What is open over a running game, and whom it keeps from acting.

use macroquad::prelude::*;

use crate::boon_panel::BoonPanel;
use crate::craft_panel::Panel;
use crate::socket_panel::SocketPanel;

/// What is open over the game.
#[derive(Default)]
pub struct Screens {
    pub craft: Option<Panel>,
    /// The shrine or altar whose boons are shown, and the socket or statue an item
    /// is being chosen for, both to the first player.
    pub boons: Option<BoonPanel>,
    pub offering: Option<SocketPanel>,
    /// Something got is being shown, which everybody waits for.
    pub showing: bool,
}

impl Screens {
    /// The local player whom something open keeps from acting.
    pub fn busy(&self, player: usize) -> bool {
        self.showing
            || self
                .craft
                .as_ref()
                .is_some_and(|craft| craft.player == player)
            || player == 0 && (self.boons.is_some() || self.offering.is_some())
    }

    /// Whether the mouse belongs to something open.
    pub fn pointing(&self) -> bool {
        self.craft.is_some() || self.boons.is_some() || self.offering.is_some()
    }

    /// The local player the front screen belongs to.
    pub fn owner(&self) -> usize {
        self.craft.as_ref().map(|craft| craft.player).unwrap_or(0)
    }

    /// Whether a pad moves a cursor over what is open. The other screens take its
    /// directions themselves.
    pub fn wants_cursor(&self) -> bool {
        self.craft.is_some()
    }

    /// Esc or `B`: closes what is in front. `true` if there was nothing to close,
    /// which leaves the game.
    pub fn escape(&mut self) -> bool {
        !self.showing
            && self.offering.take().is_none()
            && self.craft.take().is_none()
            && self.boons.take().is_none()
    }
}
