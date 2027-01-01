//! Droids: the free ones work around their owner, the others tend a structure. How
//! fast they fly is guessed; what they do, how far and how hard is the original's.

use crate::combat::{Blow, Species, Weapon};
use crate::gather::{Change, Drop, breakable};
use crate::map::{Object, ROOM_OBJECTS};
use crate::registry::{self, ItemType};
use crate::stats::skill;
use crate::{PlayerId, REACH, TILE, Vec2, World, loot, vec2};

/// How far from their owner droids look for work.
const RANGE: f32 = 192.0;
/// Further than this from their owner they are put back at once.
const LOST: f32 = RANGE * 2.0;
/// A droid closes this share of the distance each tick, but at least `SPEED_FLOOR`.
const APPROACH: f32 = 1.0 / 40.0;
const SPEED_FLOOR: f32 = 1.0;
const LASER_RANGE: f32 = 64.0;
/// This close to a drop a droid picks it up.
const TOUCH: f32 = 8.0;
const DAMAGE: f32 = 2.0;
const SKILLED_DAMAGE: f32 = 4.0;
/// Seconds between two shots, rolled once per droid.
const SHOT_SECONDS: (u32, u32) = (2, 5);
const TICKS_PER_SECOND: u32 = 60;
/// Ticks a laser stays visible.
const FLASH: u16 = 8;
/// The look of a newly built droid.
pub(crate) const NEW_SKIN: u16 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Object(u32),
    Enemy(u32),
    Drop(u32),
}

/// A droid that follows its owner.
#[derive(Clone, Debug, PartialEq)]
pub struct Droid {
    /// Its look, by the game's table.
    pub skin: u16,
    pub position: Vec2,
    /// Where it is shooting.
    pub laser: Option<Vec2>,
    target: Option<Target>,
    flash: u16,
    wait: u16,
    /// Ticks between shots; zero until rolled.
    period: u16,
}

impl Droid {
    pub const fn new(skin: u16, position: Vec2) -> Self {
        Self {
            skin,
            position,
            laser: None,
            target: None,
            flash: 0,
            wait: 0,
            period: 0,
        }
    }

    fn fly_to(&mut self, goal: Vec2, stop: f32) {
        let away = goal - self.position;
        let distance = away.length();

        if distance > stop {
            let step = (distance * APPROACH).max(SPEED_FLOOR).min(distance - stop);

            self.position += away / distance * step;
        }
    }
}

/// Where a droid with nothing to do hovers, by its number.
fn perch(owner: Vec2, number: usize) -> Vec2 {
    let side = if number.is_multiple_of(2) { -1.0 } else { 1.0 };
    let row = (number / 2) as f32;

    owner + vec2(side * (TILE + row * TILE * 0.5), -TILE)
}

impl World {
    /// The droids that follow the players.
    pub fn droids(&self) -> &[Droid] {
        &self.droids
    }

    /// Droids that tend a structure.
    pub const fn assigned_droids(&self) -> u16 {
        self.assigned
    }

    /// Every droid the players have built.
    pub fn owned_droids(&self) -> u32 {
        u32::try_from(self.droids.len()).unwrap_or(u32::MAX) + u32::from(self.assigned)
    }

    /// Sets up the droids of a save, or of the world a mirror follows.
    pub fn set_droids(&mut self, droids: Vec<Droid>, assigned: u16) {
        self.droids = droids;
        self.assigned = assigned;
    }

    /// Puts a free droid into the structure the player stands at, or takes back the
    /// one that is in it.
    pub fn toggle_droid(&mut self, player: PlayerId, structure: u32) -> bool {
        let Some(at) = self.players.get(&player).map(|player| player.position) else {
            return false;
        };
        let Some(object) = self.map.objects().iter().find(|object| {
            object.id == structure && tends(object) && object.area().distance(at) <= REACH
        }) else {
            return false;
        };

        if let Some(skin) = object.upkeep.droid {
            self.droids.push(Droid::new(skin, object.position));
            self.assigned = self.assigned.saturating_sub(1);
            self.maintain(structure, |upkeep| upkeep.droid = None);
        } else {
            let Some(droid) = self.droids.pop() else {
                return false;
            };

            self.assigned = self.assigned.saturating_add(1);
            self.maintain(structure, |upkeep| upkeep.droid = Some(droid.skin));
        }

        true
    }

    /// Adds a freshly built droid next to its owner.
    pub(crate) fn build_droid(&mut self, station: Vec2) {
        let at = self.owner().unwrap_or(station);

        self.droids.push(Droid::new(NEW_SKIN, at));
    }

    /// Whose droids they are: the player who has been here longest.
    fn owner(&self) -> Option<Vec2> {
        self.players.values().next().map(|player| player.position)
    }

    pub(crate) fn work_droids(&mut self) {
        let Some(owner) = self.owner() else {
            return;
        };

        if self.droids.is_empty() {
            return;
        }

        let mut droids = std::mem::take(&mut self.droids);

        for droid in &mut droids {
            if droid.position.distance(owner) > LOST {
                droid.position = owner;
                droid.target = None;
            }

            droid.target = droid
                .target
                .filter(|&target| self.still_there(target, owner));
        }

        if droids.iter().any(|droid| droid.target.is_none()) {
            self.assign(&mut droids, owner);
        }

        for (number, droid) in droids.iter_mut().enumerate() {
            self.work(droid, perch(owner, number));
        }

        // Anything built in the meantime stays behind the others.
        droids.append(&mut self.droids);
        self.droids = droids;
    }

