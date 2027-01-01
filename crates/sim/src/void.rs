//! The Void of the update: a second zone, made anew for every level, that the
//! players reach through a portal and that no save keeps. Numbers are those of
//! Forager 4.1.9.

use std::collections::BTreeMap;

use glam::{IVec2, Vec2};

use crate::combat::{Arena, Species, route};
use crate::map::{Kind, Map, TILE, cell};
use crate::registry;
use crate::story::feat;
use crate::{PlayerId, Sfx, World, vec2};

pub const VOID_PORTAL: &str = "objVoidPortal";
pub const VOID_CHEST: &str = "objTreasureChestVoid";
/// Ticks each level gives.
pub const LEVEL_TICKS: u32 = 150 * 60;
/// Every so many levels a chest is the prize instead of the next portal.
pub const CHEST_EVERY: u32 = 5;
/// The levels whose reaching is a feat each.
const FEAT_LEVELS: [(u32, u8); 4] = [
    (5, feat::VOID_5),
    (10, feat::VOID_10),
    (20, feat::VOID_20),
    (30, feat::VOID_30),
];
/// What the portal's recipe makes, and what taking a portal up gives back.
const PORTAL_ITEM: u16 = 219;
/// The gear with which any blow takes a portal up.
const OBLITERATOR: u16 = 194;
/// Ticks until a chest that turned up has come down.
const CHEST_FALL_TICKS: u16 = 72;
/// Ticks between two stacks leaving an opened chest, and its last fading.
const CHEST_STEP_TICKS: u16 = 15;
const CHEST_FADE_TICKS: u16 = 20;
/// Ticks its eight pictures take, at 15 a second, before anything leaves it.
const CHEST_OPENING_TICKS: u16 = 32;
/// What an opened chest gives for each level, and how much.
const CHEST_STACKS: [(u16, u32); 5] = [(312, 5), (311, 3), (313, 1), (216, 2), (212, 10)];
/// How far from the chest each stack is thrown.
const CHEST_THROW: f32 = 18.0;
/// Nothing natural is left this near a portal that turns up.
const PORTAL_CLEARING: f32 = 24.0;
/// The view the original has around its player, which the prize turns up in.
const VIEW_HALF: Vec2 = Vec2::new(156.0, 88.0);
const PRIZE_MARGIN: f32 = 32.0;
const PRIZE_DISTANCE: f32 = 96.0;
const PRIZE_EDGE: f32 = 48.0;
const PRIZE_TRIES: usize = 60;
const NEAR_TICKS: f32 = 8.0;
/// Items that are not held while in the Void.
pub(crate) const BARRED_ITEM: u16 = PORTAL_ITEM;

mod generate;

/// What everybody sees of a run, and the world's owner keeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoidView {
    pub level: u32,
    /// Ticks left of the level.
    pub left: u32,
    /// Where the prize of a cleared level is.
    pub prize: Option<Vec2>,
    /// The run is over and only waits to be left.
    pub over: bool,
}

/// Where the players are going once the owner of the world has saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Travel {
    Down,
    Home,
}

/// A chest that turned up.
struct Chest {
    id: u32,
    /// Ticks until it has landed.
    falling: u16,
    /// Ticks since it was opened.
    opened: Option<u16>,
}

/// What the world keeps while the players are away.
pub(crate) struct Expedition {
    home: Zone,
    chest: Option<Chest>,
    /// Where each player stood, and came in from if indoors, before going down.
    stood: BTreeMap<PlayerId, (Vec2, Option<Vec2>)>,
}

/// Everything that belongs to a zone rather than to the players.
struct Zone {
    map: Map,
    arena: Arena,
    drops: Vec<crate::Drop>,
    settling: BTreeMap<u32, u16>,
    sprouts: BTreeMap<u32, u16>,
    buildings: BTreeMap<u32, crate::Building>,
    minds: BTreeMap<u32, crate::husbandry::Mind>,
    dirt_timers: BTreeMap<(i32, i32), u16>,
    sprinklers: BTreeMap<u32, u16>,
    works: BTreeMap<u32, crate::machines::Work>,
    wilds: crate::natural::Wilds,
    bridge_harm: BTreeMap<(i32, i32), (f32, u16)>,
    drives: BTreeMap<PlayerId, crate::locomotive::Drive>,
    dungeon: crate::dungeon::Dungeons,
    charged: BTreeMap<u32, u8>,
}

