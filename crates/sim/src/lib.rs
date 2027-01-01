//! World state and rules. Advances in fixed ticks from player input; knows nothing
//! about windows, files or the network.

use std::collections::BTreeMap;

use crate::rng::Rng;
use crate::stats::skill;

pub use glam::{Vec2, vec2};

pub use crate::craft::{Job, NOTHING, Recipe, Station, Storage};
pub use crate::gather::{
    AIM_SLACK, COIN, Change, DIG_SPOT, Drop, Inventory, PICKUP_RADIUS, REACH, damage, usable,
};
pub use crate::map::{
    Area, Biome, Door, Kind, LAND_TILES, LANDS, Layer, MAP_TILES, Map, Object, ROOM_OBJECTS, Room,
    TILE, Tile,
};
pub use crate::player::{Player, SPEED, Swing};
pub use crate::puzzle::{LANTERN_DOWN, offered};
pub use crate::stats::Character;

mod craft;
mod gather;
mod loot;
mod map;
mod player;
mod puzzle;
mod rng;
mod stats;

/// Seconds simulated by one [`World::step`].
pub const TICK: f32 = 1.0 / TICKS_PER_SECOND;
const TICKS_PER_SECOND: f32 = 60.0;
/// The gear slot holding the pickaxe.
pub const PICKAXE: &str = "Forager.Pickaxe";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlayerId(u32);

impl PlayerId {
    /// What stands for this player in messages.
    pub const fn number(self) -> u32 {
        self.0
    }
}

/// What a player wants to do.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Command {
    pub direction: Vec2,
    /// Where the pickaxe is swung to, while the button is held.
    pub swing: Option<Vec2>,
}

pub struct World {
    map: Map,
    /// The space a player takes up, relative to their position.
    body: Area,
    drops: Vec<Drop>,
    inventory: Inventory,
    changes: Vec<Change>,
    /// What the players wear and wield, by category.
    gear: Vec<(String, String)>,
    character: Character,
    rng: Rng,
    /// What lies in the graveyard tower's sockets.
    sockets: [String; 4],
    /// Pillars pushed in, in order.
    pillars: u8,
    /// Where each player indoors came in from.
    outside: BTreeMap<PlayerId, Vec2>,
    next_drop: u32,
    players: BTreeMap<PlayerId, Player>,
    next_id: u32,
}

impl World {
    pub fn new(map: Map) -> Self {
        Self {
            map,
            body: Area {
                min: Vec2::ZERO,
                max: Vec2::ZERO,
            },
            drops: Vec::new(),
            inventory: Inventory {
                slots: Vec::new(),
                coins: 0.0,
            },
            changes: Vec::new(),
            gear: Vec::new(),
            character: Character::default(),
            rng: Rng::new(0),
            sockets: std::array::from_fn(|_| NOTHING.to_owned()),
            outside: BTreeMap::new(),
            pillars: 0,
            next_drop: 0,
            players: BTreeMap::new(),
            next_id: 0,
        }
    }

    /// Ids are never reused, so a late message cannot act for somebody else.
    pub fn join(&mut self, position: Vec2) -> PlayerId {
        let id = PlayerId(self.next_id);

        self.next_id += 1;
        self.players
            .insert(id, Player::new(position.clamp(Vec2::ZERO, self.map.size())));

        id
    }

    pub fn leave(&mut self, id: PlayerId) {
        self.players.remove(&id);
        self.outside.remove(&id);
    }

    pub const fn map(&self) -> &Map {
        &self.map
    }

