//! Droids: the free ones work around their owner, the others tend a structure. What
//! they do, how far, how fast and how hard is that of Forager 4.1.9.

use crate::Sfx;
use crate::combat::{Blow, Species, Weapon};
use crate::gather::{Drop, breakable, damage};
use crate::map::{Object, ROOM_OBJECTS};
use crate::puzzle::CHEST_SMALL;
use crate::registry::{self, ItemType};
use crate::stats::{Character, skill};
use crate::story::feat;
use crate::{PlayerId, TICKS_PER_SECOND, Vec2, World, loot, vec2};

/// How far from their owner droids look for work.
const RANGE: f32 = 192.0;
/// A fetching droid flies this fast, and faster the farther it has to go.
const FETCH_SPEED: f32 = 1.0;
/// The share of the distance to its goal a droid adds to its speed.
const APPROACH: f32 = 1.0 / 40.0;
/// What a droid adds to its owner's damage.
const DAMAGE: f32 = 2.0;
const SKILLED_DAMAGE: f32 = 4.0;
/// Seconds between two shots, rolled once per droid.
const SHOT_SECONDS: (u32, u32) = (2, 5);
/// Shortest wait of a new droid before its first shot, in ticks.
const FIRST_SHOT: u32 = 60;
/// Ticks a droid holds still while its laser comes up, and that the laser is seen.
const ATTACK_TICKS: u16 = 10;
const LASER_TICKS: u16 = 20;
/// Where a following droid hovers: at least this far off, and no farther than
/// `SPREAD`, which grows with their number.
const NEAREST: f32 = 16.0;
const SPREAD: f32 = 32.0;
const SPREAD_PER_DROID: f32 = 1.5 / 100.0;
/// The looks of the game's droid table.
const SKINS: u32 = 108;
const SKIN_TRIES: u32 = 60;
/// Structures that take a droid though they make nothing.
const TENDED: [&str; 7] = [
    "objShrine",
    "objBank",
    "objQuarry",
    "objFishTrap",
    "objBallista",
    "objMiningRod",
    "objOffshoreDrill",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Object(u32),
    Enemy(u32),
    Drop(u32),
    Chest(u32),
    Trap(u32),
    Animal(u32),
}

/// A droid that follows its owner.
#[derive(Clone, Debug, PartialEq)]
pub struct Droid {
    /// Its look, by the game's table.
    pub skin: u16,
    pub position: Vec2,
    /// Where it is shooting.
    pub laser: Option<Vec2>,
    /// What it flies to fetch.
    fetching: Option<Target>,
    /// Ticks it still holds still to shoot.
    attacking: u16,
    flash: u16,
    wait: u16,
    /// Ticks between shots; zero until rolled.
    period: u16,
    /// Where it hovers, from its owner; `x` is mirrored with the way they face.
    perch: Vec2,
}

impl Droid {
    pub const fn new(skin: u16, position: Vec2) -> Self {
        Self {
            skin,
            position,
            laser: None,
            fetching: None,
            attacking: 0,
            flash: 0,
            wait: 0,
            period: 0,
            perch: Vec2::ZERO,
        }
    }

    const fn idle(&self) -> bool {
        self.fetching.is_none() && self.attacking == 0
    }
}

