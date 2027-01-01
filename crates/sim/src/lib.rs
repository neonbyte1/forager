//! World state and rules. Advances in fixed ticks from player input; knows nothing
//! about windows, files or the network.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::helpers::{blocked, free, roll_impulse, take_from};
use crate::rng::Rng;

pub use glam::{IVec2, Vec2, vec2};

pub use crate::altar::{ALTAR, BOONS as ALTAR_BOONS};
pub use crate::apply::Orb;
pub use crate::boon::SHRINE;
pub use crate::build::{BUILD_MENU, BuildOffer, Building, FLOOR_KINDS, RAILROAD};
pub use crate::clock::Clock;
pub use crate::combat::{
    Beam, BeamKind, Blast, Blow, Bomb, Enemy, Fighter, FighterState, GAME_OVER_LEAD,
    GAME_OVER_TICKS, Impact, Pose, RodKind, Scene, Shot, ShotKind, Species, Weapon,
};
pub use crate::craft::{Job, NOTHING, Offer, Station, Storage};
pub use crate::creation::is_entity;
pub use crate::dig::{dig_reach, dig_size};
pub use crate::droid::{Droid, tends};
pub use crate::dungeon::{
    BARRIER, CART, DOOR, DUNGEON_RECEPTOR, EMITTER, FAIRY, FIRE_BRAZIER, FROZEN_SMALL, Finds, KEY,
    LANTERN, MIRROR, TURRET, Tint, VINE, WALL, WIRE, ZONE, dress, is_boss_zone,
};
pub use crate::economy::{BANK, MARKET, RESTOCK_TICKS, SLOT_MACHINE, SlotGame};
pub use crate::farming::{SEED_REACH, plant_of};
pub use crate::fences::{FENCE, GATE};
pub use crate::fishing::Bobber;
pub use crate::gather::{COIN, Change, DIG_SPOT, Drop, Inventory, REACH, damage, usable};
pub use crate::gear::{PICKAXE, SHOVEL, Tool, Toolbar};
pub use crate::husbandry::PET;
pub use crate::land::{LandOffer, Layouts};
pub use crate::leniency::Leniency;
pub use crate::locomotive::{Heading, LOCOMOTIVE};
pub use crate::machines::{BALLISTA, DRILL, MINING_ROD, POWER_PLANT, QUARRY, QUARRY_START};
pub use crate::map::{
    Area, Biome, Dirt, Door, Kind, LAND_TILES, LANDS, Layer, MAP_TILES, Map, Object, ROOM_OBJECTS,
    Riddle, Room, TILE, Tile, Upkeep, cell,
};
pub use crate::mask::{ENEMY_SPRITES, Mask, Outline, Shape, Silhouette};
pub use crate::pin::Pin;
pub use crate::player::{Player, Swing};
pub use crate::progress::{POOLS, Progress, SKILL_HIDDEN, SKILL_LEARNED, SKILL_OPEN};
pub use crate::puzzle::{
    BRAZIER, CHEST, CHEST_SMALL, CUBE, EYE, ICE, LANTERN_DOWN, MONOLITH, MUSHROOM, PROGRESS,
    RAINBOW, RECEPTOR, SOCKET, STATUE, offered, shows_state, weather_chest,
};
pub use crate::sleep::BED;
pub use crate::sound::Sfx;
pub use crate::spawn::spawnable;
pub use crate::stats::Character;
pub use crate::story::{
    BOOKCASE, BUNDLE_SLOTS, BundleState, FAIRY_POND, FEATS, Feats, GHOST_SIGHT, HOP_FROG, Line,
    MUSEUM_BUNDLE, Outfit, Person, SIGNPOST_LETTERS, Speech, TRADER, TRIVIA_LAST_ROUND, WARDROBE,
};
pub use crate::vitals::{BUFFS, Vitals, buff};
pub use crate::void::{CHEST_EVERY, LEVEL_TICKS, VOID_CHEST, VOID_PORTAL, VoidView};
pub use crate::weather::{
    Bolt, DUST, RAIN, SMOKE, SNOW, Sky, Spell, WEATHERS, region as weather_region,
};

