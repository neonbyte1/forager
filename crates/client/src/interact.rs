//! What E and the right button do with what is pointed at.

use forager_sim::{ALTAR, SHRINE, Station, usable};
use macroquad::prelude::*;

use crate::boon_panel::BoonPanel;
use crate::craft_panel::Panel;
use crate::game::screens::Screens;
use crate::session::Session;
use crate::socket_panel::SocketPanel;

pub const VAULT: &str = "objVault";

/// Opens or uses what the local player `index` points at.
pub fn use_aimed(session: &mut Session, screens: &mut Screens, index: usize, aim: Vec2) {
    let Some(object) = session.aimed_at(index, aim) else {
        return;
    };
    let id = object.id;

    if let Some(job) = &object.job {
        let world = session.world();

        screens.craft =
            Station::of(&object.name).map(|kind| Panel::open(id, kind, index, &job.last, world));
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
