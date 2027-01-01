//! Enemies that keep their distance or stand where they are: thunder spirits,
//! watchers, spikes, wizrobs, floating skulls and the demon boss.

use crate::Sfx;
use crate::mask::Shape;
use glam::Vec2;

use super::ai::{Prey, Stage};
use super::{Beam, BeamKind, Blow, Enemy, Impact, Pose, Shot, ShotKind, Species, victims};
use crate::map::Area;
use crate::{Object, PlayerId, World, vec2};

const SPIRIT_WINDUP: i32 = 30;
/// Ticks of flash during which a dash hurts.
const DASH_FLASH: u16 = 8;
const DASHES: u32 = 3;
const DASH_SPREAD: f32 = 48.0;
/// Dashes the boss makes in each phase, and what a phase takes off its wait.
const BOSS_DASHES: u32 = 4;
const BOSS_HURRY: u32 = 60;
/// Percent per phase that the boss calls for help at a dash.
const HELP_PERCENT: u32 = 8;
/// Shares of health below which a boss is in its second and third phase.
const PHASES: [f32; 2] = [0.66, 0.33];
const WATCH_RANGE: f32 = 54.0;
/// Ticks a watcher charges in a dungeon, outdoors and with the thunder boss.
const CHARGE_DUNGEON: u32 = 210;
const CHARGE_OUTDOORS: u32 = 120;
const CHARGE_BOSS: u32 = 300;
const EYE: Vec2 = Vec2::new(0.0, -18.0);
/// Pixels between the points a watcher's gaze is tried at, and how far it goes.
const GAZE_STEP: f32 = 2.0;
const GAZE_REACH: f32 = 1500.0;
const SPIKE_REACH: f32 = 32.0;
const NATURAL_SPIKE_HARM: f32 = 3.0;
const TRAP_HARM: f32 = 2.0;
pub(super) const TRAP: &str = "objSpikes";
const WIZROB_RANGE: f32 = 192.0;
/// Degrees off the aim of each bolt of a wizrob.
const FAN: [f32; 5] = [-35.0, -15.0, 0.0, 15.0, 35.0];
const WIZROB_BOLT_SPEED: f32 = 4.0;
const WIZROB_HAND: Vec2 = Vec2::new(8.0, -16.0);
const BURST_BOLTS: u32 = 10;
const BURST_MORE: u32 = 5;
const BURST_THRESHOLDS: [f32; 3] = [0.75, 0.5, 0.25];
const BURST_GAP: u32 = 30;
const BURST_SPREAD: f32 = 40.0;
const BURST_SPEED: (f32, f32) = (0.75, 2.25);
const SKULL_MOUTH: Vec2 = Vec2::new(0.0, -30.0);
const SKULL_FIRES: u8 = 6;
const FLING_FRICTION: f32 = 0.1;
/// Ticks between two yells of the demon boss.
pub(super) const FIRST_YELL: u32 = 600;
const DEMON_SKULLS: (u32, u32) = (1, 2);
const DEMON_MOUTH: Vec2 = Vec2::new(10.0, -20.0);
const FLING: (f32, f32) = (2.0, 5.0);
const FLING_SPREAD: f32 = 30.0;
/// What is flung stays this far inside the room.
const FLING_INSET: f32 = 18.0;
const DEMON_PACE: f32 = 0.01;

/// The loops of the electric spikes in the ancient tomb, from the room's corner.
pub(super) const LOOPS: [&[(f32, f32)]; 4] = [
    &[
        (824.0, 904.0),
        (904.0, 904.0),
        (904.0, 808.0),
        (824.0, 808.0),
    ],
    &[
        (904.0, 808.0),
        (824.0, 808.0),
        (824.0, 904.0),
        (904.0, 904.0),
    ],
    &[
        (888.0, 696.0),
        (888.0, 616.0),
        (808.0, 616.0),
        (808.0, 696.0),
        (840.0, 696.0),
        (840.0, 712.0),
        (856.0, 712.0),
        (856.0, 696.0),
    ],
    &[
        (808.0, 696.0),
        (840.0, 696.0),
        (840.0, 712.0),
        (856.0, 712.0),
        (856.0, 696.0),
        (888.0, 696.0),
        (888.0, 616.0),
        (808.0, 616.0),
    ],
];

