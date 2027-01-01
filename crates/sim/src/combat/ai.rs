//! How each kind of enemy behaves. Ranges, speeds and timings the game's code did not
//! tell are guesses.

use glam::Vec2;

use super::{Beam, BeamKind, Blow, Enemy, Pose, Shot, ShotKind, Species, Weapon, path};
use crate::helpers::blocked;
use crate::map::Area;
use crate::{PlayerId, World, vec2};

/// Outdoors enemies sleep while no player is this near.
const AWAKE: f32 = 320.0;
/// How near a player has to be for walkers to go after them.
const AGGRO: f32 = 96.0;
const ARCHER_AGGRO: f32 = 100.0;
/// How near casters and turrets need a player.
const CAST_RANGE: f32 = 192.0;
const WATCH_RANGE: f32 = 175.0;
const MELEE_RANGE: f32 = 24.0;
const BOSS_MELEE_RANGE: f32 = 48.0;
const ARCHER_RANGE: f32 = 50.0;
/// A blow still lands this much further than where it was started.
const REACH_SLACK: f32 = 1.5;
const ATTACK_WINDUP: u16 = 30;
const ATTACK_TICKS: u16 = 12;
const REPATH_TICKS: u16 = 30;
const WANDER_TICKS: (u32, u32) = (15, 45);
const WANDER_RANGE: u32 = 32;
/// Idle walking is this share of the speed of a chase.
const WANDER_PACE: f32 = 0.5;
const ARROW_SPEED: f32 = 5.0;
const SLIME_WINDUP: u16 = 20;
const LEAP_TICKS: u16 = 30;
const SPIRIT_WINDUP: u16 = 30;
const DASHES: u8 = 3;
/// Dashes added with each phase of the boss.
const PHASE_DASHES: u8 = 2;
const DASH_SPREAD: u32 = 48;
const DASH_TICKS: u16 = 20;
const DASH_PAUSE: u16 = 8;
/// Percent per phase and dash that the boss calls for help.
const HELP_PERCENT: u32 = 8;
const PHASES: [f32; 2] = [0.66, 0.33];
const WATCH_WINDUP: u16 = 60;
const BEAM_TICKS: u16 = 15;
const WIZROB_WINDUP: u16 = 60;
/// Degrees off the aim of each bolt of a wizrob.
const FAN: [f32; 5] = [0.0, 15.0, -15.0, 35.0, -35.0];
const WIZROB_BOLT_SPEED: f32 = 4.0;
const BURST_BOLTS: u8 = 10;
const BURST_MORE: u8 = 5;
const BURST_THRESHOLDS: [f32; 3] = [0.75, 0.5, 0.25];
const BURST_GAP: u16 = 30;
const BURST_SPREAD: u32 = 80;
/// Speed of a boss bolt in hundredths of a pixel per tick.
const BURST_SPEED: (u32, u32) = (75, 225);
const REAIM_TICKS: (u32, u32) = (30, 120);
const SUMMON_TICKS: u16 = 600;
const SKULLS_SUMMONED: u8 = 2;
/// Hundredths of a pixel per tick a summoned skull is flung with.
const FLING: (u32, u32) = (200, 500);
const FLING_SPREAD: u32 = 60;
const FLING_FRICTION: f32 = 0.1;
const SPIKE_SHOWN: u16 = 30;

/// The loops of the electric spikes in the ancient tomb, from the room's corner.
const LOOPS: [&[(f32, f32)]; 4] = [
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Wait,
    Chase,
    Windup,
    Strike,
    Leap,
    Pause,
    Burst,
}

/// What an enemy remembers between ticks.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Mind {
    stage: Stage,
    /// Ticks left of the stage.
    left: u16,
    /// Ticks until the next attack.
    rest: u16,
    goal: Vec2,
    /// What is left of being flung.
    push: Vec2,
    route: Vec<Vec2>,
    repath: u16,
    /// Dashes or bolts left of an attack.
    count: u8,
    /// Whether the attack under way has hurt somebody.
    struck: bool,
    /// The loop walked, its corner and the next point.
    circuit: Option<(usize, Vec2, usize)>,
    summon: u16,
    pub(super) poisoner: Option<PlayerId>,
}

