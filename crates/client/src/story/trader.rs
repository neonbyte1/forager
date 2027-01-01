//! `objTraderInventory`.

use forager_protocol::MenuAction;
use forager_sim::{TRADER, World, registry};
use macroquad::prelude::*;

use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::elastic;
use crate::lui;
use crate::panels::{carried, pressed, slot, tooltip};
use crate::player_menu::Order;
use crate::strings::Strings;

const TICKS_PER_SECOND: f32 = 60.0;
const SHADE: f32 = 0.5;
const TRADER_SPRITE: &str = "sprTrader";
const OFFER_STEP: f32 = 120.0;
const HALF_CELL: f32 = 48.0;
const BACKPACK: &str = "Forager.Backpack";

/// `false` once the trader is gone.
pub fn screen(
    gui: &mut Gui<'_>,
    strings: &Strings,
    world: &World,
    trader: u32,
    age: f32,
    orders: &mut Vec<Order>,
) -> bool {
    let here = world
        .map()
        .objects()
        .iter()
        .any(|object| object.id == trader && object.name == TRADER);
    let Some(building) = world.building(trader).filter(|_| here) else {
        return false;
    };
    let size = gui::size();
    let pop = elastic(1.0, 2.0, age * TICKS_PER_SECOND, TICKS_PER_SECOND);

    gui.rect(lui::screen(), faded(BLACK, SHADE));

    for (key, across, down) in [
        ("uiMarketSell", -175.0, 250.0),
        ("uiMarketBuy", 425.0, 225.0),
    ] {
        gui.text(
            Face::Menu,
            strings.get(key),
            vec2(size.x * 0.5 + across, (size.y * 0.5 - down) * pop / 2.0),
            2.0,
            Align::Centre,
            YELLOW,
        );
    }

    if let Some(backpack) = world.worn(BACKPACK) {
        let places = world.inventory().slots.len() as f32;

        gui.item(
            backpack,
            vec2(size.x * 0.5 - 150.0, size.y * 0.5 + 200.0 + places),
            2.0 * pop,
            WHITE,
        );
    }

    gui.sprite(
        TRADER_SPRITE,
        0,
        vec2(size.x * 0.5 + 410.0, (size.y * 0.5 + 175.0) * pop / 2.0),
        4.0,
        WHITE,
    );

    let mut pointed = None;
    let offered_at = |offer: usize| {
        vec2(
            size.x * 0.5 + 290.0 + OFFER_STEP * offer as f32,
            (size.y * 0.5 - 125.0) * pop / 2.0,
        )
    };
    let around = |at: Vec2| {
        Rect::new(
            at.x - HALF_CELL,
            at.y - HALF_CELL,
            HALF_CELL * 2.0,
            HALF_CELL * 2.0,
        )
    };

    for (offer, &(item, count, price)) in building.stock.iter().enumerate() {
        let at = offered_at(offer);
        let item = registry::item_number(item).filter(|_| count > 0);

        slot(gui, strings, at, item.map(|item| (item.key, count)));

        let area = around(at);
        let Some(item) = item else {
            continue;
        };

        if gui::hovering(area) {
            pointed = Some((at, item.key, u64::from(price)));
        }

        if let Some(all) = pressed(area) {
            orders.push(Order::Menu(MenuAction::TradeBuy {
                trader,
                offer: offer as u8,
                all,
            }));
        }
    }

    let stock: Vec<Rect> = (0..building.stock.len())
        .map(|offer| around(offered_at(offer)))
        .collect();

    if let Some((slot, all)) = carried(gui, strings, world, &stock) {
        orders.push(Order::Menu(MenuAction::TradeSell { trader, slot, all }));
    }

    if let Some((at, item, price)) = pointed {
        tooltip(gui, strings, at, item, price);
    }

    true
}