/// A third of health gone is a phase on, from one.
pub(super) fn phase(enemy: &Enemy) -> u32 {
    let share = enemy.health / enemy.max_health;

    1 + PHASES.iter().filter(|&&below| share <= below).count() as u32
}

/// Moves a number towards another by at most a step.
fn towards(from: Vec2, to: Vec2, step: f32) -> Vec2 {
    vec2(
        crate::player::approach(from.x, to.x, step),
        crate::player::approach(from.y, to.y, step),
    )
}

impl World {
    /// The part of a dungeon an enemy is in, where its marker is its middle.
    fn middle_of_zone(enemy: &Enemy) -> Option<Vec2> {
        enemy.zone.map(|zone| (zone.min + zone.max) * 0.5)
    }

    /// Winds up, dashes at the prey and then about the room; the boss also calls
    /// for help.
    pub(super) fn spirit(&mut self, enemy: &mut Enemy, prey: Prey) {
        let boss = enemy.species == Species::ThunderBoss;
        let Some(middle) = Self::middle_of_zone(enemy) else {
            return;
        };

        if enemy.mind.left == 0 {
            let phase = phase(enemy);

            enemy.mind.left = if boss {
                enemy.mind.cooldown.saturating_sub(BOSS_HURRY * phase)
            } else {
                enemy.mind.cooldown
            };
            enemy.mind.count = SPIRIT_WINDUP;
            enemy.mind.goal = prey.position;
            enemy.mind.rest = if boss { BOSS_DASHES * phase } else { DASHES };
            enemy.mind.third = 0;
            enemy.mind.struck = false;
            self.sound(Sfx::SpiritDash);
        }

        enemy.mind.left = enemy.mind.left.saturating_sub(1);

        if enemy.mind.count > 0 {
            enemy.mind.count -= 1;
            enemy.pose = Pose::Windup;

            if enemy.mind.count < 5 {
                enemy.flash = DASH_FLASH;
            }
        } else {
            let step = enemy.position.distance(enemy.mind.goal) / 4.0;

            enemy.position = towards(enemy.position, enemy.mind.goal, step);
            enemy.pose = if step > 1.0 { Pose::Attack } else { Pose::Idle };

            if enemy.flash == 0 && enemy.mind.rest > 0 {
                enemy.mind.rest -= 1;
                enemy.mind.goal = middle
                    + vec2(
                        self.rng.between(-DASH_SPREAD, DASH_SPREAD),
                        self.rng.between(-DASH_SPREAD, DASH_SPREAD),
                    );
                enemy.flash = DASH_FLASH;
                enemy.mind.struck = false;
                self.sound(Sfx::SpiritRecoil);

                if boss {
                    self.call_help(enemy);
                }
            }
        }

        if enemy.flash > 0
            && enemy.mind.rest > 0
            && !enemy.mind.struck
            && self.touches(enemy.shape(), prey.id)
            && self.hurt_player(prey.id, enemy.damage())
        {
            enemy.mind.struck = true;
        }
    }

    fn call_help(&mut self, enemy: &mut Enemy) {
        let phase = phase(enemy);

        if phase < 2 || enemy.mind.third * 2 >= 3 * phase || !self.rng.percent(HELP_PERCENT * phase)
        {
            return;
        }

        enemy.mind.third += 1;

        let species = if self.rng.percent(50) {
            Species::Watcher
        } else {
            Species::ThunderSpirit
        };

        self.summon(species, enemy.position, enemy.zone)
            .mind
            .always_on = true;
    }