mod altar;
mod apply;
mod boon;
mod build;
mod clock;
mod combat;
mod consume;
mod craft;
mod creation;
mod dig;
mod droid;
mod drops;
mod dungeon;
mod economy;
mod farming;
mod fences;
mod fishing;
mod gather;
mod gear;
mod helpers;
mod husbandry;
mod items;
mod land;
mod leniency;
mod locomotive;
mod loot;
mod machines;
mod map;
mod mask;
mod mirror;
mod natural;
mod pin;
mod player;
mod procs;
mod progress;
mod puzzle;
pub mod registry;
mod rng;
mod saving;
mod sleep;
mod sound;
mod spawn;
mod stats;
mod story;
mod strike;
mod vitals;
mod void;
mod weather;

/// Seconds simulated by one [`World::step`].
pub const TICK: f32 = 1.0 / TICKS_PER_SECOND;
const TICKS_PER_SECOND: f32 = 60.0;
/// Energy a swing at something takes.
const SWING_ENERGY: f32 = 0.35;
/// Seconds between two things put down from the hand.
const PLACE_SECONDS: f32 = 15.0 / TICKS_PER_SECOND;
/// An ice rod is swung half as often as anything else.
const ICE_SWING: f32 = 2.0;
/// How far the upward part of a roll's speed strays from what its way gives.
const ROLL_JITTER: (f32, f32) = (0.85, 1.15);
/// A thunder rod at work halves the speed of a player.
const SHINING_PACE: f32 = 0.5;
/// What the dexterous boon multiplies walking speed and divides swing times by.
const DEXTEROUS_SPEED: f32 = 1.9;
const DEXTEROUS_SWING: f32 = 1.8;
/// How near a structure's side a player has to stand to use it, besides half of
/// it.
const STRUCTURE_REACH: f32 = 8.0;
/// How much faster walking is on a paved floor.
const PAVED_SPEED: f32 = 1.15;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlayerId(u32);

impl PlayerId {
    /// The player a message names.
    pub const fn from_number(number: u32) -> Self {
        Self(number)
    }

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
    /// Where the mouse points; `None` for somebody who plays by keys.
    pub pointer: Option<Vec2>,
}

pub struct World {
    /// Whether a lone player has a menu open, which keeps boars from charging.
    menu_open: bool,
    map: Map,
    /// The space a player takes up, relative to their position.
    body: Area,
    /// The middle of a player's sprite, relative to their position; reach is
    /// measured from it.
    middle: Vec2,
    /// The space a drop takes up, relative to its position.
    drop_box: Area,
    drops: Vec<Drop>,
    inventory: Inventory,
    changes: Vec<Change>,
    /// Waiting to be heard.
    sounds: Vec<Sfx>,
    /// What the players wear and wield, by category.
    gear: Vec<(String, String)>,
    character: Character,
    toolbar: Toolbar,
    /// What a locked hotbar holds.
    locked_bar: Option<Vec<String>>,
    pin: Option<Pin>,
    /// Ticks left before each new drop has landed.
    settling: BTreeMap<u32, u16>,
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
    /// The shapes of the pictures enemies are shown with, by sprite.
    silhouettes: BTreeMap<String, Arc<Silhouette>>,
    /// The id the next spawned object gets; ids are never reused.
    next_object: u32,
    arena: combat::Arena,
    slime_ritual: bool,
    leniency: Leniency,
    save_wanted: bool,
    progress: Progress,
    layouts: Layouts,
    /// What is kept about each structure, by its object's id.
    buildings: BTreeMap<u32, Building>,
    /// Plants that grow, with how far they are to their next picture.
    sprouts: BTreeMap<u32, u16>,
    /// How many pictures each object's sprite has.
    frames: BTreeMap<String, u8>,
    wilds: natural::Wilds,
    /// Health left of struck bridges, and ticks until it comes back.
    bridge_harm: BTreeMap<(i32, i32), (f32, u16)>,
    /// Ticks until each struck giant beet starts growing back.
    wounded_beets: BTreeMap<u32, u16>,
    /// Structures whose scaling changed, and items unlocked, since the world was
    /// made.
    rescaled: BTreeSet<u8>,
    unlocked_items: BTreeSet<u16>,
    /// What animals, critters and the pet are about.
    minds: BTreeMap<u32, husbandry::Mind>,
    /// Ticks the dirt of each cell still lasts.
    dirt_timers: BTreeMap<(i32, i32), u16>,
    /// Ticks until each sprinkler waters again.
    sprinklers: BTreeMap<u32, u16>,
    /// What each rod and drill is about.
    works: BTreeMap<u32, machines::Work>,
    drives: BTreeMap<PlayerId, locomotive::Drive>,
    /// Ticks until the markets restock.
    market_restock: f64,
    /// Coins banks ever made.
    bank_coins: u64,
    /// Which animal the pet is; zero for none.
    pet_type: u8,
    story: story::Story,

