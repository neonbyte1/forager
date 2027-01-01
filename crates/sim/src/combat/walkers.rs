//! Enemies that walk: skeletons, archers and demons that find their way to what they
//! are after, boars that charge and slimes that jump.

use crate::Sfx;
use glam::Vec2;

use super::ai::{Prey, Stage, Target};
use super::{Enemy, Pose, Shot, ShotKind, Species, path, victims};
use crate::{World, gather, vec2};

/// Ticks between two looks at whether to chase, strike or give up.
const THINK_TICKS: u32 = 5;
/// Ticks between two wanders and looks around of a walker at rest.
const IDLE_TICKS: u32 = 120;
const MELEE_RANGE: f32 = 24.0;
const ARCHER_RANGE: f32 = 50.0;
const BIG_RANGE: f32 = 48.0;
const AGGRO: f32 = 96.0;
const ARCHER_AGGRO: f32 = 100.0;
const CHASE_SPEED: f32 = 1.0;
/// A blow still lands this much further than where it was started.
const REACH_SLACK: f32 = 1.5;
/// Ticks of an attack before it strikes, which then repeats every twice as long.
const STRIKE_AT: i32 = 50;
const ARROW_SPEED: f32 = 5.0;
const BOAR_AGGRO: f32 = 48.0;
const UNDEAD_AGGRO: f32 = 64.0;
const CHARGE_TICKS: u32 = 60;
const CHARGE_SPEED: f32 = 4.0;
const SLIME_AGGRO: f32 = 64.0;
const JUMP_TICKS: f32 = 60.0;
const JUMP_HEIGHT: f32 = 32.0;
/// How long a slime walks, of a pause that lasts at least as long.
const SLIME_WALK: i32 = 60;

/// How high a jump is after `share` of it.
pub(super) fn arc(height: f32, share: f32) -> f32 {
    4.0 * height * share * (1.0 - share)
}

impl World {
    /// Where what a walker is after stands, if it is still there.
    fn target_at(&self, enemy: &Enemy) -> Option<Vec2> {
        match enemy.mind.target {
            Target::None => None,
            Target::Player(id) => self
                .players
                .get(&id)
                .filter(|player| player.fighter.dead == 0)
                .filter(|player| enemy.zone.is_none_or(|zone| zone.contains(player.position)))
                .map(|player| player.position),
            Target::Animal(id) | Target::Structure(id) => self
                .map
                .objects()
                .iter()
                .find(|object| object.id == id)
                .map(|object| object.position),
        }
    }

    /// The nearest player, else the nearest animal of the first kind there is, else
    /// the nearest structure, within reach and with a way to it.
    fn acquire(&self, enemy: &Enemy, prey: Prey, aggro: f32) -> Target {
        let from = enemy.position;
        let within = |at: Vec2| {
            from.distance(at) <= aggro
                && (path::clear(&self.map, enemy.extent, from, at)
                    || !path::route(&self.map, enemy.extent, from, at).is_empty())
        };

        if within(prey.position) {
            return Target::Player(prey.id);
        }

        let nearest = |wanted: &dyn Fn(&crate::Object) -> bool| {
            self.map
                .objects()
                .iter()
                .filter(|object| wanted(object))
                .min_by(|a, b| {
                    a.position
                        .distance(from)
                        .total_cmp(&b.position.distance(from))
                })
                .filter(|object| within(object.position))
                .map(|object| object.id)
        };

        if self.leniency.animals {
            return Target::None;
        }

        for kind in victims::ANIMALS {
            if let Some(id) = nearest(&|object| object.name == kind) {
                return Target::Animal(id);
            }
        }

        nearest(&victims::is_demolishable).map_or(Target::None, Target::Structure)
    }

