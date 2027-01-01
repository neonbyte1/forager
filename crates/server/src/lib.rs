//! Owns the world. Clients send their input and read the state; the same type runs
//! inside the game for solo play and hosting.

use std::collections::BTreeMap;

use forager_protocol::MenuAction;
use forager_sim::{Change, Command, IVec2, Map, Orb, PlayerId, Sfx, TICK, Vec2, World};

pub use crate::dedicated::{Dedicated, MAX_PLAYERS, server_key};
pub use crate::furnish::{
    add_rooms, drop_box, enemy_silhouettes, frame_counts, furnish, player_body, player_middle,
    prototypes, world_of,
};
pub use crate::library::{SlotInfo, delete_slot, leniency, slots};
pub use crate::newgame::{NewGame, layouts, new_progress_slot, new_slot};
pub use crate::session::{Hosting, MAX_GUESTS};
pub use crate::slot::{Slot, SlotError, load_slot, read_slot};
pub use crate::store::{Store, StoreError, check_slot, open_slot};

mod dedicated;
mod furnish;
mod library;
mod newgame;
mod session;
mod slot;
mod store;
mod writeback;

/// Longest pause made up for. After a longer stall the world just continues.
const MAX_CATCH_UP: f32 = 0.25;

pub struct Server {
    world: World,
    inputs: BTreeMap<PlayerId, Command>,
    /// Whether this world is the real one, or a guest's copy that only moves.
    gathers: bool,
    /// Where each player stood one tick ago.
    previous: BTreeMap<PlayerId, Vec2>,
    /// Seconds not yet simulated, always below one tick after [`Server::advance`].
    pending: f32,
}

impl Server {
    pub fn new(map: Map) -> Self {
        Self::of(World::new(map))
    }

    pub const fn of(world: World) -> Self {
        Self {
            world,
            gathers: true,
            inputs: BTreeMap::new(),
            previous: BTreeMap::new(),
            pending: 0.0,
        }
    }

    /// A copy of somebody else's world, which follows what it is told.
    pub const fn mirror(world: World) -> Self {
        let mut server = Self::of(world);

        server.gathers = false;

        server
    }

    pub fn apply(&mut self, change: Change) {
        self.world.apply(change);
    }

    /// Uses a door or dig spot; see [`World::use_object`].
    pub fn use_object(&mut self, id: PlayerId, object: u32) {
        if self.world.use_object(id, object) {
            self.previous.remove(&id);
        }
    }

    /// Puts an item into a socket or statue; see [`World::offer`].
    pub fn offer(&mut self, id: PlayerId, object: u32, item: &str) {
        self.world.offer(id, object, item);
    }

    /// Orders items at a station; see [`World::order`].
    pub fn order(&mut self, id: PlayerId, station: u32, item: &str, amount: Option<u32>) {
        self.world.order(id, station, item, amount);
    }

    /// Stops what a station is doing; see [`World::cancel`].
    pub fn cancel(&mut self, id: PlayerId, station: u32) {
        self.world.cancel(id, station);
    }

    /// Takes one of the boons a shrine offers; see [`World::choose_boon`].
    pub fn choose_boon(&mut self, id: PlayerId, shrine: u32, boon: u8) {
        self.world.choose_boon(id, shrine, boon);
    }

    /// Buys a land; see [`World::buy_land`].
    pub fn buy_land(&mut self, id: PlayerId, column: u8, row: u8) {
        self.world.buy_land(id, column.into(), row.into());
    }

    /// Learns a skill; see [`World::learn`].
    pub fn learn(&mut self, id: PlayerId, skill: u8) {
        if self.world.player(id).is_some() {
            self.world.learn(skill);
        }
    }

    /// Builds a structure; see [`World::build`].
    pub fn build(&mut self, id: PlayerId, structure: u8, column: i32, row: i32) {
        self.world.build(id, structure, IVec2::new(column, row));
    }

    /// Uses a repair kit; see [`World::repair`].
    pub fn repair(&mut self, id: PlayerId) {
        self.world.repair(id);
    }

