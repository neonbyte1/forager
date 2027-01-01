//! World state and rules. Advances in fixed ticks from player input; knows nothing
//! about windows, files or the network.

use std::collections::BTreeMap;

use crate::rng::Rng;

pub use glam::{Vec2, vec2};

pub use crate::boon::SHRINE;
pub use crate::clock::Clock;
pub use crate::combat::{
    Ally, Beam, BeamKind, Blast, Blow, Bomb, Enemy, Fighter, FighterState, Impact, Pose, RodKind,
    Scene, Shot, ShotKind, Species, Weapon,
};
pub use crate::craft::{Job, NOTHING, Offer, Station, Storage};
pub use crate::dig::{dig_reach, dig_size};
pub use crate::droid::{Droid, tends};
pub use crate::dungeon::{
    BARRIER, CART, DOOR, DUNGEON_RECEPTOR, EMITTER, FAIRY, FIRE_BRAZIER, FROZEN_SMALL, Finds, KEY,
    LANTERN, MIRROR, TURRET, Tint, VINE, WALL, WIRE, ZONE, dress, is_boss_zone,
};
pub use crate::gather::{
    AIM_SLACK, COIN, Change, DIG_SPOT, Drop, Inventory, PICKUP_RADIUS, REACH, damage, usable,
};
pub use crate::gear::{PICKAXE, SHOVEL, Tool, Toolbar};
pub use crate::map::{
    Area, Biome, Dirt, Door, Kind, LAND_TILES, LANDS, Layer, MAP_TILES, Map, Object, ROOM_OBJECTS,
    Riddle, Room, TILE, Tile, Upkeep, cell,
};
pub use crate::mask::{ENEMY_SPRITES, Mask, Outline, Shape, Silhouette};
pub use crate::player::{Player, Swing};
pub use crate::puzzle::{
    BRAZIER, CHEST, CHEST_SMALL, CUBE, EYE, ICE, LANTERN_DOWN, MONOLITH, MUSHROOM, PROGRESS,
    RAINBOW, RECEPTOR, SOCKET, STATUE, offered, shows_state,
};
pub use crate::spawn::SPAWNABLE;
pub use crate::stats::Character;
pub use crate::vitals::{BUFFS, Vitals, buff};

mod boon;
mod clock;
mod combat;
mod consume;
mod craft;
mod dig;
mod droid;
mod dungeon;
mod gather;
mod gear;
mod items;
mod loot;
mod map;
mod mask;
mod player;
mod procs;
mod puzzle;
pub mod registry;
mod rng;
mod spawn;
mod stats;
mod vitals;

/// Seconds simulated by one [`World::step`].
pub const TICK: f32 = 1.0 / TICKS_PER_SECOND;
const TICKS_PER_SECOND: f32 = 60.0;
/// Energy a swing at something takes.
const SWING_ENERGY: f32 = 0.35;
/// What the dexterous boon multiplies walking speed and divides swing times by.
const DEXTEROUS_SPEED: f32 = 1.9;
const DEXTEROUS_SWING: f32 = 1.8;
/// Experience of a plant's level obelisk and of the mining and lumberjacking ones.
const OBELISK_EXPERIENCE: f32 = 1.5;
const PLANT_SKILL_EXPERIENCE: f32 = 1.25;
/// How near a structure's side a player has to stand to use it, besides half of
/// it.
const STRUCTURE_REACH: f32 = 8.0;
/// Ticks before something that comes by itself is gathered.
const COLLECT_DELAY: u16 = 30;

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
    toolbar: Toolbar,
    /// Ticks left before each drop that comes by itself is gathered.
    collecting: BTreeMap<u32, u16>,
    /// What a locked hotbar holds.
    locked_bar: Option<Vec<String>>,
    /// Ticks the owner has run, which paces the stations.
    ticks: u32,
    rng: Rng,
    riddles: puzzle::Riddles,
    dungeon: dungeon::Dungeons,
    clock: Clock,
    /// Where each player indoors came in from.
    outside: BTreeMap<PlayerId, Vec2>,
    next_drop: u32,
    players: BTreeMap<PlayerId, Player>,
    next_id: u32,
    vitals: Vitals,
    droids: Vec<Droid>,
    /// Droids that tend a structure, here or elsewhere.
    assigned: u16,
    /// An example of each kind of object that can be spawned.
    prototypes: BTreeMap<String, Object>,
    /// The id the next spawned object gets; ids are never reused.
    next_object: u32,
    arena: combat::Arena,
}

