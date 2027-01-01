//! Animals, critters and the pet: how they wander, what they give and how they are
//! caught. Speeds, waits and yields are those of Forager 4.1.9.

use crate::story::feat;
use glam::{Vec2, vec2};

use crate::Sfx;
use crate::combat::path;
use crate::creation::{ANIMALS, CRITTERS};
use crate::gather::{COIN, Change};
use crate::map::{Area, Object, ROOM_OBJECTS};
use crate::registry::{self, id};
use crate::vitals::buff;
use crate::{PlayerId, TICKS_PER_SECOND, World};

pub const COW: &str = "objCow";
pub const CHICKEN: &str = "objChicken";
pub const SHEEP: &str = "objSheep";
pub const DEER: &str = "objMagicDeer";
const FAIRY: &str = "objFairy";
pub const PET: &str = "objPet";
const LURE: &str = "objLure";
const TORCH_BUG: &str = "objTorchBug";
const BEETLE: &str = "objBeetle";

/// Half the sides of the original's view at its default zoom, in world pixels.
const VIEW: Vec2 = vec2(156.0, 88.0);
/// How far past the view `CullObject` keeps a small creature active: half of the
/// 25.6 px of its light radius of 0.1, and five.
const CULL_MARGIN: f32 = 17.8;
const TICKS: u32 = TICKS_PER_SECOND as u32;
/// How long an animal takes to have produce again, in seconds.
const PRODUCE: (f32, f32) = (30.0, 90.0);
/// How often the produce timer of chickens, sheep and deer is also counted down.
const PRODUCE_PERIOD: u32 = 20;
/// Seconds until an animal first leaves something, then between two.
const FIRST_LITTER: (f32, f32) = (60.0, 200.0);
const LITTER: (f32, f32) = (300.0, 600.0);
const LITTER_PER_LAND: usize = 4;
const DEER_COINS: (u32, u32) = (2, 8);
/// Yield of a fed animal before bonuses.
const FED: (u32, u32) = (4, 8);
const GLITTERY_YIELD: f32 = 4.0;
const BOW_YIELD: f32 = 1.5;
/// Gear category of the pink bow.
const BOW_CATEGORY: u8 = 15;
const RARE_LANDS: u32 = 4;
const DEER_RARE_PERCENT: f32 = 25.0;
const DEER_RARE: [u16; 5] = [
    id::TOPAZ,
    id::RUBY,
    id::EMERALD,
    id::AMETHYST,
    id::BOTTLED_FAIRY,
];
const GOLDEN_EGG: u16 = 52;
pub(crate) const MILK: u16 = 61;
const TORCH_BUG_BOTTLED: u16 = 11;
const BEETLE_BOTTLED: u16 = 12;
const BUTTERFLY_BOTTLED: u16 = 14;
const DEATH_MOTH_BOTTLED: u16 = 17;
/// Energy an act on an animal takes.
const CARE_ENERGY: f32 = 0.35;
/// How far a lure draws animals, how near they stop and within what they stay.
const LURE_REACH: f32 = 240.0;
const LURE_MIN: f32 = 12.0;
const LURE_STOP: f32 = 10.0;
/// Animals farther than this from a fresh lure and out of sight are brought near.
const LURE_CALL: f32 = 512.0;
const LURE_TRIES: u32 = 240;
/// Seconds an animal waits before its first and each further decision.
const FIRST_WAIT: (f32, f32) = (0.25, 0.5);
const NEXT_WAIT: (f32, f32) = (3.0, 6.0);
/// Same for a critter, which then moves for a second.
const CRITTER_FIRST_WAIT: (f32, f32) = (0.25, 0.5);
const CRITTER_WAIT: (f32, f32) = (2.0, 4.0);
const CRITTER_BURST: u32 = TICKS;
const CRITTER_PACE: (f32, f32) = (0.2, 0.4);
/// The pet.
const PET_SPEED: f32 = 0.9;
const PET_SEES: f32 = 320.0;
const PET_ARRIVES: f32 = 14.0;
const PET_STAYS: f32 = 32.0;
const PET_LEFT_BEHIND: f32 = 24.5;
const PET_PATIENCE: u32 = 3 * TICKS;
const PET_THINK: u32 = 2;
/// A new character's acceleration and friction, which the pet keeps.
const PET_GRIP: f32 = 0.15;
const PET_SKILL: u16 = 35;
/// The animals a pet can be, by its number less one.
const PET_SPRITES: [&str; 5] = ["Beet", "Giraffe", "Chicken", "Cat", "Dog"];
/// The pets with calls of their own, by number in the list above.
const CHICKEN_PET: u8 = 3;
const CAT_PET: u8 = 4;
const DOG_PET: u8 = 5;
const PET_KINDS: u32 = PET_SPRITES.len() as u32;
const SLIDE: f32 = 8.0;