    /// Charges while somebody is to be seen, then burns along its gaze, which
    /// follows.
    pub(super) fn watcher(&mut self, enemy: &mut Enemy, prey: Prey) {
        let powered = enemy.mind.always_on
            || enemy
                .instance
                .is_none_or(|instance| !self.arena.stilled.contains(&instance));
        let seen = enemy.zone.is_some() || prey.gap <= WATCH_RANGE;

        if !powered || !seen {
            enemy.mind.clock = 0;
            enemy.charge = 0.0;
            enemy.pose = Pose::Idle;

            return;
        }

        let charge = match enemy.zone {
            None => CHARGE_OUTDOORS,
            Some(zone) if self.in_boss_area(zone) => CHARGE_BOSS,
            Some(_) => CHARGE_DUNGEON,
        };

        enemy.charge = (enemy.mind.clock as f32 / charge as f32).min(1.0);

        if enemy.mind.clock < charge {
            enemy.pose = Pose::Windup;

            return;
        }

        enemy.mind.clock = charge;

        if enemy.pose != Pose::Attack {
            self.sound(Sfx::WatcherFired);
        }

        enemy.pose = Pose::Attack;
        self.gaze(enemy, prey);
    }

    /// Whether what a watcher's gaze cannot pass stands at a point.
    fn stops_gaze(&self, at: Vec2, outdoors: bool) -> Option<&Object> {
        self.map.objects().iter().find(|object| {
            (object.solid && !crate::dungeon::lets_through(object)
                || outdoors && (object.structure.is_some() || crate::gather::breakable(object)))
                && object.shape().contains(at)
        })
    }

    fn gaze(&mut self, enemy: &Enemy, prey: Prey) {
        let from = enemy.position + EYE;
        let way = (prey.position + self.middle - from).normalize_or_zero();
        let outdoors = enemy.zone.is_none();
        let mut to = from;
        let mut struck = None;

        for step in 1..=(GAZE_REACH / GAZE_STEP) as u32 {
            to = from + way * (step as f32 * GAZE_STEP);

            if self.stops_gaze(to, outdoors).is_some() {
                break;
            }

            if let Some(id) = self.player_at(to) {
                struck = Some(id);

                break;
            }

            if self
                .map
                .objects()
                .iter()
                .any(|object| victims::is_animal(object) && object.area().contains(to))
            {
                break;
            }
        }

        if let Some(id) = struck {
            self.hurt_player(id, enemy.damage());
        }

        self.arena.impacts.push(Impact::Gaze { from, to });
        self.arena.scene.beams.push(Beam {
            kind: BeamKind::Watcher,
            from,
            to,
            ticks: 2,
        });
    }

    fn player_at(&self, point: Vec2) -> Option<PlayerId> {
        self.players
            .iter()
            .filter(|(_, player)| player.fighter.dead == 0)
            .find(|(_, player)| self.body.at(player.position).contains(point))
            .map(|(&id, _)| id)
    }

    /// Electric spikes walk their loop and hurt by touch.
    pub(super) fn circle(&mut self, enemy: &mut Enemy, prey: Prey) {
        const PACE: f32 = 1.2;

        if let Some((number, corner, next)) = enemy.mind.circuit {
            let points = LOOPS[number];
            let target = corner + Vec2::from(points[next % points.len()]);
            let away = target - enemy.position;

            if away.length() <= PACE {
                enemy.position = target;
                enemy.mind.circuit = Some((number, corner, (next + 1) % points.len()));
            } else {
                enemy.position += away.normalize() * PACE;
            }

            enemy.pose = Pose::Walk;
        }

        if self.touches(enemy.shape(), prey.id) {
            self.hurt_player(prey.id, enemy.damage());
        }
    }

    /// Natural spikes rise under a player, traps under what is not one. Both hurt
    /// what touches them every tick they are up.
    pub(super) fn spring_traps(&mut self) {
        for index in 0..self.arena.scene.enemies.len() {
            let spikes = &self.arena.scene.enemies[index];

            if spikes.species != Species::Spikes || !spikes.alive() {
                continue;
            }

            let (area, damage) = (spikes.area(), spikes.damage());
            let raised = self
                .players
                .values()
                .any(|player| area.gap(self.body.at(player.position)) <= SPIKE_REACH);

            if raised && self.arena.scene.enemies[index].pose != Pose::Attack {
                self.sound(Sfx::Spikes);
            }

            self.arena.scene.enemies[index].pose = if raised { Pose::Attack } else { Pose::Idle };

            if !raised {
                continue;
            }

            let players: Vec<PlayerId> = self
                .players
                .keys()
                .copied()
                .filter(|&id| self.touches(Shape::solid(area), id))
                .collect();

            for id in players {
                self.hurt_player(id, damage);
            }

            self.prick(area, NATURAL_SPIKE_HARM);
        }

        let traps: Vec<(u32, Area, u8)> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == TRAP && object.structure.is_some())
            .map(|object| (object.id, object.area(), object.frame))
            .collect();