    fn still_there(&self, target: Target, owner: Vec2) -> bool {
        let position = match target {
            Target::Object(id) => self
                .map
                .objects()
                .iter()
                .find(|object| object.id == id)
                .map(|object| object.position),
            Target::Enemy(id) => self
                .enemies()
                .iter()
                .find(|enemy| enemy.id == id)
                .map(|enemy| enemy.position),
            Target::Drop(id) => self
                .drops
                .iter()
                .find(|drop| drop.id == id)
                .map(|drop| drop.position),
        };

        position.is_some_and(|position| position.distance(owner) <= RANGE)
    }

    /// Hands out work to idle droids: things to break first, then things to fetch,
    /// in no particular order, one droid each.
    fn assign(&mut self, droids: &mut [Droid], owner: Vec2) {
        let taken: Vec<Target> = droids.iter().filter_map(|droid| droid.target).collect();
        let near = |position: Vec2| position.distance(owner) <= RANGE;
        // Nothing indoors is worked on.
        let mut breaking: Vec<Target> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                object.id < ROOM_OBJECTS
                    && near(object.position)
                    && breakable(object)
                    && loot::ripe(&object.name, object.frame)
            })
            .map(|object| Target::Object(object.id))
            .chain(
                self.enemies()
                    .iter()
                    .filter(|enemy| {
                        enemy.instance.is_none()
                            && enemy.species != Species::Spikes
                            && near(enemy.position)
                    })
                    .map(|enemy| Target::Enemy(enemy.id)),
            )
            .filter(|target| !taken.contains(target))
            .collect();
        let mut fetching: Vec<Target> = self
            .drops
            .iter()
            .filter(|drop| near(drop.position) && self.fetchable(drop))
            .map(|drop| Target::Drop(drop.id))
            .filter(|target| !taken.contains(target))
            .collect();

        for droid in droids.iter_mut().filter(|droid| droid.target.is_none()) {
            let work = if breaking.is_empty() {
                &mut fetching
            } else {
                &mut breaking
            };

            if work.is_empty() {
                break;
            }

            let index = self.rng.range(0, work.len() as u32 - 1) as usize;

            droid.target = Some(work.swap_remove(index));
        }
    }

    /// Whether there is room for it. Gear is for the players to put on.
    fn fetchable(&self, drop: &Drop) -> bool {
        registry::item_of(&drop.item).is_none_or(|item| item.kind != ItemType::Gear)
            && self.has_room(&drop.item)
    }

    fn work(&mut self, droid: &mut Droid, perch: Vec2) {
        droid.flash = droid.flash.saturating_sub(1);
        droid.wait = droid.wait.saturating_sub(1);

        if droid.flash == 0 {
            droid.laser = None;
        }

        match droid.target {
            None => droid.fly_to(perch, 0.0),
            Some(Target::Drop(id)) => {
                let Some(drop) = self.drops.iter().find(|drop| drop.id == id).cloned() else {
                    return;
                };

                droid.fly_to(drop.position, 0.0);

                if droid.position.distance(drop.position) <= TOUCH {
                    if self.stow(&drop.item, drop.count) {
                        self.drops.retain(|other| other.id != id);
                        self.collecting.remove(&id);
                        self.changes.push(Change::Taken(id));
                    }

                    droid.target = None;
                }
            }
            Some(Target::Object(id)) => self.shoot(droid, id),
            Some(Target::Enemy(id)) => self.shoot_enemy(droid, id),
        }
    }

    fn shoot(&mut self, droid: &mut Droid, id: u32) {
        let Some(index) = self.map.objects().iter().position(|object| object.id == id) else {
            return;
        };
        let object = &self.map.objects()[index];
        let at = (object.area().min + object.area().max) * 0.5;

        if let Some(force) = self.aim_droid(droid, at) {
            self.damage_object(index, force, false);
        }
    }

    fn shoot_enemy(&mut self, droid: &mut Droid, id: u32) {
        let Some(index) = self.enemies().iter().position(|enemy| enemy.id == id) else {
            return;
        };
        let at = self.enemies()[index].centre();

        if let Some(force) = self.aim_droid(droid, at) {
            let blow = Blow {
                weapon: Weapon::Other,
                by: None,
            };

            self.damage_enemy(index, force, blow);
        }
    }

    /// Flies into range and, once ready, fires. Returns the damage of a shot fired.
    fn aim_droid(&mut self, droid: &mut Droid, at: Vec2) -> Option<f32> {
        droid.fly_to(at, LASER_RANGE * 0.5);

        if droid.wait > 0 || droid.position.distance(at) > LASER_RANGE {
            return None;
        }

        if droid.period == 0 {
            let seconds = self.rng.range(SHOT_SECONDS.0, SHOT_SECONDS.1);

            droid.period = (seconds * TICKS_PER_SECOND) as u16;
        }

        let force = if self.character.has(skill::DROID_POWER) {
            SKILLED_DAMAGE
        } else {
            DAMAGE
        };

        droid.wait = droid.period;
        droid.flash = FLASH;
        droid.laser = Some(at);

        Some(force)
    }
}

/// Whether a droid can be put into it: what takes time at its own pace.
pub fn tends(object: &Object) -> bool {
    object.job.is_some() || object.name == crate::boon::SHRINE
}