/// What a creature is doing.
#[derive(Clone, Debug)]
pub(crate) struct Mind {
    velocity: Vec2,
    wanted: Vec2,
    /// Ticks since the last decision, and how long it waits for the next.
    waited: u32,
    wait: u32,
    /// Ticks left of a critter's burst of movement.
    burst: u32,
    /// Its largest speed.
    speed: f32,
    /// The way to what it makes for, next place last.
    way: Vec<Vec2>,
    following: Option<Follow>,
    /// Ticks until it leaves droppings.
    litter: u32,
    idle: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Follow {
    Lure(u32),
    Drop(u32),
    Owner,
}

fn is_animal(name: &str) -> bool {
    ANIMALS.contains(&name)
}

/// Whether using it does something with it: animals with produce, and the pet.
pub(crate) fn can_collect(object: &Object) -> bool {
    object.name == PET || is_animal(&object.name) && object.name != COW && object.upkeep.pet == 0
}

fn moves(name: &str) -> bool {
    is_animal(name) || CRITTERS.contains(&name) || name == PET
}

/// One axis of a walk: a pixel for every started pixel of speed, slipping round
/// corners.
fn approach(from: f32, to: f32, step: f32) -> f32 {
    crate::player::approach(from, to, step)
}

impl World {
    /// Whether anybody is near enough for what is at a place to act.
    pub(crate) fn in_view(&self, at: Vec2) -> bool {
        self.players.values().any(|player| {
            let away = (at - player.position).abs();

            away.x <= VIEW.x + CULL_MARGIN && away.y <= VIEW.y + CULL_MARGIN
        })
    }

    fn seconds(&mut self, range: (f32, f32)) -> u32 {
        (self.rng.between(range.0, range.1) * TICKS_PER_SECOND) as u32
    }

    fn new_mind(&mut self, name: &str) -> Mind {
        let (low, high) = match name {
            CHICKEN => (0.1, 0.2),
            DEER => (0.025, 0.1),
            PET => (PET_SPEED, PET_SPEED),
            COW | SHEEP => (0.05, 0.15),
            _ => CRITTER_PACE,
        };
        let speed = self.rng.between(low, high);
        let critter = CRITTERS.contains(&name);
        let wait = if name == PET {
            PET_THINK
        } else if critter {
            self.seconds(CRITTER_FIRST_WAIT)
        } else {
            self.seconds(FIRST_WAIT)
        };
        let litter = self.seconds(FIRST_LITTER);

        Mind {
            velocity: Vec2::ZERO,
            wanted: Vec2::ZERO,
            waited: 0,
            wait,
            burst: 0,
            speed,
            way: Vec::new(),
            following: None,
            litter,
            idle: 0,
        }
    }

    /// One tick of everything that walks about by itself.
    pub(crate) fn tend_creatures(&mut self) {
        if self.map.tiles().is_empty() {
            return;
        }

        let night = self.clock.is_night();
        let creatures: Vec<(u32, String, Vec2)> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.id < ROOM_OBJECTS && moves(&object.name))
            .map(|object| (object.id, object.name.clone(), object.position))
            .collect();

        self.minds
            .retain(|id, _| creatures.iter().any(|(creature, ..)| creature == id));

