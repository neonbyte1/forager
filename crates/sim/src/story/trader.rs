//! The night's trader: when he comes, what he offers and the dealing with him.

use crate::clock::NIGHT;
use crate::registry;
use crate::stats::skill;
use crate::{Change, PlayerId, Sfx, World};

pub const TRADER: &str = "objTrader";
const OFFERS: usize = 3;
const LANDS_FOR_TRADER: u32 = 8;
const COMING_CHANCE: u32 = 50;
const MARKUP: (f32, f32) = (1.8, 2.2);
const BARGAIN_FACTOR: f64 = 0.85;
const MOST_OFFERED: u32 = 5;
/// `8 + 8 * size`.
const REACH: f32 = 16.0;

impl World {
    /// Rolls three offers of the pool.
    pub fn stock_trader(&mut self, trader: u32) {
        let mut pool = registry::trader_pool().to_vec();
        let mut stock = Vec::with_capacity(OFFERS);

        for _ in 0..OFFERS.min(pool.len()) {
            let pick = self.rng.range(0, pool.len() as u32 - 1) as usize;
            let item = pool.swap_remove(pick);
            let value = registry::item_number(item).map_or(0, |item| item.value);
            let mut price = f64::from(value) * f64::from(self.rng.between(MARKUP.0, MARKUP.1));

            if self.character.has(skill::BARGAIN) {
                price *= BARGAIN_FACTOR;
            }

            let count = self.rng.range(1, MOST_OFFERED);

            stock.push((item, count, price.ceil() as u32));
        }

        self.set_stock(trader, stock);
    }

    /// The offers a save kept, whose counts are rolled anew.
    pub fn restock_saved_trader(&mut self, trader: u32, offers: &[(u16, u32)]) {
        let stock = offers
            .iter()
            .map(|&(item, price)| {
                let count = self.rng.range(1, MOST_OFFERED);
                let count = if item == 0 { 0 } else { count };

                (item, count, price)
            })
            .collect();

        self.set_stock(trader, stock);
    }

    fn set_stock(&mut self, trader: u32, stock: Vec<(u16, u32, u32)>) {
        self.buildings
            .entry(trader)
            .or_default()
            .stock
            .clone_from(&stock);
        self.changes.push(Change::Stock(trader, stock));
    }

    /// Comes at nightfall half the time and is gone with the night.
    pub(super) fn run_traders(&mut self) {
        let falls = self.clock.state() == NIGHT && self.clock.timer() == 0;

        if !falls && self.clock.is_night() {
            return;
        }

        let leaving: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == TRADER)
            .map(|object| object.id)
            .collect();

        for id in leaving {
            self.buildings.remove(&id);
            self.remove_object(id);
        }

        if !falls
            || !(self.character.lands >= LANDS_FOR_TRADER || self.character.is_single_island())
            || self.rng.range(1, 100) > COMING_CHANCE
        {
            return;
        }

        if self.spawn_natural(Some(TRADER))
            && let Some(trader) = self
                .map
                .objects()
                .iter()
                .rev()
                .find(|object| object.name == TRADER)
                .map(|object| object.id)
        {
            self.stock_trader(trader);
        }
    }

    fn at_trader(&self, player: PlayerId, trader: u32) -> bool {
        self.map
            .objects()
            .iter()
            .find(|object| object.id == trader && object.name == TRADER)
            .and_then(|object| self.gap_to(player, object.area()))
            .is_some_and(|gap| gap <= REACH)
    }

    /// Buys one, or as many as can be paid, of one of a trader's offers.
    pub fn buy_from_trader(&mut self, player: PlayerId, trader: u32, offer: u8, all: bool) {
        if !self.at_trader(player, trader) {
            return;
        }

        let Some(mut stock) = self.building(trader).map(|building| building.stock.clone()) else {
            return;
        };
        let Some(line) = stock.get_mut(usize::from(offer)) else {
            return;
        };
        let (number, price) = (line.0, f64::from(line.2));
        let Some(item) = registry::item_number(number) else {
            return;
        };
        let mut bought = false;

        while line.1 > 0 && self.inventory.coins >= price && self.has_room(item.key) {
            self.inventory.coins -= price;

            if !self.stow(item.key, 1) {
                self.inventory.coins += price;

                break;
            }

            line.1 -= 1;
            bought = true;

            if !all {
                break;
            }
        }

        if bought {
            self.set_stock(trader, stock);
            self.report_inventory();
            self.sound(Sfx::MarketBuy);
            self.request_save();
        }
    }

    /// Sells one, or all, of an inventory slot to a trader.
    pub fn sell_to_trader(&mut self, player: PlayerId, trader: u32, slot: u8, all: bool) {
        if !self.at_trader(player, trader) {
            return;
        }

        let Some(at) = self.players.get(&player).map(|player| player.position) else {
            return;
        };
        let Some(place) = self.inventory.slots.get_mut(usize::from(slot)) else {
            return;
        };
        let Some((item, held)) = place.as_mut() else {
            return;
        };
        let item = item.clone();
        let count = if all { *held } else { 1 };

        *held -= count;

        if *held == 0 {
            *place = None;
        }

        self.proceeds(&item, count, at);
        self.report_inventory();
        self.sound(Sfx::MarketSell);
        self.request_save();
    }
}
