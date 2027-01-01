//! Markets, banks, slot machines and what is moved in and out of vaults, as in
//! Forager 4.1.9.

use crate::story::feat;
use glam::{Vec2, vec2};

use crate::Sfx;
use crate::build::VAULT;
use crate::gather::{COIN, Change};
use crate::map::Object;
use crate::registry::{self, id};
use crate::stats::skill;
use crate::{PlayerId, TICKS_PER_SECOND, World};

pub const MARKET: &str = "objMarket";
pub const BANK: &str = "objBank";
pub const SLOT_MACHINE: &str = "objSlotMachine";
/// Ticks from one restock to the next, and how much faster the supply skill and the
/// merchant's medallion count it down.
pub const RESTOCK_TICKS: f64 = 600.0 * TICKS_PER_SECOND as f64;
const JACKPOT: u8 = 2;
const BANKED_COINS: f64 = 1_000_000.0;
const SUPPLY_RUSH: f64 = 0.5;
const MEDALLION_RUSH: f64 = 0.3;
const MEDALLION: u16 = 301;
/// Work for one coin in a bank.
const COIN_WORK: u32 = 10 * TICKS_PER_SECOND as u32;
const BANK_PERIOD: u32 = 20;
/// Coins a game of the slot machine costs, and what the bargain skill takes off in
/// percent.
const PRICE: u32 = 100;
const BARGAIN_PERCENT: u32 = 15;
/// What the reels can show besides two drawn items.
const REEL_FIXED: [u16; 5] = [id::COIN, id::EMERALD, id::RUBY, id::AMETHYST, id::TOPAZ];
const FIRST_DRAW: (u32, u32) = (0, 53);
const SECOND_DRAW: (u32, u32) = (54, 110);
/// Draws replaced by another item.
const REPLACED: [(u16, u16); 3] = [
    (id::COAL_ALTERNATIVE, id::COAL),
    (id::STEEL_ALTERNATIVE, id::STEEL),
    (id::TRANSMUTATION, id::STEEL),
];
const ARTIFACTS: std::ops::RangeInclusive<u16> = 46..=52;
const ARTIFACT_PERCENT: u32 = 70;
const ARTIFACT_STAND_IN: [u16; 2] = [28, 30];
const NEVER: [u16; 3] = [239, 241, 242];
/// Ticks a reel shows its picture: at the start, then by how many have stopped.
const FIRST_SPIN: u16 = TICKS_PER_SECOND as u16 / 5;

/// A game at a slot machine.
#[derive(Clone, Debug, PartialEq)]
pub struct SlotGame {
    pub player: PlayerId,
    pub machine: u32,
    pub at: Vec2,
    /// What each reel shows, by item number.
    pub reels: [u16; 3],
    pub stopped: u8,
    pub(crate) pool: Vec<u16>,
    pub(crate) wait: u16,
    /// What is won, and how many times over, less one.
    pub(crate) prize: (u16, u8),
}

impl SlotGame {
    /// A game as a mirror sees it.
    pub const fn seen(
        player: PlayerId,
        machine: u32,
        at: Vec2,
        reels: [u16; 3],
        stopped: u8,
    ) -> Self {
        Self {
            player,
            machine,
            at,
            reels,
            stopped,
            pool: Vec::new(),
            wait: 0,
            prize: (0, 0),
        }
    }
}

impl World {
    /// Ticks until the markets restock.
    pub const fn market_restock(&self) -> f64 {
        self.market_restock
    }

    pub const fn set_market_restock(&mut self, ticks: f64) {
        self.market_restock = ticks;
    }

    /// Coins banks ever made.
    pub const fn bank_coins(&self) -> u64 {
        self.bank_coins
    }

    pub const fn set_bank_coins(&mut self, coins: u64) {
        self.bank_coins = coins;
    }

    /// Games at slot machines that are under way.
    pub fn slot_games(&self) -> &[SlotGame] {
        &self.arena.scene.slot_games
    }

    /// The structure of this object within a player's reach.
    fn in_reach(&self, player: PlayerId, id: u32, object: &str) -> Option<&Object> {
        self.map
            .objects()
            .iter()
            .find(|found| found.id == id && found.name == object)
            .filter(|found| self.within_reach(player, found))
    }