        for (id, name, at) in creatures {
            if name == TORCH_BUG && !night {
                self.remove_object(id);

                continue;
            }

            let seen = self.in_view(at) && !self.all_asleep();

            if is_animal(&name) && name != COW {
                self.ripen(id, seen);
            }

            if !seen && name != PET {
                continue;
            }

            let mut mind = match self.minds.remove(&id) {
                Some(mind) => mind,
                None => self.new_mind(&name),
            };

            if name == PET {
                self.walk_pet(id, at, &mut mind);
            } else if CRITTERS.contains(&name.as_str()) {
                self.flit(id, &name, at, &mut mind);
            } else {
                self.graze(id, at, &mut mind);
                self.litter(&name, at, &mut mind);
            }

            if self.map.objects().iter().any(|object| object.id == id) {
                self.minds.insert(id, mind);
            }
        }
    }

    /// Counts an animal's produce timer down; only readiness is news.
    fn ripen(&mut self, id: u32, seen: bool) {
        let mut step = u32::from(seen);

        if self.ticks.is_multiple_of(PRODUCE_PERIOD) {
            step += PRODUCE_PERIOD;
        }

        let Some(object) = self.map.object_by_id(id) else {
            return;
        };

        if object.upkeep.pet == 0 || step == 0 {
            return;
        }

        object.upkeep.pet = object.upkeep.pet.saturating_sub(step);

        if object.upkeep.pet == 0 {
            let upkeep = object.upkeep;

            self.changes.push(Change::Upkeep(id, upkeep));
        }
    }

    /// Moves a creature by its velocity and reports where it got to.
    fn stride(&mut self, id: u32, at: Vec2, mind: &mut Mind, over_water_only: bool) {
        let Some(extent) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == id)
            .map(|object| object.extent)
        else {
            return;
        };
        let mut position = at;

        for axis in 0..2 {
            let speed = mind.velocity[axis];
            let mut left = speed.abs();

            while left > 0.0 {
                left -= 1.0;

                let mut step = Vec2::ZERO;

                step[axis] = speed.signum();

                let free = |to: Vec2| {
                    self.map.walkable(to)
                        && (over_water_only || !self.map.obstructed(extent, position, to))
                };

                if free(position + step) {
                    position += step;

                    continue;
                }

                let mut aside = Vec2::ZERO;

                aside[1 - axis] = SLIDE;

                if free(position + step - aside) {
                    position[1 - axis] -= 1.0;
                } else if free(position + step + aside) {
                    position[1 - axis] += 1.0;
                }

                mind.velocity[axis] = 0.0;

                break;
            }
        }

        if position == at {
            return;
        }