    pub const fn map_mut(&mut self) -> &mut Map {
        &mut self.map
    }

    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        self.players.get(&id)
    }

    pub fn players(&self) -> impl Iterator<Item = (PlayerId, &Player)> {
        self.players.iter().map(|(&id, player)| (id, player))
    }

    /// Moves a player without regard to the ground, as when a guest is told where
    /// the server has them.
    pub fn place(&mut self, id: PlayerId, position: Vec2) {
        if let Some(player) = self.players.get_mut(&id) {
            player.position = position.clamp(Vec2::ZERO, self.map.size());
        }
    }

    pub const fn set_body(&mut self, body: Area) {
        self.body = body;
    }

    /// The pickaxe, empty if there is none.
    pub fn tool(&self) -> &str {
        self.gear_in(PICKAXE).unwrap_or_default()
    }

    /// Every gear slot and what is in it.
    pub fn gear(&self) -> impl Iterator<Item = (&str, &str)> {
        self.gear
            .iter()
            .map(|(category, item)| (category.as_str(), item.as_str()))
    }

    fn gear_in(&self, category: &str) -> Option<&str> {
        self.gear()
            .find(|&(held, _)| held == category)
            .map(|(_, item)| item)
    }

    /// Whether anything was ever put in this gear slot.
    pub fn owns(&self, category: &str) -> bool {
        self.gear_in(category).is_some_and(|item| item != NOTHING)
    }

    pub fn set_gear(&mut self, category: &str, item: &str) {
        match self.gear.iter_mut().find(|(held, _)| held == category) {
            Some((_, held)) => item.clone_into(held),
            None => self.gear.push((category.to_owned(), item.to_owned())),
        }
    }

    pub const fn character(&self) -> &Character {
        &self.character
    }

    pub fn set_character(&mut self, character: Character) {
        self.character = character;
    }

    /// Starts chance over; without this every world rolls the same.
    pub const fn reseed(&mut self, seed: u64) {
        self.rng = Rng::new(seed);
    }

    /// Seconds a pickaxe swing takes.
    pub fn swing_seconds(&self) -> f32 {
        self.character.attack_ticks / TICKS_PER_SECOND
    }

    /// Uses what the player stands at: goes through a door, digs up a secret or
    /// presses a switch. `false` if there is nothing of the kind in reach.
    pub fn use_object(&mut self, id: PlayerId, object: u32) -> bool {
        let Some(player) = self.players.get(&id) else {
            return false;
        };
        let from = player.position;
        let Some(found) = self
            .map
            .objects()
            .iter()
            .find(|found| found.id == object && found.area().distance(from) <= REACH)
        else {
            return false;
        };

        if found.name == DIG_SPOT {
            let position = found.position;
            let land = (position / (LAND_TILES as f32 * TILE)).as_uvec2();
            let biome = Biome::of_land(land.x as usize, land.y as usize);

            for (item, count) in loot::dig(biome, &self.character, &mut self.rng) {
                self.drop_item(item.to_owned(), count, position);
            }

            self.map.remove(object);
            self.changes.push(Change::Removed(object));

            return true;
        }

        if puzzle::is_switch(&found.name) {
            let switch = found.clone();

            self.press(id, &switch);

            return true;
        }

        let to = match found.door {
            Some(Door::Into(room)) => {
                let Some(room) = self.map.rooms().get(room) else {
                    return false;
                };

                self.outside.insert(id, from);

                room.entry
            }
            Some(Door::Out) => {
                let Some(outside) = self.outside.remove(&id) else {
                    return false;
                };

                outside
            }
            None => return false,
        };

        self.place(id, to);

        true
    }

    /// Where the player is as far as the overworld is concerned: the door they went
    /// through, while indoors. This is what a save remembers.
    pub fn position_outside(&self, id: PlayerId) -> Option<Vec2> {
        let position = self.players.get(&id)?.position;

        Some(self.outside.get(&id).copied().unwrap_or(position))
    }

    /// What a swing from the player towards `aim` would hit.
    pub fn aimed_at(&self, id: PlayerId, aim: Vec2) -> Option<&Object> {
        let from = self.players.get(&id)?.position;
        let index = gather::target(self.map.objects(), from, aim)?;

        self.map.objects().get(index)
    }

    pub fn drops(&self) -> &[Drop] {
        &self.drops
    }

    pub const fn inventory(&self) -> &Inventory {
        &self.inventory
    }

    pub fn set_inventory(&mut self, inventory: Inventory) {
        self.inventory = inventory;
    }

    /// Lays an item on the ground.
    pub fn drop_item(&mut self, item: String, count: u32, position: Vec2) {
        let drop = Drop {
            id: self.next_drop,
            item,
            count,
            position,
        };

        self.next_drop += 1;
        self.changes.push(Change::Dropped(drop.clone()));
        self.drops.push(drop);
    }

    /// What changed since the last call.
    pub fn take_changes(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.changes)
    }

    /// Takes over a change made to the world this one mirrors.
    pub fn apply(&mut self, change: Change) {
        match change {
            Change::Struck(_) => {}
            Change::Switched(id, frame) => {
                if let Some(object) = self.map.objects_mut().iter_mut().find(|o| o.id == id) {
                    object.frame = frame;
                }
            }
            Change::Removed(id) => self.map.remove(id),
            Change::Dropped(drop) => self.drops.push(drop),
            Change::Taken(id) => self.drops.retain(|drop| drop.id != id),
            Change::Inventory(inventory) => self.inventory = inventory,
            Change::Station(id, job) => {
                if let Some(object) = self.map.object_by_id(id) {
                    object.job = Some(job);
                }
            }
            Change::Storage(id, storage) => {
                if let Some(object) = self.map.object_by_id(id) {
                    object.storage = storage;
                }
            }
        }
    }

    /// Players without an entry in `commands` stand still.
    pub fn step(&mut self, commands: &BTreeMap<PlayerId, Command>) {
        let seconds = self.swing_seconds();
        let speed = self.character.craft_speed();

        for (id, player) in &mut self.players {
            let direction = commands
                .get(id)
                .map_or(Vec2::ZERO, |command| command.direction);
            let before = player.position;

            player.update(direction, TICK, self.map.size());
            player.position = blocked(&self.map, self.body, before, player.position);

            let aim = commands.get(id).and_then(|command| command.swing);

            player.swing_towards(aim, seconds, TICK);
        }

        // Also in a mirror, so that progress is seen; finishing is the owner's.
        for object in self.map.objects_mut() {
            let station = Station::of(&object.name);

            if let Some(job) = object.job.as_mut().filter(|job| job.remaining > 0)
                && let Some(units) = station.and_then(|station| job.units(station))
            {
                job.progress = (job.progress + speed).min(units);
            }
        }
    }

    /// Swings pickaxes and picks items up. Only the world that owns the game does
    /// this; a mirror learns the outcome through [`World::apply`].
    pub fn gather(&mut self, commands: &BTreeMap<PlayerId, Command>) {
        let swings: Vec<(Vec2, Vec2)> = self
            .players
            .iter()
            .filter(|(_, player)| player.swing.started)
            .filter_map(|(id, player)| Some((player.position, commands.get(id)?.swing?)))
            .collect();

        for (from, aim) in swings {
            self.strike(from, aim);
        }

        self.pick_up();
        self.finish_items();
    }

    /// How much of an item the players have, in the inventory and in vaults.
    pub fn stock(&self, item: &str) -> u32 {
        let held = |slots: &[Option<(String, u32)>]| {
            slots
                .iter()
                .flatten()
                .filter(|(held, _)| held == item)
                .map(|&(_, count)| count)
                .sum::<u32>()
        };

        self.map
            .objects()
            .iter()
            .map(|object| held(&object.storage))
            .sum::<u32>()
            .saturating_add(held(&self.inventory.slots))
    }

    /// Orders `amount` of an item at a station the player stands by. The ingredients
    /// are taken at once. `false` if that cannot be done, with nothing changed.
    pub fn order(&mut self, player: PlayerId, station: u32, item: &str, amount: u32) -> bool {
        let Some(from) = self.players.get(&player).map(|player| player.position) else {
            return false;
        };
        let Some(object) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == station)
        else {
            return false;
        };
        let Some(recipe) = Station::of(&object.name).and_then(|kind| kind.recipe(item)) else {
            return false;
        };
        let Some(job) = &object.job else {
            return false;
        };
        // A station makes one kind of thing at a time.
        let busy = job.remaining > 0 && job.item != item;
        let affordable = recipe.ingredients.iter().all(|&(ingredient, each)| {
            each.checked_mul(amount)
                .is_some_and(|needed| self.stock(ingredient) >= needed)
        });

        if amount == 0 || busy || !affordable || object.area().distance(from) > REACH {
            return false;
        }

        for &(ingredient, each) in recipe.ingredients {
            self.take(ingredient, each * amount);
        }

        let Some(object) = self.map.object_by_id(station) else {
            return false;
        };
        let Some(job) = &mut object.job else {
            return false;
        };

        if job.remaining == 0 {
            job.progress = 0.0;
        }

        job.item = recipe.item.to_owned();
        job.last = recipe.item.to_owned();
        job.remaining = job.remaining.saturating_add(amount);

        let change = Change::Station(station, job.clone());

        self.changes.push(change);
        self.changes.push(Change::Inventory(self.inventory.clone()));

        true
    }

    /// Takes from the inventory first, then from vaults.
    fn take(&mut self, item: &str, mut needed: u32) {
        take_from(&mut self.inventory.slots, item, &mut needed);

        for object in self.map.objects_mut() {
            if needed == 0 {
                break;
            }

            if take_from(&mut object.storage, item, &mut needed) {
                self.changes
                    .push(Change::Storage(object.id, object.storage.clone()));
            }
        }
    }

    /// Puts items where the game does: into a vault that already holds them, else
    /// into the inventory. `false` if there is no room.
    fn stow(&mut self, item: &str, count: u32) -> bool {
        for object in self.map.objects_mut() {
            let Some((_, held)) = object
                .storage
                .iter_mut()
                .flatten()
                .find(|(held, _)| held == item)
            else {
                continue;
            };

            *held = held.saturating_add(count);
            self.changes
                .push(Change::Storage(object.id, object.storage.clone()));

            return true;
        }

        let added = self.inventory.add(item, count);

        if added {
            self.changes.push(Change::Inventory(self.inventory.clone()));
        }

        added
    }

    fn finish_items(&mut self) {
        let mut finished = Vec::new();

        for object in self.map.objects_mut() {
            let station = Station::of(&object.name);
            let Some(job) = &mut object.job else {
                continue;
            };
            let Some(recipe) = station.and_then(|station| station.recipe(&job.item)) else {
                continue;
            };

            if job.remaining == 0 || job.progress < recipe.units() {
                continue;
            }

            finished.push((job.item.clone(), recipe.output, object.position));
            job.remaining -= 1;
            job.progress = 0.0;

            if job.remaining == 0 {
                NOTHING.clone_into(&mut job.item);
            }

            self.changes.push(Change::Station(object.id, job.clone()));
        }

        for (item, mut count, position) in finished {
            if self.character.has(skill::DOUBLE_CRAFT) && self.rng.percent(10) {
                count *= 2;
            }

            if !self.stow(&item, count) {
                self.drop_item(item, count, position);
            }
        }
    }

    fn strike(&mut self, from: Vec2, aim: Vec2) {
        let Some(index) = gather::target(self.map.objects(), from, aim)
            .filter(|&index| gather::breakable(&self.map.objects()[index]))
        else {
            return;
        };
        let force = damage(self.tool(), &self.character);
        let object = self.map.object_mut(index);

        // Plants come up with one swing.
        object.health -= if object.kind == Kind::Plant {
            object.health
        } else {
            force
        };

        if object.health > 0.0 {
            self.changes.push(Change::Struck(object.id));

            return;
        }

        let (id, position) = (object.id, object.position);
        let loot = loot::resource(&object.name, object.frame, &self.character, &mut self.rng);

        for (item, count) in loot {
            self.drop_item(item.to_owned(), count, position);
        }

        self.map.remove(id);
        self.changes.push(Change::Removed(id));
    }

    fn pick_up(&mut self) {
        let near: Vec<Drop> = self
            .drops
            .iter()
            .filter(|drop| {
                self.players
                    .values()
                    .any(|player| player.position.distance(drop.position) <= PICKUP_RADIUS)
            })
            .cloned()
            .collect();

        for drop in near {
            // Without room it stays on the ground.
            if self.stow(&drop.item, drop.count) {
                self.drops.retain(|other| other.id != drop.id);
                self.changes.push(Change::Taken(drop.id));
            }
        }
    }
}

/// Removes up to `needed` of an item from `slots`, counting `needed` down. Emptied
/// slots are cleared. Says whether anything was taken.
fn take_from(slots: &mut [Option<(String, u32)>], item: &str, needed: &mut u32) -> bool {
    let mut taken = false;

    for slot in slots {
        if *needed == 0 {
            break;
        }

        let Some((held, count)) = slot else {
            continue;
        };

        if held != item || *count == 0 {
            continue;
        }

        let part = (*count).min(*needed);

        *count -= part;
        *needed -= part;
        taken = true;

        if *count == 0 {
            *slot = None;
        }
    }

    taken
}

/// Where a move ends: water and solid objects stop it, but a player slides along
/// them. One who already stands on water may leave in any direction.
fn blocked(map: &Map, body: Area, from: Vec2, to: Vec2) -> Vec2 {
    let free =
        |end: Vec2| (map.walkable(end) || !map.walkable(from)) && !map.obstructed(body, from, end);

    [to, vec2(to.x, from.y), vec2(from.x, to.y)]
        .into_iter()
        .find(|&end| free(end))
        .unwrap_or(from)
}

#[cfg(test)]
mod tests;