    /// One tick of the restock timer, which only runs while there is a market.
    pub(crate) fn run_markets(&mut self) {
        if !self
            .map
            .objects()
            .iter()
            .any(|object| object.name == MARKET)
        {
            return;
        }

        let mut step = 1.0;

        if self.character.has(skill::SUPPLY) {
            step += SUPPLY_RUSH;
        }

        if self.wears_item(MEDALLION) {
            step += MEDALLION_RUSH;
        }

        self.market_restock -= step;

        if self.market_restock > 0.0 {
            return;
        }

        self.market_restock = RESTOCK_TICKS;

        let markets: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == MARKET)
            .map(|object| object.id)
            .collect();

        for market in markets {
            self.restock(market);
        }
    }

    pub(crate) fn restock(&mut self, market: u32) {
        let stock = self.market_stock();

        if let Some(building) = self.buildings.get_mut(&market) {
            building.stock.clone_from(&stock);
            self.changes.push(Change::Stock(market, stock));
        }
    }

    /// Buys one of what a market offers, or as many as can be paid.
    pub fn buy(&mut self, player: PlayerId, market: u32, slot: u8, all: bool) {
        if self.in_reach(player, market, MARKET).is_none() {
            return;
        }

        let Some(&(item, left, price)) = self
            .buildings
            .get(&market)
            .and_then(|building| building.stock.get(usize::from(slot)))
        else {
            return;
        };
        let Some(key) = registry::item_number(item).map(|item| item.key) else {
            return;
        };
        let afford = (self.inventory.coins / f64::from(price.max(1))).floor() as u32;
        let count = left.min(afford).min(if all { left } else { 1 });

        if count == 0 || item != id::DROID && !self.has_room(key) {
            return;
        }

        self.inventory.coins -= f64::from(price) * f64::from(count);

        if item == id::DROID {
            let at = self.players[&player].position;

            for _ in 0..count {
                self.build_droid(at);
            }
        } else {
            self.stow(key, count);
            self.sound_gain(key);
        }

        self.sound(Sfx::MarketBuy);
        self.report_inventory();

        if let Some(building) = self.buildings.get_mut(&market)
            && let Some(held) = building.stock.get_mut(usize::from(slot))
        {
            held.1 -= count;

            let stock = building.stock.clone();

            self.changes.push(Change::Stock(market, stock));
        }
    }

    /// Sells one of what lies in an inventory slot at a market, or all of it.
    pub fn sell_at(&mut self, player: PlayerId, market: u32, slot: u8, all: bool) {
        let Some(at) = self
            .in_reach(player, market, MARKET)
            .and_then(|_| self.players.get(&player).map(|player| player.position))
        else {
            return;
        };
        let Some((item, held)) = self
            .inventory
            .slots
            .get(usize::from(slot))
            .and_then(Clone::clone)
        else {
            return;
        };
        let count = if all { held } else { 1 };

        if let Some(Some((_, left))) = self.inventory.slots.get_mut(usize::from(slot)) {
            *left -= count;

            if *left == 0 {
                self.inventory.slots[usize::from(slot)] = None;
            }
        }

        self.proceeds(&item, count, at);
        self.report_inventory();
    }

    /// What selling brings: experience with the skill for it and coins at the
    /// seller's feet.
    pub(crate) fn proceeds(&mut self, item: &str, count: u32, at: Vec2) {
        /// Coins per point of experience a sale teaches.
        const COINS_PER_EXPERIENCE: f64 = 6.0;
        /// The skill that makes selling teach something.
        const TRADING: u16 = 25;

        let value = self.sale_value(item);

        self.sound(Sfx::MarketSell);

        if self.character.has(TRADING) {
            let experience = (value / COINS_PER_EXPERIENCE).ceil() * f64::from(count);

            self.gain_experience(experience as f32);
        }

        let coins = (value * f64::from(count)).ceil() as u32;

        if coins > 0 {
            self.drop_item(COIN.to_owned(), coins, at);
        }
    }

    /// One round of every bank.
    pub(crate) fn run_banks(&mut self) {
        if !self.ticks.is_multiple_of(BANK_PERIOD) {
            return;
        }

        let banks: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == BANK && object.riddle.frozen == 0)
            .map(|object| object.id)
            .collect();

        for id in banks {
            let Some(boosted) = self.spend_boost(id) else {
                continue;
            };
            let Some(speed) = self
                .map
                .objects()
                .iter()
                .find(|object| object.id == id)
                .map(|object| self.craft_speed(object, boosted))
            else {
                continue;
            };
            let Some(object) = self.map.object_by_id(id) else {
                continue;
            };

            object.upkeep.work += (speed * BANK_PERIOD as f32) as u32;

            if object.upkeep.work < COIN_WORK {
                continue;
            }

            self.bank_coins += 1;
            self.feat_set(
                feat::BANKER,
                (self.bank_coins as f64 / BANKED_COINS * 100.0).min(100.0),
            );
            self.maintain(id, |upkeep| {
                upkeep.work = 0;
                upkeep.stored += 1;
            });
        }
    }

    /// Takes the coins out of a bank.
    pub(crate) fn empty_bank(&mut self, id: u32) -> bool {
        let Some((stored, at)) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == id && object.name == BANK)
            .map(|object| (object.upkeep.stored, object.position))
        else {
            return false;
        };

        if stored == 0 {
            return false;
        }

        self.maintain(id, |upkeep| upkeep.stored = 0);
        self.sound(Sfx::UseStructure);
        self.drop_item(COIN.to_owned(), stored, at);

        true
    }

    /// What a game costs now.
    pub fn slot_price(&self) -> u32 {
        if self.character.has(skill::BARGAIN) {
            PRICE - PRICE * BARGAIN_PERCENT / 100
        } else {
            PRICE
        }
    }

    fn reel_pool(&mut self) -> Vec<u16> {
        let mut first = self.rng.range(FIRST_DRAW.0, FIRST_DRAW.1) as u16;

        if let Some(&(_, stand_in)) = REPLACED.iter().find(|&&(drawn, _)| drawn == first) {
            first = stand_in;
        }

        if ARTIFACTS.contains(&first) && self.rng.percent(ARTIFACT_PERCENT) {
            first = self.rng.pick(&ARTIFACT_STAND_IN).unwrap_or(first);
        }

        let second = self.rng.range(SECOND_DRAW.0, SECOND_DRAW.1) as u16;

        REEL_FIXED
            .into_iter()
            .chain([first, second])
            .filter(|item| !NEVER.contains(item))
            .collect()
    }

    /// Starts a game at a slot machine, if it can be paid.
    pub fn play_slots(&mut self, player: PlayerId, machine: u32) -> bool {
        let Some(at) = self
            .in_reach(player, machine, SLOT_MACHINE)
            .map(|object| object.position)
        else {
            return false;
        };
        let price = f64::from(self.slot_price());

        if self.inventory.coins < price
            || self
                .slot_games()
                .iter()
                .any(|game| game.player == player || game.machine == machine)
        {
            return false;
        }

        self.inventory.coins -= price;
        self.sound(Sfx::UseStructure);
        self.report_inventory();

        let pool = self.reel_pool();
        let reels = [pool[0], pool[1], pool[2]];

        self.arena.scene.slot_games.push(SlotGame {
            player,
            machine,
            at: vec2(at.x, at.y),
            reels,
            stopped: 0,
            pool,
            wait: FIRST_SPIN,
            prize: (0, 0),
        });

        true
    }

    /// Stops the next reel of a player's game, and pays after the last.
    pub fn stop_reel(&mut self, player: PlayerId) {
        let Some(index) = self
            .slot_games()
            .iter()
            .position(|game| game.player == player)
        else {
            return;
        };
        let game = &mut self.arena.scene.slot_games[index];
        let [first, second, third] = game.reels;

        match game.stopped {
            1 if second == first => game.prize = (first, 1),
            2 if third == second => game.prize = (third, 2),
            2 if third == first => game.prize = (third, 1),
            _ => {}
        }

        game.stopped += 1;

        let (stopped, prize) = (game.stopped, game.prize.1);
        // A reel that matches rings higher; three that match none are a loss.
        let sfx = match (stopped, prize) {
            (3, 0) => Sfx::SlotLost,
            (_, 0) => Sfx::SlotLow,
            (2, _) => Sfx::SlotMiddle,
            _ => Sfx::SlotHigh,
        };

        self.sound(sfx);

        let game = &mut self.arena.scene.slot_games[index];

        if game.stopped < 3 {
            return;
        }

        let game = self.arena.scene.slot_games.remove(index);
        let (item, times) = game.prize;

        self.save_wanted = true;

        if times >= JACKPOT {
            self.feat_done(feat::WINNER);
        }

        if times > 0
            && let Some(item) = registry::item_number(item)
        {
            self.sound(Sfx::MarketBuy);
            self.drop_item(item.key.to_owned(), u32::from(times) + 1, game.at);
        }
    }

    /// One tick of the reels still spinning.
    pub(crate) fn spin_reels(&mut self) {
        let rng = &mut self.rng;
        let mut turned = 0;

        for game in &mut self.arena.scene.slot_games {
            if game.wait > 0 {
                game.wait -= 1;

                continue;
            }

            game.wait = (TICKS_PER_SECOND / (2.0 + f32::from(game.stopped) / 2.0)) as u16;
            turned += 1;

            for reel in game.reels.iter_mut().skip(usize::from(game.stopped)) {
                let shown = *reel;

                while *reel == shown {
                    let Some(other) = rng.pick(&game.pool) else {
                        break;
                    };

                    *reel = other;
                }
            }
        }

        for _ in 0..turned {
            self.sound(Sfx::SlotTick);
        }
    }

    /// Whether a vault would take an item.
    fn vault_place(&self, vault: u32, item: &str) -> Option<usize> {
        let object = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == vault)?;
        let kept = |slot: usize| object.locks.get(slot).and_then(Option::as_deref);

        object
            .storage
            .iter()
            .enumerate()
            .position(|(slot, held)| {
                held.as_ref().is_some_and(|(held, _)| held == item) || kept(slot) == Some(item)
            })
            .or_else(|| {
                object
                    .storage
                    .iter()
                    .enumerate()
                    .position(|(slot, held)| held.is_none() && kept(slot).is_none())
            })
    }

    /// Moves one, or all, of an inventory slot into a vault.
    pub fn store(&mut self, player: PlayerId, vault: u32, slot: u8, all: bool) {
        if self.in_reach(player, vault, VAULT).is_none() {
            return;
        }

        let slot = usize::from(slot);
        let Some((item, held)) = self.inventory.slots.get(slot).and_then(Clone::clone) else {
            return;
        };
        let Some(place) = self.vault_place(vault, &item) else {
            return;
        };
        let count = if all { held } else { 1 };

        self.inventory.slots[slot] = (held > count).then(|| (item.clone(), held - count));
        self.deposit(vault, place, &item, count);
        self.report_inventory();
    }

    /// Moves one, or all, of a vault slot into the inventory.
    pub fn withdraw(&mut self, player: PlayerId, vault: u32, slot: u8, all: bool) {
        if self.in_reach(player, vault, VAULT).is_none() {
            return;
        }

        let slot = usize::from(slot);
        let Some((item, held)) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == vault)
            .and_then(|object| object.storage.get(slot).cloned().flatten())
        else {
            return;
        };
        let count = if all { held } else { 1 };

        if !self.inventory.add(&item, count) {
            return;
        }

        let Some(object) = self.map.object_by_id(vault) else {
            return;
        };

        object.storage[slot] = (held > count).then(|| (item, held - count));

        let storage = object.storage.clone();

        self.changes.push(Change::Storage(vault, storage));
        self.report_inventory();
    }

    /// Keeps a vault slot for what lies in it, or frees it again, with the skill for
    /// it.
    pub fn lock_slot(&mut self, player: PlayerId, vault: u32, slot: u8) {
        /// The skill that lets slots be locked.
        const LOCKING: u16 = 22;

        if !self.character.has(LOCKING) || self.in_reach(player, vault, VAULT).is_none() {
            return;
        }

        let slot = usize::from(slot);
        let Some(object) = self.map.object_by_id(vault) else {
            return;
        };
        let Some(held) = object.storage.get(slot) else {
            return;
        };
        let item = held.as_ref().map(|(item, _)| item.clone());

        object.locks.resize(object.storage.len(), None);

        let lock = &mut object.locks[slot];

        *lock = if lock.is_some() { None } else { item };

        let locks = object.locks.clone();

        self.changes.push(Change::Locks(vault, locks));
    }
}
