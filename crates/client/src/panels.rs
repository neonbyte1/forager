//! The screens of markets (`objMarketInventory`), vaults (`objStorageInventory`),
//! slot machines (`objSlots`), spirit orbs (`objSpiritOrbAllocation`) and the fuel
//! of nuclear machines that make nothing.

use forager_sim::World;
use macroquad::prelude::*;

use crate::craft_panel;
use crate::gui::{Gui, faded};
use crate::lui;
use crate::player_menu::Order;
use crate::strings::Strings;

const SHADE: f32 = 0.5;

/// A screen over the game.
pub enum Screen {
    Fuel(u32),
}

pub struct Panel {
    pub screen: Screen,
    /// Which local player uses it.
    pub player: usize,
}

impl Panel {
    /// Draws the screen and takes its input. `false` once it should close.
    pub fn frame(
        &mut self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        orders: &mut Vec<Order>,
    ) -> bool {
        match &mut self.screen {
            Screen::Fuel(station) => {
                let Some(cells) = world
                    .map()
                    .objects()
                    .iter()
                    .find(|object| object.id == *station)
                    .map(|object| object.upkeep.fuel_cells)
                else {
                    return false;
                };

                gui.rect(lui::screen(), faded(BLACK, SHADE));
                craft_panel::fuel(gui, strings, world, *station, cells, orders);

                true
            }
        }
    }
}
