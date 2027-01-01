//! What E and the right button do with what is pointed at.

use forager_sim::{ALTAR, BALLISTA, MINING_ROD, POWER_PLANT, SHRINE, Station, usable};
use macroquad::prelude::*;

use crate::boon_panel::BoonPanel;
use crate::craft_panel::Panel;
use crate::game::screens::Screens;
use crate::panels;
use crate::session::Session;
use crate::socket_panel::SocketPanel;

pub const VAULT: &str = "objVault";

/// Opens or uses what the local player `index` points at.
pub fn use_aimed(session: &mut Session, screens: &mut Screens, index: usize, aim: Vec2) {
    let Some(object) = session.aimed_at(index, aim) else {
        return;
    };
    let id = object.id;

    let nuclear = [MINING_ROD, BALLISTA, POWER_PLANT].contains(&object.name.as_str())
        && object.upkeep.nuclear;

    let screen = match object.name.as_str() {
        _ if nuclear => Some(panels::Screen::Fuel(id)),
        _ => None,
    };

    if let Some(screen) = screen {
        screens.panel = Some(panels::Panel {
            screen,
            player: index,
        });
    } else if object.job.is_some() {
        screens.craft = Station::of(&object.name).map(|kind| Panel::open(id, kind, index));
    } else if index == 0 && session.world().takes_offering(object) {
        screens.offering = Some(SocketPanel::new(id));
    } else if usable(object) {
        let boons = object.name == SHRINE && object.upkeep.cooldown == 0 || object.name == ALTAR;

        if boons && index == 0 {
            screens.boons = Some(BoonPanel::new(id));
        }

        session.use_object(index, id);
    }
}