        if let Some(object) = self.map.object_by_id(id) {
            object.position = position;
            self.changes.push(Change::Moved(id, position));
        }
    }

    /// Steers along the way found, dropping places once reached.
    fn steer(mind: &mut Mind, at: Vec2, speed: f32) {
        while mind.way.last().is_some_and(|next| next.distance(at) <= 1.5) {
            mind.way.pop();
        }

        let Some(&next) = mind.way.last() else {
            mind.velocity = Vec2::ZERO;

            return;
        };
        let away = next - at;

        mind.velocity = away.clamp(Vec2::splat(-speed), Vec2::splat(speed));
    }

    fn graze(&mut self, id: u32, at: Vec2, mind: &mut Mind) {
        mind.waited += 1;

        if mind.waited >= mind.wait {
            mind.waited = 0;
            mind.wait = self.seconds(NEXT_WAIT);

            let speed = mind.speed;
            let mut along = || self.rng.between(speed * 0.5, speed) * self.rng.step();

            mind.wanted = vec2(along(), along());
            mind.following = self.lure_near(at).map(Follow::Lure);
        }

        let lure = match mind.following {
            Some(Follow::Lure(lure)) => self
                .map
                .objects()
                .iter()
                .find(|object| object.id == lure)
                .map(|object| (object.area(), object.position)),
            _ => None,
        };

        let Some((area, lure_at)) = lure else {
            mind.following = None;
            mind.way.clear();

            let step = mind.speed / 4.0;

            mind.velocity.x = approach(mind.velocity.x, mind.wanted.x, step);
            mind.velocity.y = approach(mind.velocity.y, mind.wanted.y, step);
            self.stride(id, at, mind, false);

            return;
        };

        if area.distance(at) <= LURE_STOP {
            mind.way.clear();
            mind.velocity = Vec2::ZERO;

            return;
        }

        if mind.way.is_empty() {
            let body = self.extent_of(id);

            mind.way = path::route(&self.map, body, at, lure_at);
        }

        Self::steer(mind, at, mind.speed);
        self.stride(id, at, mind, false);
    }

    fn extent_of(&self, id: u32) -> Area {
        self.map
            .objects()
            .iter()
            .find(|object| object.id == id)
            .map_or_else(Area::default, |object| object.extent)
    }

    fn lure_near(&self, at: Vec2) -> Option<u32> {
        self.map
            .objects()
            .iter()
            .filter(|object| object.name == LURE)
            .map(|object| (object.id, object.position.distance(at)))
            .filter(|&(_, away)| away <= LURE_REACH && away > LURE_MIN)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    }

    /// A lure just put down brings the creatures that are out of sight near.
    pub(crate) fn call_creatures(&mut self, lure: Vec2) {
        let far: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                (is_animal(&object.name) || CRITTERS.contains(&object.name.as_str()))
                    && object.position.distance(lure) <= LURE_CALL
                    && !self.in_view(object.position)
            })
            .map(|object| object.id)
            .collect();
        let Some(centre) = self.players.values().next().map(|player| player.position) else {
            return;
        };

        for id in far {
            for _ in 0..LURE_TRIES {
                let mut within = |half: f32| self.rng.between(-half * 1.5, half * 1.5);
                let to = centre + vec2(within(VIEW.x), within(VIEW.y));

                if self.map.walkable(to) && !self.in_view(to) {
                    if let Some(object) = self.map.object_by_id(id) {
                        object.position = to;
                        self.changes.push(Change::Moved(id, to));
                    }

                    break;
                }
            }
        }
    }

    fn flit(&mut self, id: u32, name: &str, at: Vec2, mind: &mut Mind) {
        mind.waited += 1;

        if mind.waited >= mind.wait {
            mind.waited = 0;
            mind.wait = self.seconds(CRITTER_WAIT);
            mind.burst = CRITTER_BURST;

            let (low, high) = if name == BEETLE {
                (mind.speed, mind.speed * 2.0)
            } else {
                (mind.speed * 2.0, mind.speed * 4.0)
            };
            let mut along = || self.rng.between(low, high) * 0.1 * self.rng.step();

            mind.wanted = vec2(along(), along());
        }

        let (to, step) = if mind.burst > 0 {
            mind.burst -= 1;

            (mind.wanted, mind.speed / 10.0)
        } else {
            (Vec2::ZERO, mind.speed / 8.0)
        };

        mind.velocity.x = approach(mind.velocity.x, to.x, step);
        mind.velocity.y = approach(mind.velocity.y, to.y, step);
        self.stride(id, at, mind, name == FAIRY);
    }

    fn litter(&mut self, name: &str, at: Vec2, mind: &mut Mind) {
        mind.litter = mind.litter.saturating_sub(1);

        if mind.litter > 0 {
            return;
        }

        mind.litter = self.seconds(LITTER);

        let poop = registry::key(id::POOP);
        let lying = self.drops.iter().filter(|drop| drop.item == poop).count();

        if lying > self.character.lands as usize * LITTER_PER_LAND {
            return;
        }

        self.sound(Sfx::Poop);

        if name == DEER {
            let coins = self.rng.range(DEER_COINS.0, DEER_COINS.1);

            self.lay(COIN.to_owned(), coins, at, false);
        } else {
            self.lay(poop.to_owned(), 1, at, false);
        }
    }

    fn walk_pet(&mut self, id: u32, at: Vec2, mind: &mut Mind) {
        let sitting = self
            .map
            .objects()
            .iter()
            .any(|object| object.id == id && object.upkeep.sitting);
        let Some(owner) = self.players.values().next().map(|player| player.position) else {
            return;
        };

        if sitting {
            mind.velocity = Vec2::ZERO;
            mind.way.clear();

            return;
        }

        mind.waited += 1;

        if mind.waited >= mind.wait {
            mind.waited = 0;

            let found = self
                .drops
                .iter()
                .filter(|drop| {
                    self.settled(drop.id)
                        && self.has_room(&drop.item)
                        && drop.position.distance(at) <= PET_SEES
                })
                .min_by(|a, b| a.position.distance(at).total_cmp(&b.position.distance(at)))
                .map(|drop| (Follow::Drop(drop.id), drop.position));
            let goal = found
                .or_else(|| (owner.distance(at) > PET_STAYS).then_some((Follow::Owner, owner)));

            mind.following = goal.map(|(follow, _)| follow);

            if let Some((_, to)) = goal {
                let body = self.extent_of(id);

                mind.way = path::route(&self.map, body, at, to);
            } else {
                mind.way.clear();
            }
        }

        let arrived = match mind.following {
            Some(Follow::Drop(drop)) => self
                .drops
                .iter()
                .find(|found| found.id == drop)
                .is_some_and(|found| found.position.distance(at) <= PET_ARRIVES),
            _ => owner.distance(at) <= PET_STAYS,
        };

        if arrived {
            if let Some(Follow::Drop(drop)) = mind.following {
                self.collect(drop);
            }

            mind.following = None;
            mind.way.clear();
        }

        if mind.following.is_none() && owner.distance(at) > PET_LEFT_BEHIND {
            mind.idle += 1;
        } else {
            mind.idle = 0;
        }

        if mind.idle > PET_PATIENCE {
            mind.idle = 0;

            if let Some(object) = self.map.object_by_id(id) {
                object.position = owner + vec2(0.0, 1.0);

                let position = object.position;

                self.changes.push(Change::Moved(id, position));
            }

            return;
        }

        let to = mind.way.last().copied().map(|next| next - at);
        let want = to.map_or(Vec2::ZERO, |away| {
            away.clamp(Vec2::splat(-PET_SPEED), Vec2::splat(PET_SPEED))
        });

        mind.velocity.x = approach(mind.velocity.x, want.x, PET_GRIP);
        mind.velocity.y = approach(mind.velocity.y, want.y, PET_GRIP);

        while mind.way.last().is_some_and(|next| next.distance(at) <= 1.5) {
            mind.way.pop();
        }

        self.stride(id, at, mind, false);
    }

    /// Whether the pink bow or a better one of its category is worn.
    fn bow_bonus(&self) -> f32 {
        registry::category_number(BOW_CATEGORY)
            .filter(|category| self.owns(category.key))
            .map_or(0.0, |_| 1.0)
    }

    /// What a yield of `base` becomes at a place, with amulet, lighthouses and luck.
    pub(crate) fn yield_at(&self, base: f32, at: Vec2) -> u32 {
        (base * self.drop_multiplier(at)).round_ties_even() as u32
    }

    fn glittery(&self) -> f32 {
        if self.has_buff(buff::GLITTERY) {
            GLITTERY_YIELD
        } else {
            0.0
        }
    }

    /// Takes an animal's produce or, from the pet, tells it to stay or to come.
    pub(crate) fn collect_from(&mut self, id: u32) -> bool {
        let Some(object) = self.map.objects().iter().find(|object| object.id == id) else {
            return false;
        };
        let (name, at) = (object.name.clone(), object.position);

        if name == PET {
            self.maintain(id, |upkeep| upkeep.sitting = !upkeep.sitting);
            self.sound(match self.pet_type {
                CHICKEN_PET => Sfx::PetChicken,
                CAT_PET => Sfx::PetCat,
                DOG_PET => Sfx::PetDog,
                _ => Sfx::PetSoothed,
            });

            return true;
        }

        if !can_collect(object) {
            return false;
        }

        self.sound(Sfx::Collect);

        let rest = self.seconds(PRODUCE);

        self.maintain(id, |upkeep| upkeep.pet = rest);

        let base = if name == CHICKEN {
            1.0
        } else {
            self.rng.range(1, 2) as f32
        };
        let count = self.yield_at(base + self.glittery() + self.bow_bonus(), at);

        match name.as_str() {
            CHICKEN => {
                let golden =
                    self.rng.between(0.0, 100.0) <= 1.0 && self.character.lands >= RARE_LANDS;

                if golden {
                    self.sound(Sfx::GemDrop);
                    self.drop_item(registry::key(GOLDEN_EGG).to_owned(), 1, at);
                } else {
                    self.drop_item(registry::key(id::EGG).to_owned(), count, at);
                }
            }
            SHEEP => self.drop_item(registry::key(id::FIBER).to_owned(), count, at),
            _ => {
                let rare = (self.rng.between(0.0, 100.0) <= DEER_RARE_PERCENT)
                    .then(|| self.rng.pick(&DEER_RARE))
                    .flatten();

                match rare {
                    Some(item) if item == id::BOTTLED_FAIRY => {
                        self.drop_item(registry::key(item).to_owned(), 1, at);
                    }
                    Some(item) => self.drop_item(registry::key(item).to_owned(), count, at),
                    None => self.drop_item(COIN.to_owned(), count, at),
                }
            }
        }

        true
    }

    /// Feeds an animal. `false` if it is none.
    pub(crate) fn feed(&mut self, player: PlayerId, id: u32) -> bool {
        let Some(object) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == id && is_animal(&object.name))
        else {
            return false;
        };
        let (name, at, full) = (
            object.name.clone(),
            object.position,
            object.max_health as f32,
        );

        self.tire_of(player, CARE_ENERGY);
        self.sound(Sfx::Eat);

        match name.as_str() {
            COW => self.sound(Sfx::CowFed),
            CHICKEN => self.sound(Sfx::ChickenFed),
            SHEEP => self.sound(Sfx::SheepFed),
            _ => {
                self.sound(Sfx::DeerFed);
                self.sound(Sfx::DeerFedSheep);
            }
        }

        let rest = self.seconds(PRODUCE);

        self.maintain(id, |upkeep| upkeep.pet = rest);

        if let Some(object) = self.map.object_by_id(id) {
            object.health = object.health.max(full);
        }

        let base =
            self.rng.range(FED.0, FED.1) as f32 + self.glittery() + self.bow_bonus() * BOW_YIELD;
        let mut count = self.yield_at(base, at);
        let item = match name.as_str() {
            COW => registry::key(id::POOP),
            CHICKEN => {
                if self.rng.between(0.0, 100.0) <= 1.0 {
                    count = count.div_ceil(4);

                    registry::key(GOLDEN_EGG)
                } else {
                    registry::key(id::EGG)
                }
            }
            SHEEP => registry::key(id::FIBER),
            _ => {
                count *= 2;

                COIN
            }
        };

        self.drop_item(item.to_owned(), count, at);

        true
    }

    /// An empty bottle on a creature or a cow. `false` if that gives nothing.
    pub(crate) fn bottle_creature(&mut self, player: PlayerId, id: u32) -> Option<u16> {
        let object = self.map.objects().iter().find(|object| object.id == id)?;
        let (item, caught) = match object.name.as_str() {
            COW => (MILK, false),
            "objButterfly" => (BUTTERFLY_BOTTLED, true),
            BEETLE => (BEETLE_BOTTLED, true),
            TORCH_BUG => (TORCH_BUG_BOTTLED, true),
            "objDeathMoth" => (DEATH_MOTH_BOTTLED, true),
            FAIRY => (id::BOTTLED_FAIRY, true),
            _ => return None,
        };

        self.tire_of(player, CARE_ENERGY);

        if caught {
            self.remove_object(id);
            self.feat_add(feat::CRITTERS, 1.0);
        }

        Some(item)
    }

    /// Gives a new pet to a game that has the skill for one and none yet.
    pub fn adopt_pet(&mut self, at: Vec2) {
        if !self.character.has(PET_SKILL)
            || self.pet_type != 0
            || self.map.objects().iter().any(|object| object.name == PET)
        {
            return;
        }

        let kind = self.rng.range(1, PET_KINDS) as u8;
        let sprite = format!("spr{}DownIdle", PET_SPRITES[usize::from(kind) - 1]);

        if self
            .spawn_with(PET, at, 0, |pet| pet.sprite = Some(sprite))
            .is_some()
        {
            self.pet_type = kind;
            self.changes.push(Change::PetType(kind));
        }
    }

    /// Which animal the pet is; zero for none.
    pub const fn pet_type(&self) -> u8 {
        self.pet_type
    }

    pub const fn set_pet_type(&mut self, kind: u8) {
        self.pet_type = kind;
    }
}