impl World {
    pub fn new(map: Map) -> Self {
        let next_object = map
            .objects()
            .iter()
            .map(|object| object.id)
            .filter(|&id| id < ROOM_OBJECTS)
            .max()
            .map_or(0, |last| last + 1);

        let mut world = Self {
            arena: combat::Arena::default(),
            next_object,
            vitals: Vitals::default(),
            droids: Vec::new(),
            assigned: 0,
            prototypes: BTreeMap::new(),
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
            gear: gear::STARTING_GEAR
                .iter()
                .filter_map(|&number| {
                    let item = registry::item_number(number)?;
                    let category = registry::category_of_item(item)?;

                    Some((category.key.to_owned(), item.key.to_owned()))
                })
                .collect(),
            character: Character::default(),
            toolbar: Toolbar::default(),
            collecting: BTreeMap::new(),
            locked_bar: None,
            ticks: 0,
            rng: Rng::new(0),
            riddles: puzzle::Riddles::default(),
            dungeon: dungeon::Dungeons::default(),
            clock: Clock::default(),
            outside: BTreeMap::new(),
            next_drop: 0,
            players: BTreeMap::new(),
            next_id: 0,
        };

        world.muster();

        world
    }

    /// Ids are never reused, so a late message cannot act for somebody else.
    pub fn join(&mut self, position: Vec2) -> PlayerId {
        let id = PlayerId(self.next_id);

        self.next_id += 1;

        let position = position.clamp(Vec2::ZERO, self.map.size());
        let mut player = Player::new(position);

        player.fighter.hp = if self.players.is_empty() {
            self.vitals.hp
        } else {
            self.vitals.max_hp
        };
        self.arena.home.get_or_insert(position);
        self.players.insert(id, player);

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

    /// Whether a player stands near enough to use a structure.
    pub(crate) fn within_reach(&self, player: PlayerId, object: &Object) -> bool {
        let size = registry::structure_of_object(&object.name).map_or(1, |found| found.size);

        self.players.get(&player).is_some_and(|player| {
            object.area().gap(self.body.at(player.position))
                <= STRUCTURE_REACH * (1.0 + f32::from(size))
        })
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
        let seconds = self.character.attack_ticks / TICKS_PER_SECOND;

        if self.has_buff(buff::DEXTEROUS) {
            seconds / DEXTEROUS_SWING
        } else {
            seconds
        }
    }

    /// World pixels walked per tick.
    fn walking_speed(&self) -> f32 {
        if self.has_buff(buff::DEXTEROUS) {
            self.character.max_speed * DEXTEROUS_SPEED
        } else {
            self.character.max_speed
        }
    }

    /// Uses what the player stands at: goes through a door or presses a switch. `false` if there is nothing of the kind in reach.
    pub fn use_object(&mut self, id: PlayerId, object: u32) -> bool {
        let Some(player) = self.players.get(&id) else {
            return false;
        };
        let from = player.position;
        let Some(found) = self.map.objects().iter().find(|found| {
            found.id == object
                && if found.structure.is_some() {
                    self.within_reach(id, found)
                } else {
                    found.area().distance(from) <= REACH
                }
        }) else {
            return false;
        };

        if puzzle::is_switch(&found.name) {
            let switch = found.clone();

            self.press(id, &switch);

            return true;
        }

        if found.name == boon::OBELISK {
            let obelisk = found.clone();

            return self.pray(&obelisk);
        }

        if found.name == boon::SHRINE {
            let shrine = found.clone();

            return self.open_shrine(&shrine);
        }

        let to = match found.door {
            Some(Door::Into(room)) => {
                let Some(room) = self.map.rooms().get(room) else {
                    return false;
                };

                self.outside.insert(id, from);

                let (entry, area) = (room.entry, room.area);

                self.reset_room(area);

                entry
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
        self.lay(item, count, position, false);
    }

    /// As [`World::drop_item`]; with `collect` it comes to the players by itself.
    pub fn lay(&mut self, item: String, count: u32, position: Vec2, collect: bool) {
        let collect = collect || self.has_buff(buff::HOARDER);
        let drop = Drop {
            id: self.next_drop,
            item,
            count,
            position,
            collect,
        };

        if collect {
            self.collecting.insert(drop.id, COLLECT_DELAY);
        }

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
            Change::Bar(gear, locked) => {
                let mut toolbar = self.toolbar().clone();

                toolbar.gear = gear;
                self.set_toolbar(toolbar);
                self.set_locked_bar(locked);
            }
            Change::Struck(_) | Change::Solved(_) => {}
            Change::Flagged(item, flagged) => {
                self.flag_item(&item, flagged);
                // A mirror has nobody to tell.
                self.changes
                    .pop_if(|change| matches!(change, Change::Flagged(..)));
            }
            Change::Reset(room) => self.refill_room(room),
            Change::Moved(id, position) => {
                if let Some(object) = self.map.object_by_id(id) {
                    object.position = position;
                }
            }
            Change::Riddle(id, riddle) => {
                if let Some(object) = self.map.object_by_id(id) {
                    object.riddle = riddle;
                }
            }
            Change::Switched(id, frame) => {
                if let Some(object) = self.map.object_by_id(id) {
                    object.frame = frame;
                    dungeon::reframed(object);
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
            Change::Dug(at, dirt) => self.map.set_dirt(at, dirt),
            Change::Equipped(category, item) => self.wear(&category, &item),
            Change::Spawned(object) => self.take_over(object),
            Change::Upkeep(id, upkeep) => {
                if let Some(object) = self.map.object_by_id(id) {
                    object.upkeep = upkeep;
                }
            }
        }
    }

    /// Players without an entry in `commands` stand still.
    pub fn step(&mut self, commands: &BTreeMap<PlayerId, Command>) {
        let seconds = self.swing_seconds();
        let speed = self.walking_speed();
        // Items are used once per press, and only when that does something.
        let usable: Vec<PlayerId> = self
            .players
            .iter()
            .filter(|(id, player)| {
                !player.pressing
                    && match self.tool_for(player.position, player.selected) {
                        Tool::Bomb => true,
                        Tool::Use => self
                            .held_item(player.position, player.selected)
                            .is_some_and(|item| self.can_consume(**id, item)),
                        _ => false,
                    }
            })
            .map(|(&id, _)| id)
            .collect();

        let indoors: Vec<PlayerId> = self
            .players
            .iter()
            .filter(|(_, player)| !self.outdoors(player.position))
            .map(|(&id, _)| id)
            .collect();

        for (id, player) in &mut self.players {
            let held =
                player.fighter.frozen > 0 || player.fighter.dead > 0 || player.fighter.riding;
            let command = commands.get(id).filter(|_| !held);
            let mut direction = command.map_or(Vec2::ZERO, |command| command.direction);
            let mut pace = speed;
            let before = player.position;

            player.fighter.heading = direction.normalize_or_zero();
            player.fighter.roll_rest = player.fighter.roll_rest.saturating_sub(1);

            if player.fighter.roll > 0 && !held {
                player.fighter.roll -= 1;
                direction = player.fighter.roll_way;
                pace *= combat::ROLL_SPEED;
            }

            player.update(direction, pace, self.map.size());
            player.position = blocked(&self.map, self.body, before, player.position);

            let aim = command.and_then(|command| command.swing);

            player.pressing = aim.is_some();

            let aim = aim.filter(|_| {
                match gear::tool_in_hand(
                    (&self.toolbar, &self.gear, &self.inventory),
                    gear::Surroundings {
                        indoors: indoors.contains(id),
                        locked: self.locked_bar.as_deref(),
                    },
                    player.selected,
                    &self.character,
                ) {
                    Tool::Use | Tool::Bomb => usable.contains(id),
                    // Bows and rods follow the button itself.
                    Tool::Other | Tool::Bow(_) | Tool::Rod(..) => false,
                    Tool::Pickaxe | Tool::Shovel(_) | Tool::Sword(_) | Tool::Obliterator => true,
                }
            });

            player.swing_towards(aim, seconds, TICK);
        }

        // Also in a mirror, so that progress is seen.
        self.clock.tick();

        self.run_timers();
    }

    /// Uses tools and picks items up. Only the world that owns the game does this; a
    /// mirror learns the outcome through [`World::apply`].
    pub fn gather(&mut self, commands: &BTreeMap<PlayerId, Command>) {
        self.forget_impacts();

        let swings: Vec<(PlayerId, Vec2, Vec2, u8)> = self
            .players
            .iter()
            .filter(|(_, player)| player.swing.started)
            .filter_map(|(&id, player)| {
                Some((
                    id,
                    player.position,
                    commands.get(&id)?.swing?,
                    player.selected,
                ))
            })
            .collect();

        for (id, from, aim, selected) in swings {
            match self.tool_for(from, selected) {
                Tool::Pickaxe => self.strike(id, from, aim),
                Tool::Shovel(tier) => self.dig(from, aim, tier),
                tool @ (Tool::Sword(_) | Tool::Obliterator) => self.slash(id, from, aim, tool),
                Tool::Bomb => self.drop_bomb(id),
                Tool::Use => {
                    if let Some(item) = self.held_item(from, selected).map(str::to_owned) {
                        self.consume(id, &item);
                    }
                }
                Tool::Bow(_) | Tool::Rod(..) | Tool::Other => {}
            }
        }

        for ticks in self.collecting.values_mut() {
            *ticks = ticks.saturating_sub(1);
        }

        self.ticks = self.ticks.wrapping_add(1);

        if self.ticks.is_multiple_of(craft::WORK_PERIOD) {
            self.work_stations();
        }

        self.pick_up();
        self.work_droids();
        self.fight(commands);
        self.run_puzzles();
        self.run_dungeons();
        self.live();
    }

    /// How much of an item the players have, in the inventory and in vaults. Coins
    /// are their own count, droids those that were built.
    pub fn stock(&self, item: &str) -> u32 {
        if item == COIN {
            return self.inventory.coins.max(0.0) as u32;
        }

        if item == registry::key(registry::id::DROID) {
            return self.owned_droids();
        }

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

    /// Whether [`World::stow`] would take the item.
    fn has_room(&self, item: &str) -> bool {
        let holds =
            |slot: &Option<(String, u32)>| slot.as_ref().is_some_and(|(held, _)| held == item);

        item == COIN
            || self
                .map
                .objects()
                .iter()
                .any(|object| object.storage.iter().any(holds))
            || self
                .inventory
                .slots
                .iter()
                .any(|slot| slot.is_none() || holds(slot))
    }

    /// Puts items where the game does: into a vault that already holds them, else
    /// into the inventory. `false` if there is no room.
    fn stow(&mut self, item: &str, count: u32) -> bool {
        if item == COIN {
            self.inventory.coins += f64::from(count) * self.coin_multiplier();
            self.changes.push(Change::Inventory(self.inventory.clone()));

            return true;
        }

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

    fn strike(&mut self, id: PlayerId, from: Vec2, aim: Vec2) {
        let force = self.power(damage(self.tool(), &Character::default()));
        let tier = gear::tier(self.tool());

        if self.strike_enemy_with_pickaxe(id, from, aim, tier, force) {
            self.tire_of(id, SWING_ENERGY);

            return;
        }

        let Some(index) = gather::target(self.map.objects(), from, aim)
            .filter(|&index| gather::breakable(&self.map.objects()[index]))
        else {
            if self.puzzle_target(from, aim).is_some() {
                self.tire_of(id, SWING_ENERGY);
                self.report_pickaxe(from, aim);
            }

            return;
        };

        self.tire_of(id, SWING_ENERGY);

        let position = self.map.objects()[index].position;

        self.spit_venom(id, from, (aim - from).normalize_or_zero());
        self.toss_greedy_coin(position);

        if self.damage_object(index, force, true) {
            self.proc_pickaxe(position);
        }
    }

    /// Takes health from an object, breaking it once none is left. `by_player` says
    /// whether a player's tool did it. Says whether it broke.
    fn damage_object(&mut self, index: usize, force: f32, by_player: bool) -> bool {
        let object = self.map.object_mut(index);

        // Plants come up with one swing.
        object.health -= if object.kind == Kind::Plant {
            object.health
        } else {
            force
        };

        if object.health > 0.0 {
            self.changes.push(Change::Struck(object.id));

            return false;
        }

        let multiplier = self.drop_multiplier(self.map.objects()[index].position);
        let lucky = self.has_buff(buff::LUCKY);
        let object = &self.map.objects()[index];
        let (id, position) = (object.id, object.position);
        let experience = self.experience_of(object, by_player);
        let loot = loot::resource(
            &object.name,
            object.frame,
            &self.character,
            loot::Luck { multiplier, lucky },
            &mut self.rng,
        );
        // What nobody's tool broke comes by itself only with automation.
        let collect = !by_player && self.character.has(stats::skill::AUTOMATION);

        for (item, count) in loot {
            self.lay(item.to_owned(), count, position, collect);
        }

        self.map.remove(id);
        self.changes.push(Change::Removed(id));

        if experience > 0.0 {
            self.gain_experience(experience);
        }

        true
    }

    /// What breaking an object teaches, before what raises all experience.
    fn experience_of(&self, object: &Object, by_player: bool) -> f32 {
        let mut experience = object.xp as f32;

        if object.kind == Kind::Plant && self.character.has(stats::skill::HARVEST) {
            experience = (experience * PLANT_SKILL_EXPERIENCE).ceil();
        }

        if !by_player {
            return (experience * 0.5).ceil();
        }

        let obelisk = loot::obelisk_of(&object.name);

        if obelisk.is_some_and(|id| self.has_buff(id)) {
            experience *= OBELISK_EXPERIENCE;
        }

        experience
    }

    fn pick_up(&mut self) {
        let near: Vec<Drop> = self
            .drops
            .iter()
            .filter(|drop| {
                self.collecting.get(&drop.id) == Some(&0)
                    || self
                        .players
                        .values()
                        .any(|player| player.position.distance(drop.position) <= PICKUP_RADIUS)
            })
            .cloned()
            .collect();

        for drop in near {
            // Gear is put on and needs no room; the rest stays where there is none.
            if drop.item == registry::key(registry::id::DROID) {
                for _ in 0..drop.count {
                    self.build_droid(drop.position);
                }
            } else if !self.equip(&drop.item) && !self.stow(&drop.item, drop.count) {
                continue;
            }

            self.drops.retain(|other| other.id != drop.id);
            self.collecting.remove(&drop.id);
            self.changes.push(Change::Taken(drop.id));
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