impl World {
    pub const fn in_void(&self) -> bool {
        self.map.is_void()
    }

    pub const fn void_view(&self) -> Option<VoidView> {
        self.arena.scene.void
    }

    /// Whether the owner of the world is to save and then call [`World::travel`].
    pub const fn travel_pending(&self) -> bool {
        self.travel.is_some()
    }

    /// Goes where a portal or the end of a run sent the players.
    pub fn travel(&mut self) {
        match self.travel.take() {
            Some(Travel::Down) => self.descend(),
            Some(Travel::Home) => self.come_home(),
            None => {}
        }
    }

    /// A portal was used.
    pub(crate) fn enter_portal(&mut self) {
        if self.travel.is_none() && self.arena.scene.void.is_none_or(|run| !run.over) {
            self.travel = Some(Travel::Down);
            self.sound(Sfx::VoidPortalClose);
            self.request_save();
        }
    }

    /// Anybody can leave the screen of a run that is over.
    pub fn leave_void(&mut self) {
        if self.arena.scene.void.is_some_and(|run| run.over) {
            self.travel = Some(Travel::Home);
            self.request_save();
        }
    }

    /// With the obliterator, a blow takes a portal of the overworld up again.
    pub(crate) fn take_portal_up(&mut self, object: u32, position: Vec2) {
        let owned = self
            .gear()
            .any(|(_, item)| item == registry::key(OBLITERATOR));

        if !self.in_void() && owned {
            self.remove_object(object);
            self.drop_item(registry::key(PORTAL_ITEM).to_owned(), 1, position);
        }
    }

    pub(crate) fn open_void_chest(&mut self, object: u32) -> bool {
        let Some(chest) = self
            .expedition
            .as_mut()
            .and_then(|expedition| expedition.chest.as_mut())
            .filter(|chest| chest.id == object && chest.falling == 0 && chest.opened.is_none())
        else {
            return false;
        };

        chest.opened = Some(0);

        if let Some(found) = self.map.object_by_id(object) {
            found.frame = 1;
            self.changes.push(crate::Change::Switched(object, 1));
        }

        self.sound(Sfx::VoidChestOpen);

        true
    }

    /// One tick of the run, in the world that owns the game.
    pub(crate) fn run_void(&mut self) {
        let Some(mut run) = self.arena.scene.void else {
            return;
        };

        self.run_void_chest();

        if run.over {
            return;
        }

        let all_down =
            !self.players.is_empty() && self.players.values().all(|player| player.fighter.dead > 0);
        let cleared = !self.enemies().iter().any(counts);

        if all_down {
            run.over = true;
        } else if run.prize.is_none() && cleared {
            run.prize = Some(self.void_prize(run.level));
        } else if run.prize.is_none() {
            run.left = run.left.saturating_sub(1);
            run.over = run.left == 0;
        }

        if run.over {
            let portals: Vec<u32> = self
                .map
                .objects()
                .iter()
                .filter(|object| object.name == VOID_PORTAL)
                .map(|object| object.id)
                .collect();

            for portal in portals {
                self.remove_object(portal);
            }
        }

        self.arena.scene.void = Some(run);
    }

    /// Puts the prize of a cleared level into the view of a player.
    fn void_prize(&mut self, level: u32) -> Vec2 {
        let chest = level.is_multiple_of(CHEST_EVERY);
        let from = self
            .players
            .values()
            .next()
            .map_or(Vec2::ZERO, |player| player.position);
        let farther = if chest { 0.0 } else { PRIZE_DISTANCE };
        let at = self.prize_place(from, farther);

        if chest {
            self.sound(Sfx::VoidChestSpawn);

            let id = self.spawn_with(VOID_CHEST, at, 0, |_| {});

            if let (Some(id), Some(expedition)) = (id, &mut self.expedition) {
                expedition.chest = Some(Chest {
                    id,
                    falling: CHEST_FALL_TICKS,
                    opened: None,
                });
            }
        } else {
            self.raise_portal(at);
        }

        at
    }