impl Mind {
    pub(super) fn new(species: Species, position: Vec2) -> Self {
        let cooldown = species.stats().cooldown;
        // These start with their first attack half way along.
        let rest = match species {
            Species::ThunderBoss | Species::FloatingSkull => cooldown / 2,
            _ => 0,
        };

        Self {
            goal: position,
            rest,
            summon: SUMMON_TICKS,
            ..Self::default()
        }
    }

    /// Puts electric spikes on the loop that starts where they stand.
    pub(super) fn follow_path(&mut self, species: Species, local: Vec2, corner: Vec2) {
        if species != Species::ElectricSpikes {
            return;
        }

        self.circuit = LOOPS
            .iter()
            .position(|points| Vec2::from(points[0]) == local)
            .map(|number| (number, corner, 1));
    }
}

/// A player an enemy can go after.
#[derive(Clone, Copy)]
struct Prey {
    id: PlayerId,
    position: Vec2,
    distance: f32,
}

impl World {
    fn prey(&self, enemy: &Enemy) -> Option<Prey> {
        self.players
            .iter()
            .filter(|(_, player)| player.fighter.dead == 0)
            .filter(|(_, player)| match enemy.zone {
                Some(zone) => zone.contains(player.position),
                None => self.outdoors(player.position),
            })
            .map(|(&id, player)| Prey {
                id,
                position: player.position,
                distance: player.position.distance(enemy.position),
            })
            .filter(|prey| enemy.zone.is_some() || prey.distance <= AWAKE)
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
    }

    /// Whether the enemy's box touches a player's.
    fn touches(&self, area: Area, player: PlayerId) -> bool {
        self.players
            .get(&player)
            .is_some_and(|player| self.body.at(player.position).overlaps(area))
    }

    /// Spike traps hurt whatever walks onto them and then rest.
    fn spring_traps(&mut self) {
        for index in 0..self.arena.scene.enemies.len() {
            let trap = &mut self.arena.scene.enemies[index];

            if trap.species != Species::Spikes || !trap.alive() {
                continue;
            }

            trap.mind.rest = trap.mind.rest.saturating_sub(1);
            trap.mind.left = trap.mind.left.saturating_sub(1);

            if trap.mind.left == 0 {
                trap.pose = Pose::Idle;
            }

            if trap.mind.rest > 0 {
                continue;
            }

            let area = trap.area();
            let stats = trap.species.stats();
            let players: Vec<PlayerId> = self
                .players
                .keys()
                .copied()
                .filter(|&id| self.touches(area, id))
                .collect();
            let enemies: Vec<usize> = (0..self.arena.scene.enemies.len())
                .filter(|&other| {
                    let enemy = &self.arena.scene.enemies[other];

                    enemy.species != Species::Spikes && enemy.alive() && enemy.area().overlaps(area)
                })
                .collect();

            if players.is_empty() && enemies.is_empty() {
                continue;
            }

            for id in players {
                self.hurt_player(id, stats.damage);
            }

            for other in enemies {
                let blow = Blow {
                    weapon: Weapon::Other,
                    by: None,
                };

                self.damage_enemy(other, f32::from(stats.damage), blow);
            }

            let trap = &mut self.arena.scene.enemies[index];

            trap.mind.rest = stats.cooldown;
            trap.mind.left = SPIKE_SHOWN;
            trap.pose = Pose::Attack;
        }
    }

    pub(super) fn think(&mut self) {
        self.spring_traps();

        // Whoever is summoned meanwhile lands in the emptied list.
        let mut enemies = std::mem::take(&mut self.arena.scene.enemies);

        for enemy in &mut enemies {
            if enemy.alive() && enemy.species != Species::Spikes {
                self.animate(enemy);
            }
        }

        enemies.append(&mut self.arena.scene.enemies);
        self.arena.scene.enemies = enemies;
    }