    pub(super) fn walker(&mut self, enemy: &mut Enemy, prey: Prey) {
        let (range, aggro) = match enemy.species {
            Species::Archer => (ARCHER_RANGE, ARCHER_AGGRO),
            _ if enemy.big => (BIG_RANGE, AGGRO),
            _ => (MELEE_RANGE, AGGRO),
        };

        if enemy.mind.clock.is_multiple_of(THINK_TICKS) {
            self.decide(enemy, range, aggro);
        }

        let speed = enemy.mind.speed;

        match enemy.mind.stage {
            Stage::Chase => {
                let Some(to) = self.target_at(enemy) else {
                    enemy.mind.stage = Stage::Idle;

                    return;
                };

                while enemy
                    .mind
                    .route
                    .last()
                    .is_some_and(|next| next.distance(enemy.position) <= CHASE_SPEED)
                {
                    enemy.mind.route.pop();
                }

                let next = enemy.mind.route.last().copied().unwrap_or(to);

                enemy.mind.velocity = Vec2::ZERO;
                enemy.pose = Pose::Walk;
                self.shift(
                    enemy,
                    (next - enemy.position).normalize_or_zero() * CHASE_SPEED,
                );
            }
            Stage::Attack => {
                self.drift(enemy, Vec2::ZERO, speed / 8.0);
                enemy.pose = Pose::Windup;
                enemy.mind.count += 1;

                if enemy.mind.count >= STRIKE_AT {
                    enemy.mind.count = -STRIKE_AT;
                    enemy.pose = Pose::Attack;
                    self.swing_at(enemy, range);
                }
            }
            _ => {
                enemy.mind.left += 1;

                if enemy.mind.left >= IDLE_TICKS {
                    enemy.mind.left = 0;
                    enemy.mind.wander = vec2(
                        self.rng.between(speed * 0.5, speed) * self.rng.step(),
                        self.rng.between(speed * 0.5, speed) * self.rng.step(),
                    );
                    enemy.mind.target = if self.masked(enemy) {
                        Target::None
                    } else {
                        self.acquire(enemy, prey, aggro)
                    };
                }

                let wish = enemy.mind.wander;

                self.drift(enemy, wish, speed / 6.0);
            }
        }
    }

    /// Moves between resting, chasing and striking, as the game does every few ticks.
    fn decide(&mut self, enemy: &mut Enemy, range: f32, aggro: f32) {
        let target = self.target_at(enemy).filter(|_| !self.masked(enemy));
        let Some(to) = target else {
            enemy.mind.target = Target::None;

            if enemy.mind.stage != Stage::Idle {
                enemy.mind.stage = Stage::Idle;
                enemy.mind.left = 0;
            }

            return;
        };

        // Striking goes on until the blow finds nobody near.
        if enemy.mind.stage == Stage::Attack {
            return;
        }

        let away = enemy.position.distance(to);
        let next = if away <= range && enemy.mind.stage == Stage::Chase {
            Stage::Attack
        } else if away <= aggro {
            let clear = path::clear(&self.map, enemy.extent, enemy.position, to);

            enemy.mind.route = if clear {
                Vec::new()
            } else {
                path::route(&self.map, enemy.extent, enemy.position, to)
            };

            if clear || !enemy.mind.route.is_empty() {
                Stage::Chase
            } else {
                Stage::Idle
            }
        } else {
            if enemy.mind.stage == Stage::Chase {
                enemy.mind.target = Target::None;
            }

            Stage::Idle
        };

        if next != enemy.mind.stage {
            enemy.mind.stage = next;
            enemy.mind.count = 0;
            enemy.mind.left = 0;
        }
    }

    fn swing_at(&mut self, enemy: &mut Enemy, range: f32) {
        let Some(to) = self.target_at(enemy) else {
            enemy.mind.stage = Stage::Idle;

            return;
        };
        let reached = enemy.position.distance(to) <= range * REACH_SLACK;
        let damage = enemy.damage();

        enemy.facing_left = to.x < enemy.position.x;

        if enemy.species == Species::Archer {
            self.sound(Sfx::SkeletonAttack);

            let from = enemy.centre();
            let way = (to - from).normalize_or_zero();

            self.arena.scene.shots.push(Shot::hostile(
                ShotKind::BoneArrow,
                from,
                way * ARROW_SPEED,
                damage,
            ));
        } else if reached {
            self.sound(if enemy.species == Species::Demon {
                Sfx::DemonAttack
            } else {
                Sfx::SkeletonAttack
            });

            match enemy.mind.target {
                Target::Player(id) => {
                    self.hurt_player(id, damage);
                }
                Target::Animal(id) => self.hurt_animal(id, f32::from(damage)),
                Target::Structure(id) => self.hurt_structure(id, f32::from(damage)),
                Target::None => {}
            }
        }

        if !reached {
            enemy.mind.stage = Stage::Idle;
            enemy.mind.count = 0;
        }
    }

    pub(super) fn boar(&mut self, enemy: &mut Enemy, prey: Prey) {
        let undead = enemy.species == Species::UndeadBoar;
        let speed = enemy.mind.speed;

        enemy.mind.rest = enemy.mind.rest.saturating_sub(1);

        if enemy.mind.stage == Stage::Attack {
            self.charge(enemy, prey);

            return;
        }

        let aggro = if undead { UNDEAD_AGGRO } else { BOAR_AGGRO };

        if prey.gap <= aggro && enemy.mind.rest == 0 && !self.menu_open {
            let way = (prey.position - enemy.position).normalize_or_zero();

            enemy.mind.stage = Stage::Attack;
            enemy.mind.left = CHARGE_TICKS;
            enemy.mind.rest = enemy.mind.cooldown;
            enemy.mind.velocity = way * speed * CHARGE_SPEED;
            enemy.mind.struck = false;
            self.sound(if undead {
                Sfx::UndeadCharge
            } else {
                Sfx::BoarCharge
            });

            return;
        }

        self.roam(enemy, (120, 240), 60);
    }

