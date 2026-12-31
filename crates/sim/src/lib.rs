//! World state and rules. Advances in fixed ticks from player input; knows nothing
//! about windows, files or the network.

use std::collections::BTreeMap;

pub use glam::{Vec2, vec2};

pub use crate::gather::{
    AIM_SLACK, COIN, Change, DAMAGE, Drop, Inventory, PICKUP_RADIUS, REACH, SWING_SECONDS, yield_of,
};
pub use crate::map::{Area, Biome, Kind, LAND_TILES, LANDS, MAP_TILES, Map, Object, TILE, Tile};
pub use crate::player::{Player, SPEED};

mod gather;
mod map;
mod player;

/// Seconds simulated by one [`World::step`].
pub const TICK: f32 = 1.0 / TICKS_PER_SECOND;
const TICKS_PER_SECOND: f32 = 60.0;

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
    /// Seconds until each player can swing again.
    cooldowns: BTreeMap<PlayerId, f32>,
    next_drop: u32,
    players: BTreeMap<PlayerId, Player>,
    next_id: u32,
}

impl World {
    pub const fn new(map: Map) -> Self {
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
            cooldowns: BTreeMap::new(),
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
        self.cooldowns.remove(&id);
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
            Change::Removed(id) => self.map.remove(id),
            Change::Dropped(drop) => self.drops.push(drop),
            Change::Taken(id) => self.drops.retain(|drop| drop.id != id),
            Change::Inventory(inventory) => self.inventory = inventory,
        }
    }

    /// Players without an entry in `commands` stand still.
    pub fn step(&mut self, commands: &BTreeMap<PlayerId, Command>) {
        for (id, player) in &mut self.players {
            let direction = commands
                .get(id)
                .map_or(Vec2::ZERO, |command| command.direction);
            let before = player.position;

            player.update(direction, TICK, self.map.size());
            player.position = blocked(&self.map, self.body, before, player.position);
        }
    }

    /// Swings pickaxes and picks items up. Only the world that owns the game does
    /// this; a mirror learns the outcome through [`World::apply`].
    pub fn gather(&mut self, commands: &BTreeMap<PlayerId, Command>) {
        for cooldown in self.cooldowns.values_mut() {
            *cooldown -= TICK;
        }

        let swings: Vec<(PlayerId, Vec2, Vec2)> = self
            .players
            .iter()
            .filter_map(|(&id, player)| Some((id, player.position, commands.get(&id)?.swing?)))
            .filter(|(id, ..)| self.cooldowns.get(id).is_none_or(|&left| left <= 0.0))
            .collect();

        for (id, from, aim) in swings {
            self.cooldowns.insert(id, SWING_SECONDS);
            self.strike(from, aim);
        }

        self.pick_up();
    }

    fn strike(&mut self, from: Vec2, aim: Vec2) {
        let Some(index) = gather::target(self.map.objects(), from, aim) else {
            return;
        };
        let object = self.map.object_mut(index);

        // Plants come up with one swing.
        object.health -= if object.kind == Kind::Plant {
            object.health
        } else {
            DAMAGE
        };

        if object.health > 0.0 {
            self.changes.push(Change::Struck(object.id));

            return;
        }

        let (id, position) = (object.id, object.position);

        if let Some((item, count)) = yield_of(&object.name) {
            self.drop_item(item.to_owned(), count, position);
        }

        self.map.remove(id);
        self.changes.push(Change::Removed(id));
    }

    fn pick_up(&mut self) {
        let mut taken = false;

        self.drops.retain(|drop| {
            let near = self
                .players
                .values()
                .any(|player| player.position.distance(drop.position) <= PICKUP_RADIUS);

            // Without room it stays on the ground.
            if near && self.inventory.add(&drop.item, drop.count) {
                self.changes.push(Change::Taken(drop.id));
                taken = true;

                false
            } else {
                true
            }
        });

        if taken {
            self.changes.push(Change::Inventory(self.inventory.clone()));
        }
    }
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