    fn animate(&mut self, enemy: &mut Enemy) {
        enemy.flash = enemy.flash.saturating_sub(1);
        enemy.burning = enemy.burning.saturating_sub(1);
        self.suffer_venom(enemy);

        if enemy.frozen > 0 {
            enemy.frozen -= 1;
            enemy.pose = Pose::Idle;

            return;
        }

        if enemy
            .instance
            .is_some_and(|instance| self.arena.stilled.contains(&instance))
        {
            enemy.pose = Pose::Idle;

            return;
        }

        let Some(prey) = self.prey(enemy) else {
            return;
        };

        enemy.mind.rest = enemy.mind.rest.saturating_sub(1);
        enemy.mind.left = enemy.mind.left.saturating_sub(1);

        match enemy.species {
            Species::Skeleton | Species::Boar | Species::UndeadBoar | Species::Demon => {
                self.walker(enemy, prey, MELEE_RANGE, AGGRO);
            }
            Species::Archer => self.walker(enemy, prey, ARCHER_RANGE, ARCHER_AGGRO),
            Species::Slime => self.slime(enemy, prey),
            Species::ThunderSpirit | Species::ThunderBoss => self.spirit(enemy, prey),
            Species::Watcher => self.watcher(enemy, prey),
            Species::ElectricSpikes => self.circle(enemy, prey),
            Species::Wizrob => self.wizrob(enemy, prey),
            Species::WizrobBoss => self.wizrob_boss(enemy, prey),
            Species::FloatingSkull => self.skull(enemy, prey),
            Species::DemonBoss => self.demon_boss(enemy, prey),
            Species::Spikes => {}
        }
    }

    fn suffer_venom(&mut self, enemy: &mut Enemy) {
        /// Ticks between two bites of venom, and what each takes.
        const BITE: (u16, f32) = (20, 0.6);

        if enemy.poisoned == 0 {
            return;
        }

        enemy.poisoned -= 1;

        if enemy.poisoned.is_multiple_of(BITE.0) {
            enemy.health -= BITE.1;

            if !enemy.alive() {
                let blow = Blow {
                    weapon: Weapon::Other,
                    by: enemy.mind.poisoner,
                };

                self.arena.fallen.push((enemy.id, blow));
            }
        }
    }

    /// Moves by `delta` unless something solid or water is in the way.
    fn shift(&self, enemy: &mut Enemy, delta: Vec2) {
        let from = enemy.position;

        enemy.position = blocked(&self.map, enemy.extent, from, from + delta);

        if delta.x != 0.0 {
            enemy.facing_left = delta.x < 0.0;
        }
    }

    fn pace(&mut self, enemy: &Enemy) -> f32 {
        let (slow, fast) = enemy.species.stats().speed;
        // Which of the two depends on the individual, not on the moment.
        let share = (enemy.id % 5) as f32 / 4.0;

        slow + (fast - slow) * share
    }

    fn wander(&mut self, enemy: &mut Enemy) {
        if enemy.mind.left == 0 {
            let span = 2 * WANDER_RANGE;
            let offset = vec2(
                self.rng.range(0, span) as f32,
                self.rng.range(0, span) as f32,
            ) - Vec2::splat(WANDER_RANGE as f32);

            // Half the time it just stands.
            enemy.mind.goal = enemy.position
                + if self.rng.percent(50) {
                    offset
                } else {
                    Vec2::ZERO
                };
            enemy.mind.left = self.rng.range(WANDER_TICKS.0, WANDER_TICKS.1) as u16;
        }

        let away = enemy.mind.goal - enemy.position;
        let pace = self.pace(enemy) * WANDER_PACE;

        if away.length() > pace {
            self.shift(enemy, away.normalize() * pace);
            enemy.pose = Pose::Walk;
        } else {
            enemy.pose = Pose::Idle;
        }
    }