    /// Does what a player's menu asked for.
    pub fn menu(&mut self, id: PlayerId, action: &MenuAction) {
        let world = &mut self.world;

        match action {
            MenuAction::Discard(item) => world.discard(id, item),
            MenuAction::Sell(item) => world.sell(id, item),
            MenuAction::SendToVault(item) => world.send_to_vault(id, item),
            MenuAction::Flag(item, flagged) => world.flag_item(item, *flagged),
            &MenuAction::Swap(from, to) => world.swap_slots(from, to),
            MenuAction::Sort => world.sort_inventory(),
            MenuAction::Use(item) => world.use_item(id, item),
            MenuAction::PutDown { item, column, row } => {
                world.put_down(id, item, IVec2::new(*column, *row));
            }
            &MenuAction::Fuel { station, count } => world.move_fuel(id, station, count),
            &MenuAction::Store { vault, slot, all } => world.store(id, vault, slot, all),
            &MenuAction::Withdraw { vault, slot, all } => world.withdraw(id, vault, slot, all),
            &MenuAction::LockSlot { vault, slot } => world.lock_slot(id, vault, slot),
            &MenuAction::Buy { market, slot, all } => world.buy(id, market, slot, all),
            &MenuAction::SellAt { market, slot, all } => world.sell_at(id, market, slot, all),
            &MenuAction::PlaySlots(machine) => {
                world.play_slots(id, machine);
            }
            MenuAction::StopReel => world.stop_reel(id),
            &MenuAction::Heard(speaker) => world.heard(id, speaker),
            &MenuAction::Answer { speaker, choice } => world.answer(id, speaker, choice),
            &MenuAction::Donate { bundle, slot, all } => world.donate(id, bundle, slot, all),
            &MenuAction::TradeBuy { trader, offer, all } => {
                world.buy_from_trader(id, trader, offer, all);
            }
            &MenuAction::TradeSell { trader, slot, all } => {
                world.sell_to_trader(id, trader, slot, all);
            }
            &MenuAction::Wear(number) => world.wear_cosmetic(number),
            MenuAction::Write { sign, words } => world.write_on_sign(id, *sign, words),
            MenuAction::MenuClosed => world.menu_closed(id),
            MenuAction::LeaveVoid => world.leave_void(),
            &MenuAction::LockToolbar(lock) => world.lock_toolbar(lock),
            MenuAction::ToggleGear(category) => world.toggle_gear(category),
            &MenuAction::Pin(pin) => world.set_pin(pin.map(Into::into)),
            &MenuAction::SpendOrb(offer) => {
                if let Some(&orb) = Orb::ALL.get(usize::from(offer)) {
                    world.spend_orb(id, orb);
                }
            }
        }
    }

    /// Goes where a portal or the end of a run sent the players; see
    /// [`World::travel`]. The owner saves first.
    pub fn travel(&mut self) {
        self.world.travel();
        self.previous.clear();
    }

    /// Puts a droid into a structure or takes it out; see [`World::toggle_droid`].
    pub fn toggle_droid(&mut self, id: PlayerId, structure: u32) {
        self.world.toggle_droid(id, structure);
    }

    /// Tells the world a lone player is looking at a menu; see
    /// [`World::set_menu_open`].
    pub fn set_menu_open(&mut self, open: bool) {
        self.world.set_menu_open(open);
    }

    /// Rolls out of the way; see [`World::roll`].
    pub fn roll(&mut self, id: PlayerId, toward: Option<Vec2>) {
        self.world.roll(id, toward);
    }

    /// Lets go of a drawn bow; see [`World::slacken`].
    pub fn slacken(&mut self, id: PlayerId) {
        self.world.slacken(id);
    }

    /// Takes something from the hotbar in hand; see [`World::select`].
    pub fn select(&mut self, id: PlayerId, slot: u8) {
        self.world.select(id, slot);
    }

    pub fn take_changes(&mut self) -> Vec<Change> {
        self.world.take_changes()
    }

    /// What is to be heard since the last call.
    pub fn take_sounds(&mut self) -> Vec<Sfx> {
        self.world.take_sounds()
    }

    pub const fn world(&self) -> &World {
        &self.world
    }

    /// For setting a world up before anyone plays in it.
    pub const fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    pub fn join(&mut self, position: Vec2) -> PlayerId {
        self.world.join(position)
    }

    pub fn leave(&mut self, id: PlayerId) {
        self.world.leave(id);
        self.inputs.remove(&id);
        self.previous.remove(&id);
    }

    /// The input stays in effect until it is replaced. Unknown players and values
    /// that are not finite are ignored: input will arrive from the network.
    pub fn set_input(&mut self, id: PlayerId, input: Command) {
        let finite = input.direction.is_finite()
            && input.swing.is_none_or(Vec2::is_finite)
            && input.pointer.is_none_or(Vec2::is_finite);

        if finite && self.world.player(id).is_some() {
            self.inputs.insert(id, input);
        }
    }

    /// Where to draw a player: between the last two ticks, by the time not yet
    /// simulated. Screens refresh at other rates than the world ticks, and drawing
    /// the tick positions alone makes movement stutter.
    pub fn shown_position(&self, id: PlayerId) -> Option<Vec2> {
        let current = self.world.player(id)?.position;
        let previous = self.previous.get(&id).copied().unwrap_or(current);

        Some(previous.lerp(current, self.pending / TICK))
    }

    pub fn place(&mut self, id: PlayerId, position: Vec2) {
        self.world.place(id, position);
        self.previous.remove(&id);
    }

    /// Returns how many ticks were simulated.
    pub fn advance(&mut self, elapsed: f32) -> u32 {
        self.pending = (self.pending + elapsed).min(MAX_CATCH_UP);

        let mut ticks = 0;

        while self.pending >= TICK {
            self.previous.clear();
            self.previous.extend(
                self.world
                    .players()
                    .map(|(id, player)| (id, player.position)),
            );
            self.world.step(&self.inputs);

            if self.gathers {
                self.world.gather(&self.inputs);
            } else {
                // A mirror hears what the owner of the world tells it.
                self.world.take_sounds();
            }

            self.pending -= TICK;
            ticks += 1;
        }

        ticks
    }
}

#[cfg(test)]
mod tests;
