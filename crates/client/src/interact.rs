//! What E and the right button do with what is pointed at.

use forager_protocol::MenuAction;
use forager_sim::{
    ALTAR, BALLISTA, LOCOMOTIVE, MARKET, MINING_ROD, MUSEUM_BUNDLE, Map, POWER_PLANT, SHRINE,
    SLOT_MACHINE, Station, TILE, TRADER, WARDROBE, usable,
};
use macroquad::prelude::*;

use crate::boon_panel::BoonPanel;
use crate::craft_panel::Panel;
use crate::game::screens::Screens;
use crate::panels;
use crate::session::{Session, Shown};
use crate::socket_panel::SocketPanel;

pub const VAULT: &str = "objVault";

/// Opens or uses what the local player `index` points at.
pub fn use_aimed(session: &mut Session, screens: &mut Screens, index: usize, aim: Vec2) {
    let map = session.world().map();
    let train = session
        .players()
        .iter()
        .filter(|player| player.local)
        .nth(index)
        .filter(|player| driving(map, player))
        .and_then(|player| {
            map.objects().iter().find(|object| {
                object.name == LOCOMOTIVE && object.position.distance(player.position) < TILE
            })
        })
        .map(|object| object.id);

    // Getting off goes without pointing at the train.
    if let Some(train) = train {
        session.use_object(index, train);

        return;
    }

    let Some(object) = session.aimed_at(index, aim) else {
        return;
    };
    let id = object.id;

    let nuclear = [MINING_ROD, BALLISTA, POWER_PLANT].contains(&object.name.as_str())
        && object.upkeep.nuclear;
    let near = index == 0 && session.world().welcomes(object);
    let heard = [TRADER, WARDROBE, MUSEUM_BUNDLE].contains(&object.name.as_str());
    let bundle = session.world().bundle_of(object);

    if object.name == SLOT_MACHINE
        && session.world().inventory().coins < f64::from(session.world().slot_price())
    {
        screens.broke = Some(index);
    }

    let screen = match object.name.as_str() {
        MARKET => Some(panels::Screen::Market(id)),
        TRADER => Some(panels::Screen::Trader {
            trader: id,
            age: 0.0,
        }),
        WARDROBE => Some(panels::Screen::Wardrobe(Box::default())),
        MUSEUM_BUNDLE if near => bundle
            .and_then(|bundle| u8::try_from(bundle).ok())
            .map(|bundle| panels::Screen::Donate { bundle, age: 0.0 }),
        VAULT => Some(panels::Screen::Vault(id)),
        SLOT_MACHINE
            if session.world().inventory().coins >= f64::from(session.world().slot_price()) =>
        {
            Some(panels::Screen::Slots {
                machine: id,
                seen: false,
                waited: 0.0,
            })
        }
        _ if nuclear => Some(panels::Screen::Fuel(id)),
        _ => None,
    };

    if let Some(screen) = screen {
        if matches!(screen, panels::Screen::Slots { .. }) {
            session.menu(index, MenuAction::PlaySlots(id));
        }

        // The trader, the wardrobe and the pedestals are heard too.
        if heard {
            session.use_object(index, id);
        }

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

/// Whether the player sits in a locomotive.
pub fn driving(map: &Map, player: &Shown) -> bool {
    player.riding
        && map.objects().iter().any(|object| {
            object.name == LOCOMOTIVE && object.position.distance(player.position) < TILE
        })
}