    /// Goes after the prey, around what is in the way.
    fn follow(&mut self, enemy: &mut Enemy, to: Vec2) {
        enemy.mind.repath = enemy.mind.repath.saturating_sub(1);

        if enemy.mind.repath == 0 {
            enemy.mind.repath = REPATH_TICKS;
            enemy.mind.route = if path::clear(&self.map, enemy.extent, enemy.position, to) {
                Vec::new()
            } else {
                path::route(&self.map, enemy.extent, enemy.position, to)
            };
        }

        let pace = self.pace(enemy);

        while enemy
            .mind
            .route
            .last()
            .is_some_and(|next| next.distance(enemy.position) <= pace)
        {
            enemy.mind.route.pop();
        }

        let next = enemy.mind.route.last().copied().unwrap_or(to);

        self.shift(enemy, (next - enemy.position).normalize_or_zero() * pace);
        enemy.pose = Pose::Walk;
    }

    /// Wanders, chases and strikes: skeletons, demons and boars up close, archers
    /// from a distance.
    fn walker(&mut self, enemy: &mut Enemy, prey: Prey, range: f32, aggro: f32) {
        let stats = enemy.species.stats();

        match enemy.mind.stage {
            Stage::Wait if prey.distance <= aggro => enemy.mind.stage = Stage::Chase,
            Stage::Wait => self.wander(enemy),
            Stage::Chase if prey.distance > aggro * 2.0 => enemy.mind.stage = Stage::Wait,
            Stage::Chase if prey.distance > range => self.follow(enemy, prey.position),
            Stage::Chase => {
                enemy.facing_left = prey.position.x < enemy.position.x;
                enemy.pose = Pose::Idle;

                if enemy.mind.rest == 0 {
                    enemy.mind.stage = Stage::Windup;
                    enemy.mind.left = ATTACK_WINDUP;
                }
            }
            Stage::Windup => {
                enemy.pose = Pose::Windup;

                if enemy.mind.left > 0 {
                    return;
                }

                if enemy.species == Species::Archer {
                    self.shoot_at(enemy, prey.position, ShotKind::BoneArrow, ARROW_SPEED);
                } else if prey.distance <= range * REACH_SLACK {
                    self.hurt_player(prey.id, stats.damage);
                }

                enemy.mind.stage = Stage::Strike;
                enemy.mind.left = ATTACK_TICKS;
                enemy.mind.rest = stats.cooldown;
            }
            _ => {
                enemy.pose = Pose::Attack;

                if enemy.mind.left == 0 {
                    enemy.mind.stage = Stage::Chase;
                }
            }
        }
    }

    /// An enemy's shot from its middle towards a point.
    fn shoot_at(&mut self, enemy: &Enemy, target: Vec2, kind: ShotKind, speed: f32) {
        let from = enemy.centre();
        let way = (target - from).normalize_or_zero();

        self.shoot_along(enemy, way, kind, speed);
    }

    fn shoot_along(&mut self, enemy: &Enemy, way: Vec2, kind: ShotKind, speed: f32) {
        let stats = enemy.species.stats();
        let shot = Shot::hostile(kind, enemy.centre(), way * speed, stats.damage);

        self.arena.scene.shots.push(shot);
    }

    fn slime(&mut self, enemy: &mut Enemy, prey: Prey) {
        match enemy.mind.stage {
            Stage::Wait if prey.distance <= AGGRO && enemy.mind.rest == 0 => {
                enemy.mind.stage = Stage::Windup;
                enemy.mind.left = SLIME_WINDUP;
            }
            Stage::Wait => self.wander(enemy),
            Stage::Windup => {
                enemy.pose = Pose::Windup;

                if enemy.mind.left == 0 {
                    enemy.mind.stage = Stage::Leap;
                    enemy.mind.left = LEAP_TICKS;
                    enemy.mind.goal =
                        (prey.position - enemy.position).normalize_or_zero() * self.pace(enemy);
                    enemy.mind.struck = false;
                }
            }
            _ => {
                enemy.pose = Pose::Attack;

                let step = enemy.mind.goal;

                self.shift(enemy, step);
                self.sting(enemy, prey);

                if enemy.mind.left == 0 {
                    enemy.mind.stage = Stage::Wait;
                    enemy.mind.rest = enemy.species.stats().cooldown;
                    enemy.mind.goal = enemy.position;
                }
            }
        }
    }