        for (id, area, frame) in traps {
            let raised = self.arena.scene.enemies.iter().any(|enemy| {
                enemy.species != Species::Spikes && enemy.area().gap(area) <= SPIKE_REACH
            });

            if u8::from(raised) != frame {
                if raised {
                    self.sound(Sfx::Spikes);
                }

                self.switch(id, u8::from(raised));
            }

            if raised {
                self.prick(area, TRAP_HARM);
            }
        }
    }

    /// Hurts the enemies and animals standing on spikes.
    fn prick(&mut self, area: Area, harm: f32) {
        for index in 0..self.arena.scene.enemies.len() {
            let enemy = &self.arena.scene.enemies[index];

            if enemy.species != Species::Spikes && enemy.shape().overlaps(area) {
                self.damage_enemy(index, harm, Blow::NOBODY);
            }
        }

        let animals: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| victims::is_animal(object) && object.area().overlaps(area))
            .map(|object| object.id)
            .collect();

        for id in animals {
            self.hurt_animal(id, harm);
        }
    }

    pub(super) fn wizrob(&mut self, enemy: &mut Enemy, prey: Prey) {
        enemy.mind.rest = enemy.mind.rest.saturating_sub(1);
        self.roam(enemy, (180, 360), 60);

        if enemy.mind.rest > 0 || prey.gap > WIZROB_RANGE {
            return;
        }

        enemy.mind.rest = enemy.mind.cooldown;
        enemy.facing_left = prey.position.x < enemy.position.x;
        enemy.pose = Pose::Attack;

        let side = if enemy.facing_left { -1.0 } else { 1.0 };
        let from = enemy.position + vec2(WIZROB_HAND.x * side, WIZROB_HAND.y);
        let way = (prey.position - from).normalize_or_zero();

        self.sound(Sfx::IceBolt);

        for degrees in FAN {
            let turned = Vec2::from_angle(degrees.to_radians()).rotate(way);

            self.arena.scene.shots.push(Shot::hostile(
                ShotKind::IceBolt,
                from,
                turned * WIZROB_BOLT_SPEED,
                enemy.damage(),
            ));
        }
    }

    pub(super) fn wizrob_boss(&mut self, enemy: &mut Enemy, prey: Prey) {
        enemy.mind.rest = enemy.mind.rest.saturating_sub(1);

        if enemy.mind.rest == 0 {
            let share = enemy.health / enemy.max_health;
            let passed = BURST_THRESHOLDS
                .iter()
                .filter(|&&below| share <= below)
                .count() as u32;

            enemy.mind.rest = enemy.mind.cooldown;
            enemy.mind.timers = [BURST_BOLTS + BURST_MORE * passed, 0, 0];
        }

        let [left, wait, _] = enemy.mind.timers;

        if left > 0 {
            if wait > 0 {
                enemy.mind.timers[1] = wait - 1;
            } else {
                let from = enemy.centre();
                let aim = (prey.position - from).normalize_or_zero();
                let turn = self.rng.between(-BURST_SPREAD, BURST_SPREAD).to_radians();
                let speed = self.rng.between(BURST_SPEED.0, BURST_SPEED.1);

                self.sound(Sfx::IceBolt);

                self.arena.scene.shots.push(Shot::hostile(
                    ShotKind::IceBolt,
                    from,
                    Vec2::from_angle(turn).rotate(aim) * speed,
                    enemy.damage(),
                ));
                enemy.mind.timers = [left - 1, self.rng.range(0, BURST_GAP), 0];
            }
        }

        self.roam(enemy, (60, 180), 60);

        if left > 0 {
            enemy.pose = Pose::Attack;
        }
    }

    /// Drifts over everything and spits six fireballs around itself.
    pub(super) fn skull(&mut self, enemy: &mut Enemy, prey: Prey) {
        enemy.mind.rest = enemy.mind.rest.saturating_sub(1);

        let flung = enemy.mind.from;

        if enemy.mind.struck {
            let pace = flung.length() - FLING_FRICTION;

            self.shift(enemy, flung);

            if let Some(zone) = enemy.zone {
                enemy.position = enemy
                    .position
                    .clamp(zone.min + FLING_INSET, zone.max - FLING_INSET);
            }

            enemy.mind.from = flung.normalize_or_zero() * pace.max(0.0);
            enemy.mind.struck = pace > 0.0;
        } else {
            self.roam(enemy, (180, 360), 60);
        }

        if enemy.mind.rest > 0 || prey.gap > WIZROB_RANGE {
            return;
        }

        enemy.mind.rest = enemy.mind.cooldown;

        let from = enemy.position + SKULL_MOUTH;

        for number in 0..SKULL_FIRES {
            let turn = std::f32::consts::TAU * f32::from(number) / f32::from(SKULL_FIRES);

            self.sounds.push(Sfx::Fireball);
            self.arena.scene.shots.push(Shot::enemy_fire(from, turn));
        }
    }

    /// Barely moves and never strikes: its yell calls skulls and demons.
    pub(super) fn demon_boss(&mut self, enemy: &mut Enemy, prey: Prey) {
        enemy.mind.left = enemy.mind.left.saturating_sub(1);

        if enemy.mind.left == 0 {
            enemy.mind.left = self.rng.range(30, 120);

            let turn = self.rng.between(0.0, std::f32::consts::TAU);

            enemy.mind.goal = Vec2::from_angle(turn) * DEMON_PACE;
        }

        self.shift(enemy, enemy.mind.goal);
        enemy.pose = Pose::Walk;
        enemy.mind.rest = enemy.mind.rest.saturating_sub(1);

        if enemy.mind.rest > 0 {
            return;
        }

        enemy.mind.rest = FIRST_YELL;
        enemy.pose = Pose::Attack;
        self.sound(Sfx::DemonYell);

        let side = if prey.position.x < enemy.position.x {
            -1.0
        } else {
            1.0
        };
        let mouth = enemy.position + vec2(DEMON_MOUTH.x * side, DEMON_MOUTH.y);

        for _ in 0..self.rng.range(DEMON_SKULLS.0, DEMON_SKULLS.1) {
            let turn = self.rng.between(-FLING_SPREAD, FLING_SPREAD).to_radians();
            let way = (prey.position - mouth).normalize_or_zero();
            let push = Vec2::from_angle(turn).rotate(way) * self.rng.between(FLING.0, FLING.1);
            let skull = self.summon(Species::FloatingSkull, mouth, enemy.zone);

            skull.mind.from = push;
            skull.mind.struck = true;
        }

        if enemy.health <= enemy.max_health * 0.5 {
            let below = enemy.position + vec2(0.0, DEMON_MOUTH.y);

            self.summon(Species::Demon, below, enemy.zone);
        }
    }

    /// Lies until its time is up, then bursts.
    pub(super) fn crystal(&mut self, enemy: &mut Enemy) {
        if Self::land_crystal(enemy) || enemy.mind.clock <= enemy.mind.left {
            return;
        }

        enemy.mind.stage = Stage::Attack;
        // It goes to pieces as a rock does, and bursts.
        self.sound(Sfx::RockDown);
        self.sound(Sfx::CrystalBurst);

        let shards = self.rng.range(6, 10);
        let offset = self.rng.between(-35.0, 35.0);

        for number in 0..=shards {
            let degrees =
                360.0 * number as f32 / shards as f32 + offset + self.rng.between(-3.0, 3.0);

            self.arena
                .scene
                .shots
                .push(Shot::toxin(enemy.position, degrees.to_radians()));
        }
    }
}