/// `from` moved towards `to` by at most `step`.
fn approach(from: f32, to: f32, step: f32) -> f32 {
    crate::player::approach(from, to, step)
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

    /// Puts the first free droid into the structure the player stands at, or takes
    /// back the one that is in it.
    pub fn toggle_droid(&mut self, player: PlayerId, structure: u32) -> bool {
        let Some(object) = self.map.objects().iter().find(|object| {
            object.id == structure && tends(object) && self.within_reach(player, object)
        }) else {
            return false;
        };

        if let Some(skin) = object.upkeep.droid {
            self.droids.push(Droid::new(skin, object.position));
            self.assigned = self.assigned.saturating_sub(1);
            self.maintain(structure, |upkeep| upkeep.droid = None);
            self.sound(Sfx::DroidOut);
        } else {
            if self.droids.is_empty() {
                return false;
            }

            let droid = self.droids.remove(0);

            self.assigned = self.assigned.saturating_add(1);
            self.maintain(structure, |upkeep| upkeep.droid = Some(droid.skin));
            self.sound(Sfx::DroidIn);
        }

        true
    }

    /// Adds a freshly picked up droid at its owner, with a look no free one has.
    pub(crate) fn build_droid(&mut self, at: Vec2) {
        let mut skin = 0;

        for _ in 0..=SKIN_TRIES {
            skin = self.rng.range(0, SKINS - 1) as u16;

            if self.droids.iter().all(|droid| droid.skin != skin) {
                break;
            }
        }

        let at = self.owner().map_or(at, |(position, _)| position);

        self.droids.push(Droid::new(skin, at));
        self.feat_done(feat::DROID);
    }

    /// Whose droids they are: the player who has been here longest, and the way
    /// they face.
    fn owner(&self) -> Option<(Vec2, f32)> {
        self.players.values().next().map(|player| {
            let facing = if player.facing_left { -1.0 } else { 1.0 };

            (player.position, facing)
        })
    }

    /// One side of a droid's hovering place.
    fn hover(&mut self, spread: f32) -> f32 {
        let far = self.rng.range(NEAREST as u32, spread as u32) as f32;

        if self.rng.percent(50) { far } else { -far }
    }

    /// Rolls what a new droid keeps for good.
    fn settle_in(&mut self, droid: &mut Droid) {
        let seconds_in_ticks = |seconds: u32| seconds * TICKS_PER_SECOND as u32;
        let period = self.rng.range(
            seconds_in_ticks(SHOT_SECONDS.0),
            seconds_in_ticks(SHOT_SECONDS.1),
        );
        let count = self.owned_droids().max(1) as f32;
        let spread = SPREAD * (count * SPREAD_PER_DROID).max(1.0);

        droid.period = period as u16;
        droid.wait = self.rng.range(FIRST_SHOT, (period / 2).max(FIRST_SHOT)) as u16;
        droid.perch = vec2(self.hover(spread), self.hover(spread));
    }

    pub(crate) fn work_droids(&mut self) {
        let Some((owner, facing)) = self.owner() else {
            return;
        };

        if self.droids.is_empty() {
            return;
        }

        let mut droids = std::mem::take(&mut self.droids);

        for droid in &mut droids {
            if droid.period == 0 {
                self.settle_in(droid);
            }

            droid.wait = droid.wait.saturating_sub(1);
            droid.attacking = droid.attacking.saturating_sub(1);
            droid.flash = droid.flash.saturating_sub(1);

            if droid.flash == 0 {
                droid.laser = None;
            }

            droid.fetching = droid.fetching.filter(|&target| self.still_there(target));
        }

        if droids.iter().any(Droid::idle) {
            self.assign(&mut droids);
        }

        for droid in &mut droids {
            match droid.fetching {
                Some(target) => self.fetch(droid, target),
                None if droid.attacking > 0 => {}
                None => {
                    let goal = owner - vec2(facing * droid.perch.x, droid.perch.y);
                    let step = droid.position.distance(goal) * APPROACH;

                    droid.position.x = approach(droid.position.x, goal.x, step);
                    droid.position.y = approach(droid.position.y, goal.y, step);
                }
            }
        }

        // Anything built in the meantime stays behind the others.
        droids.append(&mut self.droids);
        self.droids = droids;
    }

    /// Whether the owner is near enough for droids to work on it.
    fn near(&self, object: &Object) -> bool {
        self.owner()
            .is_some_and(|(owner, _)| object.area().gap(self.body.at(owner)) < RANGE)
    }

    fn position_of(&self, target: Target) -> Option<Vec2> {
        match target {
            Target::Object(id) | Target::Chest(id) | Target::Trap(id) | Target::Animal(id) => self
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
        }
    }

    fn still_there(&self, target: Target) -> bool {
        self.position_of(target).is_some()
    }

    /// Traps with a catch, unless a fish net empties them.
    fn full_traps(&self) -> impl Iterator<Item = u32> {
        let net = self.wears_item(crate::fishing::NET);

        self.map
            .objects()
            .iter()
            .filter(move |object| {
                !net && object.upkeep.catch.is_some()
                    && object.id < ROOM_OBJECTS
                    && self.near(object)
            })
            .map(|object| object.id)
    }

    /// Hands out work to idle droids: things to break, then drops to fetch, then
    /// traps, small chests and animals with produce, each kind in no particular
    /// order.
    fn assign(&mut self, droids: &mut [Droid]) {
        let mut wanted = droids.iter().filter(|droid| droid.idle()).count();
        let overworld = |object: &&Object| object.id < ROOM_OBJECTS && self.near(object);
        let natural = self
            .map
            .objects()
            .iter()
            .filter(overworld)
            .filter(|object| object.kind == crate::map::Kind::Resource && breakable(object))
            .map(|object| Target::Object(object.id));
        let plants = self
            .map
            .objects()
            .iter()
            .filter(overworld)
            .filter(|object| {
                object.kind == crate::map::Kind::Plant
                    && breakable(object)
                    && loot::ripe(&object.name, object.frame)
            })
            .map(|object| Target::Object(object.id));
        let enemies = self.owner().into_iter().flat_map(|(owner, _)| {
            let body = self.body.at(owner);

            self.enemies()
                .iter()
                .filter(move |enemy| {
                    enemy.instance.is_none()
                        && enemy.species != Species::Spikes
                        && enemy.area().gap(body) < RANGE
                })
                .map(|enemy| Target::Enemy(enemy.id))
        });
        let mut attack: Vec<Target> = natural.chain(plants).chain(enemies).take(wanted).collect();

        wanted -= attack.len();

        let mut drops: Vec<Target> = self
            .drops
            .iter()
            .filter(|drop| self.fetchable(drop))
            .map(|drop| Target::Drop(drop.id))
            .take(wanted)
            .collect();

        wanted -= drops.len();

        let taken = |target: Target| droids.iter().any(|droid| droid.fetching == Some(target));
        let mut traps: Vec<Target> = self
            .full_traps()
            .map(Target::Trap)
            .filter(|&target| !taken(target))
            .take(wanted)
            .collect();

        wanted -= traps.len();

        let mut chests: Vec<Target> = self
            .map
            .objects()
            .iter()
            .filter(overworld)
            .filter(|object| {
                object.name == CHEST_SMALL
                    && !droids
                        .iter()
                        .any(|droid| droid.fetching == Some(Target::Chest(object.id)))
            })
            .map(|object| Target::Chest(object.id))
            .take(wanted)
            .collect();

        wanted -= chests.len();

        let mut animals: Vec<Target> = self
            .map
            .objects()
            .iter()
            .filter(overworld)
            .filter(|object| object.name != crate::PET && crate::husbandry::can_collect(object))
            .map(|object| Target::Animal(object.id))
            .filter(|&target| !taken(target))
            .take(wanted)
            .collect();

        self.shuffle(&mut attack);

        let mut next = 0;

        for target in attack {
            let Some(place) = droids[next..]
                .iter()
                .position(|droid| droid.idle() && droid.wait == 0)
            else {
                break;
            };

            next += place + 1;
            self.attack(&mut droids[next - 1], target);
        }

        self.shuffle(&mut drops);
        self.shuffle(&mut chests);
        self.shuffle(&mut traps);
        self.shuffle(&mut animals);

        let errands = drops.into_iter().chain(traps).chain(chests).chain(animals);

        for (droid, target) in droids.iter_mut().filter(|droid| droid.idle()).zip(errands) {
            droid.fetching = Some(target);
        }
    }

    fn shuffle(&mut self, targets: &mut [Target]) {
        for index in (1..targets.len()).rev() {
            let other = self.rng.range(0, index as u32) as usize;

            targets.swap(index, other);
        }
    }

    /// Whether there is room for it. Gear is for the players to put on.
    fn fetchable(&self, drop: &Drop) -> bool {
        let gear = registry::item_of(&drop.item).is_some_and(|item| item.kind == ItemType::Gear);

        !gear
            && self.settled(drop.id)
            && self.has_room(&drop.item)
            && self
                .owner()
                .is_some_and(|(owner, _)| self.body.at(owner).distance(drop.position) <= RANGE)
    }

    fn fetch(&mut self, droid: &mut Droid, target: Target) {
        let Some(goal) = self.position_of(target) else {
            droid.fetching = None;

            return;
        };
        let away = goal - droid.position;
        let distance = away.length();
        let speed = FETCH_SPEED + distance * APPROACH;

        if distance > speed {
            droid.position += away / distance * speed;

            return;
        }

        droid.position = goal;
        droid.fetching = None;

        let heard = self.sounds.len();

        match target {
            Target::Drop(id) => self.collect(id),
            Target::Chest(id) => {
                let chest = self.map.objects().iter().find(|object| object.id == id);

                if let Some(chest) = chest.cloned() {
                    self.open_chest(&chest);
                }
            }
            Target::Trap(id) => {
                self.empty_trap(id);
            }
            Target::Animal(id) => {
                self.collect_from(id);
            }
            Target::Object(_) | Target::Enemy(_) => {}
        }

        self.heard_by_droid(heard);
    }

    /// Shoots from where the droid is: the blow its owner would deal, and its own.
    fn attack(&mut self, droid: &mut Droid, target: Target) {
        let own = if self.character.has(skill::DROID_POWER) {
            SKILLED_DAMAGE
        } else {
            DAMAGE
        };
        let force = self.power(damage(self.tool(), &Character::default())) + own;

        match target {
            Target::Object(id) => {
                let Some(index) = self.map.objects().iter().position(|object| object.id == id)
                else {
                    return;
                };
                let object = &self.map.objects()[index];
                let (area, position) = (object.area(), object.position);

                droid.laser = Some((area.min + area.max) * 0.5);
                self.toss_greedy_coin(position);
                self.damage_object(index, force, false);
            }
            Target::Enemy(id) => {
                let Some(index) = self.enemies().iter().position(|enemy| enemy.id == id) else {
                    return;
                };
                let blow = Blow {
                    weapon: Weapon::Other,
                    by: None,
                };

                droid.laser = Some(self.enemies()[index].centre());
                self.damage_enemy(index, force, blow);
            }
            Target::Drop(_) | Target::Chest(_) | Target::Trap(_) | Target::Animal(_) => return,
        }

        self.sound(Sfx::DroidLaser);
        droid.wait = droid.period;
        droid.attacking = ATTACK_TICKS;
        droid.flash = LASER_TICKS;
    }
}

/// Whether a droid can be put into it.
pub fn tends(object: &Object) -> bool {
    object.job.is_some() || TENDED.contains(&object.name.as_str())
}