    /// Hurts on contact, once for each attack.
    fn sting(&mut self, enemy: &mut Enemy, prey: Prey) {
        if !enemy.mind.struck && self.touches(enemy.area(), prey.id) {
            enemy.mind.struck = true;
            self.hurt_player(prey.id, enemy.species.stats().damage);
        }
    }

    /// Which third of its health a boss is in, from zero.
    fn phase(enemy: &Enemy) -> u8 {
        let share = enemy.health / enemy.max_health;

        PHASES.iter().filter(|&&below| share < below).count() as u8
    }

    /// Winds up and dashes about the prey; the boss also calls for help.
    fn spirit(&mut self, enemy: &mut Enemy, prey: Prey) {
        let boss = enemy.species == Species::ThunderBoss;

        match enemy.mind.stage {
            Stage::Wait => {
                enemy.pose = Pose::Idle;

                if enemy.mind.rest == 0 && (enemy.zone.is_some() || prey.distance <= CAST_RANGE) {
                    enemy.mind.stage = Stage::Windup;
                    enemy.mind.left = SPIRIT_WINDUP;
                }
            }
            Stage::Windup => {
                enemy.pose = Pose::Windup;

                if enemy.mind.left == 0 {
                    let phase = if boss { Self::phase(enemy) } else { 0 };

                    enemy.mind.count = DASHES + phase * PHASE_DASHES;
                    self.dash(enemy, prey);
                }
            }
            Stage::Leap => {
                enemy.pose = Pose::Attack;

                let away = enemy.mind.goal - enemy.position;

                self.shift(enemy, away * 0.25);
                self.sting(enemy, prey);

                if enemy.mind.left == 0 {
                    enemy.mind.stage = Stage::Pause;
                    enemy.mind.left = DASH_PAUSE;
                }
            }
            _ => {
                enemy.pose = Pose::Idle;

                if enemy.mind.left > 0 {
                    return;
                }

                enemy.mind.count = enemy.mind.count.saturating_sub(1);

                if enemy.mind.count == 0 {
                    enemy.mind.stage = Stage::Wait;
                    enemy.mind.rest = enemy.species.stats().cooldown;
                } else {
                    self.dash(enemy, prey);
                }
            }
        }
    }

    fn dash(&mut self, enemy: &mut Enemy, prey: Prey) {
        let offset = vec2(
            self.rng.range(0, 2 * DASH_SPREAD) as f32,
            self.rng.range(0, 2 * DASH_SPREAD) as f32,
        ) - Vec2::splat(DASH_SPREAD as f32);

        enemy.mind.stage = Stage::Leap;
        enemy.mind.left = DASH_TICKS;
        enemy.mind.goal = prey.position + offset;
        enemy.mind.struck = false;

        let phase = u32::from(Self::phase(enemy));

        if enemy.species == Species::ThunderBoss && self.rng.percent(HELP_PERCENT * phase) {
            let helper = if self.rng.percent(50) {
                Species::ThunderSpirit
            } else {
                Species::Watcher
            };

            if let Some(zone) = enemy.zone {
                let size = (zone.max - zone.min).as_uvec2();
                let at = zone.min
                    + vec2(
                        self.rng.range(0, size.x) as f32,
                        self.rng.range(0, size.y) as f32,
                    );

                if !self.map.obstructed(enemy.extent, enemy.position, at) {
                    self.summon(helper, at, Some(zone), Vec2::ZERO);
                }
            }
        }
    }

    /// Adds an enemy that a boss calls, flung with `push`.
    fn summon(&mut self, species: Species, position: Vec2, zone: Option<Area>, push: Vec2) {
        let mut enemy = self.enemy_at(species, position);

        enemy.zone = zone;
        enemy.mind.push = push;
        self.arena.scene.enemies.push(enemy);
    }