    /// Ticks each structure a thunder rod shone on still works the harder.
    charged: BTreeMap<u32, u8>,
    /// Where the players are to go once the world was saved.
    travel: Option<void::Travel>,
    /// The overworld, while the players are in the Void.
    expedition: Option<Box<void::Expedition>>,
    sky: weather::Sky,
    /// The weather's own chance, so that it does not shift everything else's.
    sky_rng: Rng,
}

impl World {
    /// `IsMenuOpen`, for a player who is alone.
    pub fn set_menu_open(&mut self, open: bool) {
        self.menu_open = open;
    }

    pub fn new(map: Map) -> Self {
        let next_object = map
            .objects()
            .iter()
            .map(|object| object.id)
            .filter(|&id| id < ROOM_OBJECTS)
            .max()
            .map_or(0, |last| last + 1);

        let mut world = Self {
            menu_open: false,
            arena: combat::Arena::default(),
            slime_ritual: false,
            leniency: Leniency::default(),
            save_wanted: false,
            progress: Progress::default(),
            layouts: Layouts::default(),
            buildings: BTreeMap::new(),
            sprouts: BTreeMap::new(),
            frames: BTreeMap::new(),
            wilds: natural::Wilds::default(),
            bridge_harm: BTreeMap::new(),
            wounded_beets: BTreeMap::new(),
            rescaled: BTreeSet::new(),
            unlocked_items: BTreeSet::new(),
            minds: BTreeMap::new(),
            dirt_timers: BTreeMap::new(),
            sprinklers: BTreeMap::new(),
            works: BTreeMap::new(),
            drives: BTreeMap::new(),
            market_restock: economy::RESTOCK_TICKS,
            bank_coins: 0,
            pet_type: 0,
            story: story::Story::default(),
            charged: BTreeMap::new(),
            travel: None,
            expedition: None,
            sky: weather::Sky::default(),
            sky_rng: Rng::new(0),
            next_object,
            vitals: Vitals::default(),
            droids: Vec::new(),
            assigned: 0,
            prototypes: BTreeMap::new(),
            silhouettes: BTreeMap::new(),
            map,
            body: Area {
                min: Vec2::ZERO,
                max: Vec2::ZERO,
            },
            middle: Vec2::ZERO,
            drop_box: Area::default(),
            drops: Vec::new(),
            inventory: Inventory {
                slots: Vec::new(),
                coins: 0.0,
            },
            changes: Vec::new(),
            sounds: Vec::new(),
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
            locked_bar: None,
            pin: None,
            settling: BTreeMap::new(),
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
        world.fresh_weather();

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
        self.stop_listening(id);
        self.step_off(id);
        self.forget_games(id);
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

    /// The shapes of [`ENEMY_SPRITES`].
    pub fn set_enemy_silhouettes(&mut self, silhouettes: Vec<(String, Silhouette)>) {
        self.silhouettes = silhouettes
            .into_iter()
            .map(|(sprite, silhouette)| (sprite, Arc::new(silhouette)))
            .collect();

        let mut enemies = std::mem::take(&mut self.arena.scene.enemies);

        for enemy in &mut enemies {
            self.reshape(enemy);
        }

        self.arena.scene.enemies = enemies;
    }

    /// Where the middle of a player's sprite is, relative to their position.
    pub const fn set_middle(&mut self, middle: Vec2) {
        self.middle = middle;
    }

    pub const fn set_drop_box(&mut self, drop_box: Area) {
        self.drop_box = drop_box;
    }

    /// Whether a player stands near enough to use a structure.
    pub(crate) fn within_reach(&self, player: PlayerId, object: &Object) -> bool {
        let size = registry::structure_of_object(&object.name).map_or(1, |found| found.size);

        self.players.get(&player).is_some_and(|player| {
            object.area().gap(self.body.at(player.position))
                <= STRUCTURE_REACH * (1.0 + f32::from(size))
        })
    }

    /// Whether the item with this number is worn.
    pub fn owns_item(&self, number: u16) -> bool {
        registry::item_number(number)
            .is_some_and(|item| self.gear().any(|(_, held)| held == item.key))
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
        self.sky_rng = Rng::new(!seed);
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

    /// How somebody standing at `position` walks.
    fn walking_pace(&self, position: Vec2) -> player::Pace {
        let buffed = if self.has_buff(buff::DEXTEROUS) {
            DEXTEROUS_SPEED
        } else {
            1.0
        };
        let paved = if self.outdoors(position) && self.map.paved(position) {
            PAVED_SPEED
        } else {
            1.0
        };

        player::Pace {
            max_speed: self.character.max_speed * buffed * paved,
            acceleration: self.character.acceleration * buffed,
            friction: self.character.friction * buffed,
        }
    }

    /// Uses what the player stands at: goes through a door or presses a switch. `false` if there is nothing of the kind in reach.
    pub fn use_object(&mut self, id: PlayerId, object: u32) -> bool {
        let Some(player) = self.players.get(&id) else {
            return false;
        };
        let from = player.position;

        if self.is_asleep(id) {
            return false;
        }

        if self.is_driving(id) {
            return self.step_off(id);
        }

        if self.use_story(id, object) {
            return true;
        }

        if self.map.objects().iter().any(|found| {
            found.id == object && found.name == VOID_CHEST && found.area().distance(from) <= REACH
        }) {
            return self.open_void_chest(object);
        }

        let Some(found) = self.map.objects().iter().find(|found| {
            found.id == object
                && if found.door.is_some() && !self.at_entrance(id, found) {
                    false
                } else if found.structure.is_some() {
                    self.within_reach(id, found)
                } else {
                    found.area().distance(from) <= REACH
                }
        }) else {
            return false;
        };

        // Nothing under ice can be used.
        if found.riddle.frozen > 0 {
            return false;
        }

        if World::handles(found) {
            let target = found.id;

            return self.operate(id, target);
        }

        if found.name == sleep::BED {
            let bed = found.clone();

            return self.lie_down(id, &bed);
        }

        if found.name == VOID_PORTAL {
            self.enter_portal();

            return true;
        }

        if found.name == altar::ALTAR {
            let altar = found.clone();

            return self.open_altar(&altar);
        }

        if found.name == altar::SLIME_PORTAL {
            return self.feed_portal();
        }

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

                let (entry, area, dungeon) = (room.entry, room.area, !room.zones.is_empty());

                if dungeon {
                    self.start_unscarred();
                }

                self.reset_room(area);
                self.enter_room(area);

                entry
            }
            Some(Door::Out) => {
                let Some(outside) = self.outside.remove(&id) else {
                    return false;
                };

                // Leaving a building, the game keeps what was done in it.
                self.request_save();

                outside
            }
            None => return false,
        };

        self.place(id, to);
        self.sound(Sfx::UseStructure);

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
        let index = gather::target(self.map.objects(), from + self.middle, aim)?;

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

    /// What changed since the last call.
    pub fn take_changes(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.changes)
    }

    /// Players without an entry in `commands` stand still.
    pub fn step(&mut self, commands: &BTreeMap<PlayerId, Command>) {
        let seconds = self.swing_seconds();
        // Items are used once per press, and only when that does something.
        let usable: Vec<PlayerId> = self
            .players
            .iter()
            .filter(|(id, player)| {
                !player.pressing
                    && match self.tool_for(player.position, player.selected) {
                        Tool::Bomb | Tool::Apply | Tool::Fishing => true,
                        Tool::Use => self
                            .held_item(player.position, player.selected)
                            .is_some_and(|item| self.can_consume(**id, item)),
                        _ => false,
                    }
            })
            .map(|(&id, _)| id)
            .collect();
        let steps: Vec<(PlayerId, player::Pace, bool)> = self
            .players
            .iter()
            .map(|(&id, player)| {
                (
                    id,
                    self.walking_pace(player.position),
                    !self.outdoors(player.position),
                )
            })
            .collect();
        let size = self.map.size();

        for (id, pace, indoors) in steps {
            if let Some(command) = commands.get(&id) {
                self.steer_train(id, command.direction);
            }

            let Some(player) = self.players.get_mut(&id) else {
                continue;
            };
            let held = player.fighter.frozen > 0
                || player.fighter.dead > 0
                || player.fighter.riding
                || player.fighter.sleep.is_some();
            let command = commands.get(&id).filter(|_| !held);
            let direction = command.map_or(Vec2::ZERO, |command| command.direction);

            player.fighter.roll_rest = player.fighter.roll_rest.saturating_sub(1);

            if held {
                player.velocity = Vec2::ZERO;
                player.walking = false;
                player.fighter.rolling = false;
            } else {
                player.accelerate(direction, pace);

                if std::mem::take(&mut player.fighter.rolling) {
                    let jitter = self.rng.between(ROLL_JITTER.0, ROLL_JITTER.1);

                    player.velocity =
                        roll_impulse(player, self.character.max_speed * combat::ROLL_SPEED);
                    player.velocity.y *= jitter;
                }

                // A drawn bow slows by half its count, which at its very start is
                // faster.
                if player.fighter.draw > 0 {
                    player.velocity /= f32::from(player.fighter.draw) * 0.5;
                }

                if player.fighter.shining {
                    player.velocity *= SHINING_PACE;
                }

                let (map, body) = (&self.map, self.body);

                player.travel(|from, to| free(map, body, from, to));
                player.position = player.position.clamp(Vec2::ZERO, size);
            }

            let aim = command.and_then(|command| command.swing);

            player.pressing = aim.is_some();

            let tool = gear::tool_in_hand(
                (&self.toolbar, &self.gear, &self.inventory),
                gear::Surroundings {
                    indoors,
                    void: self.map.is_void(),
                    locked: self.locked_bar.as_deref(),
                },
                player.selected,
                &self.character,
            );
            let aim = aim.filter(|_| match tool {
                Tool::Use | Tool::Bomb | Tool::Apply | Tool::Fishing => usable.contains(&id),
                Tool::Hammer | Tool::Place => true,
                // Bows and the thunder rod follow the button itself.
                Tool::Other | Tool::Bow(_) => false,
                Tool::Rod(kind, _) => kind.swings() && player.fighter.charged(kind),
                Tool::Pickaxe | Tool::Shovel(_) | Tool::Sword(_) | Tool::Obliterator => true,
            });
            let seconds = match tool {
                Tool::Place | Tool::Apply => PLACE_SECONDS,
                Tool::Rod(RodKind::Ice, _) => seconds * ICE_SWING,
                _ => seconds,
            };

            player.swing_towards(aim, seconds, TICK);
        }

        // Also in a mirror, so that progress is seen.
        self.clock.tick();

        if self.in_void() {
            self.clock.hold_night();
        }

        self.run_timers();
    }

    /// Uses tools and picks items up. Only the world that owns the game does this; a
    /// mirror learns the outcome through [`World::apply`].
    pub fn gather(&mut self, commands: &BTreeMap<PlayerId, Command>) {
        self.forget_impacts();

        let swings: Vec<(PlayerId, Vec2, Command, u8)> = self
            .players
            .iter()
            .filter(|(_, player)| player.swing.started)
            .filter_map(|(&id, player)| {
                Some((id, player.position, *commands.get(&id)?, player.selected))
            })
            .collect();

        for (id, from, command, selected) in swings {
            let Some(aim) = command.swing else {
                continue;
            };

            self.sound_swing(from, selected);

            match self.tool_for(from, selected) {
                Tool::Pickaxe => self.strike(id, from, aim),
                Tool::Shovel(tier) => {
                    self.dig(id, from + self.middle, aim, tier, command.pointer.is_some());
                }
                Tool::Obliterator if self.unfill(id, from, aim) => {}
                tool @ (Tool::Sword(_) | Tool::Obliterator) => self.slash(id, from, aim, tool),
                Tool::Bomb => {
                    let atomic = self
                        .held_item(from, selected)
                        .filter(|&item| item == registry::key(registry::id::ATOMIC_BOMB))
                        .map(str::to_owned);

                    match atomic {
                        Some(item) => self.drop_atomic(id, &item),
                        None => self.drop_bomb(id),
                    }
                }
                Tool::Apply => {
                    if let Some(item) = self.held_item(from, selected).map(str::to_owned) {
                        self.apply_item(id, from, aim, &item);
                    }
                }
                Tool::Fishing => self.fish(id),
                Tool::Hammer => self.hammer(id, from, aim),
                Tool::Place => {
                    if let Some(item) = self.held_item(from, selected).map(str::to_owned) {
                        self.place_held(id, from, aim, &item);
                    }
                }
                Tool::Use => {
                    if let Some(item) = self.held_item(from, selected).map(str::to_owned) {
                        self.consume(id, &item);
                    }
                }
                Tool::Rod(kind, upgraded) => self.cast(id, from, aim, kind, upgraded),
                Tool::Bow(_) | Tool::Other => {}
            }
        }

        self.sound_movement(commands);
        self.ticks = self.ticks.wrapping_add(1);

        if self.ticks.is_multiple_of(craft::WORK_PERIOD) {
            self.work_stations();
        }

        self.tend_sleepers();
        self.land_drops();
        self.pick_up(commands);
        self.work_droids();
        self.fight(commands);

        // The riddles and dungeons of the overworld are left behind with it.
        if !self.in_void() {
            self.run_puzzles();
            self.run_dungeons();
        }

        self.run_void();
        self.run_weather();
        self.live();
        self.charged.retain(|_, left| {
            *left = left.saturating_sub(1);

            *left > 0
        });
        self.grow_plants();
        self.tend_structures();
        self.regrow_beets();
        self.tend_creatures();
        self.tend_fields();
        self.run_bobbers();
        self.run_traps();
        self.run_markets();
        self.run_banks();
        self.spin_reels();
        self.run_machines();
        self.run_atomic();
        self.run_trains();
        self.tell_story();
    }
}

impl World {
    /// Ends what a player who leaves had going.
    fn forget_games(&mut self, id: PlayerId) {
        self.arena.scene.slot_games.retain(|game| game.player != id);
        self.arena.scene.bobbers.retain(|line| line.owner != id);
    }
}

#[cfg(test)]
mod tests;