    fn raise_portal(&mut self, at: Vec2) {
        let near: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                object.kind == Kind::Resource && object.area().distance(at) <= PORTAL_CLEARING
            })
            .map(|object| object.id)
            .collect();

        for id in near {
            self.destroy(id);
        }

        self.sound(Sfx::VoidPortalOpen);
        self.spawn_with(VOID_PORTAL, at, 0, |_| {});
    }

    /// A reachable cell of the view, not right at the player if `farther` says so.
    fn prize_place(&mut self, from: Vec2, farther: f32) -> Vec2 {
        let size = self.map.overworld_size();
        let half = VIEW_HALF + PRIZE_MARGIN;
        let mut place = from;

        for _ in 0..PRIZE_TRIES {
            let candidate = vec2(
                self.rng.between(from.x - half.x, from.x + half.x),
                self.rng.between(from.y - half.y, from.y + half.y),
            );
            let candidate = ((candidate / TILE).round() * TILE)
                .clamp(Vec2::splat(PRIZE_MARGIN), size - PRIZE_MARGIN);

            if candidate.distance(from) > farther
                && (candidate.distance(from) < NEAR_TICKS
                    || !route(&self.map, self.body, from, candidate).is_empty())
            {
                place = candidate;

                break;
            }
        }

        place.clamp(Vec2::splat(PRIZE_EDGE), size - PRIZE_EDGE)
    }

    fn run_void_chest(&mut self) {
        let level = self.arena.scene.void.map_or(0, |run| run.level);
        let Some(chest) = self
            .expedition
            .as_mut()
            .and_then(|expedition| expedition.chest.as_mut())
        else {
            return;
        };

        chest.falling = chest.falling.saturating_sub(1);

        let Some(ticks) = chest.opened.as_mut() else {
            return;
        };
        let (object, tick) = (chest.id, *ticks);

        *ticks += 1;

        let Some(tick) = tick.checked_sub(CHEST_OPENING_TICKS) else {
            return;
        };

        let Some(position) = self.map.object_by_id(object).map(|found| found.position) else {
            return;
        };
        let stack = usize::from(tick / CHEST_STEP_TICKS);

        if tick % CHEST_STEP_TICKS == 0
            && let Some(&(item, each)) = CHEST_STACKS.get(stack)
        {
            let share = (stack + 1) as f32 / CHEST_STACKS.len() as f32;
            let angle = (270.0 - 45.0 + 90.0 * share).to_radians();
            let to = position + vec2(angle.cos(), -angle.sin()) * CHEST_THROW;

            self.drop_item(registry::key(item).to_owned(), each * level, to);
            self.sound(Sfx::GemDrop);
        }

        let last = CHEST_STEP_TICKS * CHEST_STACKS.len() as u16 + CHEST_FADE_TICKS;

        if tick >= last {
            self.remove_object(object);

            if let Some(expedition) = &mut self.expedition {
                expedition.chest = None;
            }

            self.raise_portal(position);

            if let Some(run) = &mut self.arena.scene.void {
                run.prize = Some(position);
            }
        }
    }

    /// Exchanges what belongs to the zone the players are in with `zone`.
    fn swap_zone(&mut self, zone: &mut Zone) {
        std::mem::swap(&mut self.map, &mut zone.map);
        std::mem::swap(&mut self.arena, &mut zone.arena);
        std::mem::swap(&mut self.drops, &mut zone.drops);
        std::mem::swap(&mut self.settling, &mut zone.settling);
        std::mem::swap(&mut self.sprouts, &mut zone.sprouts);
        std::mem::swap(&mut self.buildings, &mut zone.buildings);
        std::mem::swap(&mut self.minds, &mut zone.minds);
        std::mem::swap(&mut self.dirt_timers, &mut zone.dirt_timers);
        std::mem::swap(&mut self.sprinklers, &mut zone.sprinklers);
        std::mem::swap(&mut self.works, &mut zone.works);
        std::mem::swap(&mut self.wilds, &mut zone.wilds);
        std::mem::swap(&mut self.bridge_harm, &mut zone.bridge_harm);
        std::mem::swap(&mut self.drives, &mut zone.drives);
        std::mem::swap(&mut self.dungeon, &mut zone.dungeon);
        std::mem::swap(&mut self.charged, &mut zone.charged);
        // Who has fought and died does not belong to a zone.
        self.arena.home = zone.arena.home;
        self.arena.tired = zone.arena.tired;
        self.arena.deaths = zone.arena.deaths;
    }

    /// `VoidLoad`: one level further down.
    fn descend(&mut self) {
        let level = self.arena.scene.void.map_or(1, |run| run.level + 1);
        let mut zone = Zone {
            map: Map::open(Vec2::ONE),
            arena: Arena::default(),
            drops: Vec::new(),
            settling: BTreeMap::new(),
            sprouts: BTreeMap::new(),
            buildings: BTreeMap::new(),
            minds: BTreeMap::new(),
            dirt_timers: BTreeMap::new(),
            sprinklers: BTreeMap::new(),
            works: BTreeMap::new(),
            wilds: crate::natural::Wilds::default(),
            bridge_harm: BTreeMap::new(),
            drives: BTreeMap::new(),
            dungeon: crate::dungeon::Dungeons::default(),
            charged: BTreeMap::new(),
        };

        zone.arena.home = self.arena.home;
        zone.arena.tired = self.arena.tired;
        zone.arena.deaths = self.arena.deaths;

        let from = self
            .players
            .values()
            .next()
            .map_or(Vec2::ZERO, |player| player.position);
        let (map, stand) = generate::ground(&mut self.rng, from);

        zone.map = map;

        let stood = self
            .players
            .iter()
            .map(|(&id, player)| (id, (player.position, self.outside.get(&id).copied())))
            .collect();

        self.swap_zone(&mut zone);

        match &mut self.expedition {
            // A level left behind is gone with all it held.
            Some(expedition) => expedition.chest = None,
            None => {
                self.expedition = Some(Box::new(Expedition {
                    home: zone,
                    chest: None,
                    stood,
                }));
            }
        }

        self.outside.clear();
        self.gather_players(stand);

        for (at, feat) in FEAT_LEVELS {
            if level >= at {
                self.feat_done(feat);
            }
        }

        self.arena.scene.void = Some(VoidView {
            level,
            left: LEVEL_TICKS,
            prize: None,
            over: false,
        });
        self.clock.hold_night();
        self.stock_void(level);
        self.changes.push(crate::Change::Zone);
    }

    fn gather_players(&mut self, at: Vec2) {
        for player in self.players.values_mut() {
            player.position = at;
            player.velocity = Vec2::ZERO;
        }

        for droid in &mut self.droids {
            droid.position = at;
        }
    }

    /// Back in the overworld, where the players were in the Void.
    fn come_home(&mut self) {
        let Some(mut expedition) = self.expedition.take() else {
            return;
        };

        self.arena.scene.void = None;
        self.swap_zone(&mut expedition.home);
        self.stand_again(&expedition.stood);
        self.recover();
        self.changes.push(crate::Change::Zone);
    }

    /// Puts everybody back where they left from. Whoever joined during the run
    /// appears beside the first of them.
    fn stand_again(&mut self, stood: &BTreeMap<PlayerId, (Vec2, Option<Vec2>)>) {
        let Some(&first) = stood.values().next() else {
            return;
        };

        for (&id, player) in &mut self.players {
            let (position, outside) = stood.get(&id).copied().unwrap_or(first);

            player.position = position;
            player.velocity = Vec2::ZERO;

            if let Some(outside) = outside {
                self.outside.insert(id, outside);
            }
        }

        for droid in &mut self.droids {
            droid.position = first.0;
        }
    }

    /// Nobody comes back with no hearts, or with next to no energy.
    fn recover(&mut self) {
        const WAKING_HEARTS: u8 = 1;
        const LOW_ENERGY: f32 = 10.0;
        const WAKING_ENERGY: f32 = 6.0;

        let down: Vec<PlayerId> = self
            .players
            .iter()
            .filter(|(_, player)| player.fighter.dead > 0 || player.fighter.hp == 0)
            .map(|(&id, _)| id)
            .collect();

        for id in down {
            if let Some(player) = self.players.get_mut(&id) {
                player.fighter.dead = 0;
            }

            self.set_hp(id, WAKING_HEARTS);
        }

        if self.vitals.energy <= LOW_ENERGY {
            self.vitals.energy = WAKING_ENERGY;
            self.vitals.energy_gain = self.vitals.max_energy / 2.0;
        }
    }

    /// Whether what is at `position` can be stood on, for what turns up in the Void.
    fn void_ground(&self, position: Vec2) -> bool {
        self.map.tile_at(cell(position)).ground != 0
    }

    pub(crate) fn void_cell(at: IVec2) -> Vec2 {
        (at.as_vec2() + 0.5) * TILE
    }
}

/// Whether an enemy has to be beaten before a level is cleared.
fn counts(enemy: &crate::Enemy) -> bool {
    enemy.species != Species::ToxicCrystal && !enemy.species.unbreakable()
}

#[cfg(test)]
mod tests;