    fn watcher(&mut self, enemy: &mut Enemy, prey: Prey) {
        match enemy.mind.stage {
            Stage::Windup => {
                enemy.pose = Pose::Windup;

                // The aim is fixed half way through, which leaves time to step aside.
                if enemy.mind.left > WATCH_WINDUP / 2 {
                    enemy.mind.goal = prey.position;
                } else if enemy.mind.left == 0 {
                    self.fire_beam(enemy);
                    enemy.mind.stage = Stage::Wait;
                    enemy.mind.rest = enemy.species.stats().cooldown;
                }
            }
            _ => {
                enemy.pose = Pose::Idle;

                if enemy.mind.rest == 0 && prey.distance <= WATCH_RANGE {
                    enemy.mind.stage = Stage::Windup;
                    enemy.mind.left = WATCH_WINDUP;
                    enemy.mind.goal = prey.position;
                }
            }
        }
    }

    fn fire_beam(&mut self, enemy: &Enemy) {
        let from = enemy.centre();
        let way = (enemy.mind.goal - from).normalize_or_zero();
        let to = self.beam_end(from, way, WATCH_RANGE);
        let damage = enemy.species.stats().damage;
        let hit: Vec<PlayerId> = self
            .players
            .iter()
            .filter(|(_, player)| crosses(self.body.at(player.position), from, to))
            .map(|(&id, _)| id)
            .collect();

        for id in hit {
            self.hurt_player(id, damage);
        }

        self.arena.scene.beams.push(Beam {
            kind: BeamKind::Watcher,
            from,
            to,
            ticks: BEAM_TICKS,
        });
    }

    /// Electric spikes walk their loop and hurt by touch.
    fn circle(&mut self, enemy: &mut Enemy, prey: Prey) {
        if let Some((number, corner, next)) = enemy.mind.circuit {
            let points = LOOPS[number];
            let target = corner + Vec2::from(points[next % points.len()]);
            let away = target - enemy.position;
            let pace = enemy.species.stats().speed.0;

            if away.length() <= pace {
                enemy.position = target;
                enemy.mind.circuit = Some((number, corner, (next + 1) % points.len()));
            } else {
                enemy.position += away.normalize() * pace;
            }

            enemy.pose = Pose::Walk;
        }

        if self.touches(enemy.area(), prey.id) {
            self.hurt_player(prey.id, enemy.species.stats().damage);
        }
    }

    fn wizrob(&mut self, enemy: &mut Enemy, prey: Prey) {
        match enemy.mind.stage {
            Stage::Windup => {
                enemy.pose = Pose::Windup;

                if enemy.mind.left == 0 {
                    let way = (prey.position - enemy.centre()).normalize_or_zero();

                    for degrees in FAN {
                        let turned = Vec2::from_angle(degrees.to_radians()).rotate(way);

                        self.shoot_along(enemy, turned, ShotKind::IceBolt, WIZROB_BOLT_SPEED);
                    }

                    enemy.mind.stage = Stage::Wait;
                    enemy.mind.rest = enemy.species.stats().cooldown;
                    enemy.mind.left = 0;
                }
            }
            _ if enemy.mind.rest == 0 && prey.distance <= CAST_RANGE => {
                enemy.mind.stage = Stage::Windup;
                enemy.mind.left = WIZROB_WINDUP;
            }
            _ => self.wander(enemy),
        }
    }

    fn wizrob_boss(&mut self, enemy: &mut Enemy, prey: Prey) {
        match enemy.mind.stage {
            Stage::Burst => {
                enemy.pose = Pose::Attack;

                if enemy.mind.left > 0 {
                    return;
                }

                let spread = self.rng.range(0, BURST_SPREAD) as f32 - BURST_SPREAD as f32 * 0.5;
                let speed = self.rng.range(BURST_SPEED.0, BURST_SPEED.1) as f32 / 100.0;
                let way = (prey.position - enemy.centre()).normalize_or_zero();
                let turned = Vec2::from_angle(spread.to_radians()).rotate(way);

                self.shoot_along(enemy, turned, ShotKind::IceBolt, speed);
                enemy.mind.left = BURST_GAP;
                enemy.mind.count = enemy.mind.count.saturating_sub(1);

                if enemy.mind.count == 0 {
                    enemy.mind.stage = Stage::Wait;
                    enemy.mind.rest = enemy.species.stats().cooldown;
                }
            }
            _ => {
                enemy.pose = Pose::Idle;

                if enemy.mind.rest == 0 {
                    let share = enemy.health / enemy.max_health;
                    let passed = BURST_THRESHOLDS
                        .iter()
                        .filter(|&&below| share < below)
                        .count() as u8;

                    enemy.mind.stage = Stage::Burst;
                    enemy.mind.count = BURST_BOLTS + passed * BURST_MORE;
                }
            }
        }
    }