    /// A charge hurts the player once; an undead boar's also what grows in the way.
    fn charge(&mut self, enemy: &mut Enemy, prey: Prey) {
        enemy.pose = Pose::Attack;
        enemy.mind.left = enemy.mind.left.saturating_sub(1);
        self.shift(enemy, enemy.mind.velocity);

        if !enemy.mind.struck && self.touches(enemy.shape(), prey.id) {
            enemy.mind.struck = true;
            self.hurt_player(prey.id, enemy.damage());
        }

        if enemy.species == Species::UndeadBoar {
            let shape = enemy.shape();
            let trampled: Vec<u32> = self
                .map
                .objects()
                .iter()
                .filter(|object| gather::breakable(object) && object.shape().meets(shape))
                .map(|object| object.id)
                .filter(|id| !enemy.mind.trampled.contains(id))
                .collect();

            for id in trampled {
                enemy.mind.trampled.push(id);
                self.wear_down(id, f32::from(enemy.damage()));
            }
        }

        if enemy.mind.left == 0 {
            enemy.mind.stage = Stage::Idle;
            enemy.mind.velocity = Vec2::ZERO;
            enemy.mind.trampled.clear();
        }
    }

    /// Lets a jump go on by a tick, `rate` times as fast as usual. Says whether it
    /// landed with this one.
    pub(super) fn leap(enemy: &mut Enemy, rate: f32, height: f32) -> bool {
        enemy.mind.progress = (enemy.mind.progress + rate).min(JUMP_TICKS);

        let share = enemy.mind.progress / JUMP_TICKS;

        enemy.position = enemy.mind.from.lerp(enemy.mind.goal, share);
        enemy.lift = arc(height, share);
        enemy.pose = Pose::Attack;

        if enemy.mind.progress < JUMP_TICKS {
            return false;
        }

        enemy.mind.stage = Stage::Idle;

        true
    }

    /// Starts a jump to a place, which flies over whatever is between.
    pub(super) fn take_off(enemy: &mut Enemy, to: Vec2) {
        enemy.mind.stage = Stage::Jump;
        enemy.mind.progress = 0.0;
        enemy.mind.from = enemy.position;
        enemy.mind.goal = to;
        enemy.facing_left = to.x < enemy.position.x;
    }

    pub(super) fn slime(&mut self, enemy: &mut Enemy, prey: Prey) {
        enemy.mind.rest = enemy.mind.rest.saturating_sub(1);

        if enemy.mind.stage == Stage::Jump {
            if Self::leap(enemy, 1.0, JUMP_HEIGHT) {
                self.sound(Sfx::SlimeLand);

                if self.touches(enemy.shape(), prey.id) {
                    self.hurt_player(prey.id, enemy.damage());
                }
            }

            return;
        }

        if enemy.mind.rest == 0 && prey.gap <= SLIME_AGGRO {
            Self::take_off(enemy, prey.position);
            self.sound(Sfx::SlimeJump);
            enemy.mind.left = enemy.mind.cooldown + self.rng.range(0, 30);
            enemy.mind.rest = enemy.mind.cooldown;

            return;
        }

        self.hop_about(enemy);
    }

    /// The idle walk of slimes: a second of drifting after a long wait.
    pub(super) fn hop_about(&mut self, enemy: &mut Enemy) {
        let speed = enemy.mind.speed;

        if enemy.mind.left == 0 {
            enemy.mind.left = 120 + self.rng.range(0, 120);
            enemy.mind.count = SLIME_WALK;
            enemy.mind.wander = vec2(
                self.rng.between(2.0 * speed, 4.0 * speed) * 0.1 * self.rng.step(),
                self.rng.between(2.0 * speed, 4.0 * speed) * 0.1 * self.rng.step(),
            );
        }

        enemy.mind.left -= 1;

        if enemy.mind.count > 0 {
            enemy.mind.count -= 1;
            self.drift(enemy, enemy.mind.wander, speed / 8.0);
        } else {
            self.drift(enemy, Vec2::ZERO, speed / 6.0);
        }
    }
}