    /// Drifts over everything and spits fireballs.
    fn skull(&mut self, enemy: &mut Enemy, prey: Prey) {
        if enemy.mind.push != Vec2::ZERO {
            let push = enemy.mind.push;

            self.shift(enemy, push);
            enemy.mind.push = push * (1.0 - FLING_FRICTION);

            if enemy.mind.push.length() < FLING_FRICTION {
                enemy.mind.push = Vec2::ZERO;
            }
        } else {
            self.wander(enemy);
        }

        if enemy.mind.rest == 0 && prey.distance <= CAST_RANGE {
            self.shoot_at(
                enemy,
                prey.position,
                ShotKind::Fireball,
                ShotKind::FIRE_START,
            );
            enemy.mind.rest = enemy.species.stats().cooldown;
        }
    }

    /// Barely moves, strikes what comes close and calls skulls and demons.
    fn demon_boss(&mut self, enemy: &mut Enemy, prey: Prey) {
        enemy.mind.summon = enemy.mind.summon.saturating_sub(1);

        if enemy.mind.summon == 0 {
            enemy.mind.summon = SUMMON_TICKS;

            for _ in 0..SKULLS_SUMMONED {
                let turn = self.rng.range(0, FLING_SPREAD) as f32 - FLING_SPREAD as f32 * 0.5;
                let speed = self.rng.range(FLING.0, FLING.1) as f32 / 100.0;
                let way = (prey.position - enemy.position).normalize_or_zero();
                let push = Vec2::from_angle(turn.to_radians()).rotate(way) * speed;

                self.summon(Species::FloatingSkull, enemy.position, enemy.zone, push);
            }

            if enemy.health < enemy.max_health * 0.5 {
                self.summon(Species::Demon, enemy.position, enemy.zone, Vec2::ZERO);
            }
        }

        match enemy.mind.stage {
            Stage::Windup if enemy.mind.left == 0 => {
                if prey.distance <= BOSS_MELEE_RANGE * REACH_SLACK {
                    self.hurt_player(prey.id, enemy.species.stats().damage);
                }

                enemy.mind.stage = Stage::Wait;
                enemy.mind.rest = enemy.species.stats().cooldown;
            }
            Stage::Windup => enemy.pose = Pose::Windup,
            _ if enemy.mind.rest == 0 && prey.distance <= BOSS_MELEE_RANGE => {
                enemy.mind.stage = Stage::Windup;
                enemy.mind.left = ATTACK_WINDUP;
            }
            _ => {
                if enemy.mind.left == 0 {
                    enemy.mind.left = self.rng.range(REAIM_TICKS.0, REAIM_TICKS.1) as u16;
                    enemy.mind.goal = prey.position;
                }

                let way = (enemy.mind.goal - enemy.position).normalize_or_zero();
                let pace = enemy.species.stats().speed.0;

                self.shift(enemy, way * pace);
                enemy.pose = Pose::Walk;
            }
        }
    }
}

/// Whether the segment passes through the area.
pub(crate) fn crosses(area: Area, from: Vec2, to: Vec2) -> bool {
    let away = to - from;
    let inverse = away.recip();
    let first = (area.min - from) * inverse;
    let second = (area.max - from) * inverse;
    let enter = first.min(second).max_element();
    let leave = first.max(second).min_element();

    enter <= leave && leave >= 0.0 && enter <= 1.0
}
