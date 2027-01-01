//! The four bosses sigils summon: slime king, skeleton king, dark beet and toxic
//! guardian.

use crate::PlayerId;
use crate::Sfx;
use crate::story::Line;
use glam::Vec2;

use super::ai::{Prey, Stage};
use super::{Beam, BeamKind, Enemy, Pose, Shot, Species};
use crate::map::cell;
use crate::{World, gather, vec2};

const JUMP_RATE: (f32, f32) = (1.0, 3.0);
const ARC: (f32, f32) = (48.0, 96.0);
const ARC_BASE: f32 = 48.0;
const JUMP_SPREAD: f32 = 32.0;
const JUMP_HURRY: f32 = 60.0;
const SLAM_HARM: f32 = 6.0;
const BROOD_PERCENT: u32 = 33;
const BROOD: u8 = 5;
const BROOD_RADIUS: f32 = 25.0;
const BROOD_HEALTH: f32 = 25.0;
/// Ticks before the skeleton king first throws his bone.
pub(super) const FIRST_THROW: u32 = 480;
const CALL_TICKS: (u32, u32) = (480, 900);
const CALLED: (u32, u32) = (3, 6);
const CALLS: [Species; 4] = [
    Species::Skeleton,
    Species::Skeleton,
    Species::Archer,
    Species::FloatingSkull,
];
const CALL_DISTANCE: (f32, f32) = (32.0, 100.0);
const EDGE: f32 = 16.0;
const BIG_PERCENT: u32 = 30;
/// Ticks the dark beet is busy after it starts something, and its pictures of
/// going under and coming up.
const BUSY: u32 = 180;
const BURROW_TICKS: u32 = 32;
const UNBURROW_TICKS: u32 = 48;
const BURROW_RANGE: f32 = 200.0;
const BURROW_TRIES: u32 = 180;
const RING: u16 = 24;
const VOLLEYS: u32 = 6;
const VOLLEY_GAP: u32 = 48;
const VOLLEY: u16 = 8;
const STREAM: u32 = 100;
const STREAM_GAP: u32 = 10;
const STREAM_SPREAD: f32 = 30.0;
/// Share of health below which the dark beet works twice as fast.
const ENRAGED_SHARE: f32 = 1.0 / 3.0;
const GUARD_IDLE: i32 = 30;
const GUARD_STATES: u32 = 3;
/// Ticks of one throwing picture and the tick of it a crystal leaves.
const TOSS_TICKS: i32 = 72;
const TOSS_AT: i32 = 60;
const TOSS_SPREAD: f32 = 96.0;
const TOSS_ARC: f32 = 36.0;
const TOSSED_LIFE: u32 = 120;
const RING_LIFE: u32 = 180;
const RING_RADIUS: f32 = 24.0;
const LASER_TICKS: i32 = 240;
const LASER_MOUTH: Vec2 = Vec2::new(-10.0, -68.0);
const LASER_REACH: f32 = 132.0;
const LASER_STEP: f32 = 2.0;
const LASER_FOLLOW: (f32, f32) = (0.05, 0.02);
const LASER_WEAR: f32 = 0.135;
const DASH_SPEED: (f32, f32) = (2.0, 0.75);
const DASH_TICKS: i32 = 30;
const SPIT_EVERY: i32 = 60;
const SPIT_TICKS: i32 = 180;
const SPIT_SPREAD: f32 = 16.0;
const THROWING: u8 = 1;
const BURNING_BEAM: u8 = 2;
const DASHING: u8 = 3;
const ENCIRCLING: u8 = 4;

/// The share of its full health a slime king has lost, as his jumps go by it: from
/// half a jump's worth up.
fn weariness(enemy: &Enemy) -> f32 {
    enemy.max_health / enemy.health.max(1.0) * 0.5
}

/// The angle from one place to another.
fn aim(from: Vec2, to: Vec2) -> f32 {
    (to - from).to_angle()
}

impl World {
    pub(super) fn slime_king(&mut self, enemy: &mut Enemy, prey: Prey) {
        enemy.mind.rest = enemy.mind.rest.saturating_sub(1);

        if enemy.mind.stage == Stage::Jump {
            let weary = weariness(enemy);
            let rate = weary.clamp(JUMP_RATE.0, JUMP_RATE.1);
            let height = (ARC_BASE * weary).clamp(ARC.0, ARC.1);

            if Self::leap(enemy, rate, height) {
                self.sound(Sfx::KingLand);
                self.slam(enemy, prey);
            }

            return;
        }

        if enemy.mind.rest > 0 {
            self.hop_about(enemy);

            return;
        }

        let to = prey.position
            + vec2(
                self.rng.between(-JUMP_SPREAD, JUMP_SPREAD),
                self.rng.between(-JUMP_SPREAD, JUMP_SPREAD),
            );
        let hurry = (weariness(enemy).clamp(0.0, 2.0) * JUMP_HURRY) as u32;
        let wait = enemy.mind.cooldown.saturating_sub(hurry);

        Self::take_off(enemy, to);
        self.sound(Sfx::KingJump);
        enemy.mind.rest = wait;
        enemy.mind.left = wait + self.rng.range(0, 30);
    }

    /// Landing crushes what is under him and now and then leaves his brood.
    fn slam(&mut self, enemy: &Enemy, prey: Prey) {
        let shape = enemy.shape();

        if self.touches(shape, prey.id) {
            self.hurt_player(prey.id, enemy.damage());
        }

        let crushed: Vec<(u32, bool)> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                object.shape().meets(shape)
                    && (object.structure.is_some() || gather::breakable(object))
            })
            .map(|object| (object.id, object.structure.is_some()))
            .collect();

        for (id, built) in crushed {
            if built {
                self.hurt_structure(id, SLAM_HARM);
            } else {
                self.wear_down(id, SLAM_HARM);
            }
        }

        if !self.rng.percent(BROOD_PERCENT) {
            return;
        }

        for number in 0..BROOD {
            let turn = std::f32::consts::TAU * f32::from(number) / f32::from(BROOD);
            let at = self.inside(enemy.position + Vec2::from_angle(turn) * BROOD_RADIUS);
            let slime = self.summon(Species::Slime, at, None);

            slime.max_health = BROOD_HEALTH;
            slime.health = BROOD_HEALTH;
        }
    }

    /// A place kept clear of the world's edge.
    fn inside(&self, at: Vec2) -> Vec2 {
        at.clamp(Vec2::splat(EDGE), self.map.overworld_size() - EDGE)
    }

    /// Whether something could be set down at a place outdoors.
    pub(super) fn open_ground(&self, at: Vec2) -> bool {
        self.map.walkable(at)
            && !self.map.objects().iter().any(|object| {
                (object.solid || object.structure.is_some() || gather::breakable(object))
                    && (object.shape().contains(at) || cell(object.position) == cell(at))
            })
    }

    /// Throws his bone and, every so often, calls the dead.
    pub(super) fn skeleton_king(&mut self, enemy: &mut Enemy, prey: Prey) {
        enemy.pose = Pose::Idle;
        enemy.facing_left = prey.position.x < enemy.position.x;
        enemy.mind.rest = enemy.mind.rest.saturating_sub(1);
        enemy.mind.third = enemy.mind.third.saturating_sub(1);

        if enemy.mind.rest == 0 && enemy.mind.struck {
            enemy.mind.struck = false;
            enemy.pose = Pose::Attack;
            self.sounds.push(Sfx::BoneAttack);
            self.arena.scene.shots.push(Shot::boomerang(
                enemy.position,
                aim(enemy.position, prey.position),
                enemy.id,
            ));
        }

        if enemy.mind.third > 0 {
            return;
        }

        enemy.mind.third = self.rng.range(CALL_TICKS.0, CALL_TICKS.1);
        enemy.pose = Pose::Windup;
        self.sound(Sfx::BoneSpawn);

        for _ in 0..self.rng.range(CALLED.0, CALLED.1) {
            let Some(species) = self.rng.pick(&CALLS) else {
                return;
            };
            // Both ways are taken along the cosine, as the game has it.
            let mut offset = || {
                let far = self.rng.between(CALL_DISTANCE.0, CALL_DISTANCE.1);

                far * self.rng.between(0.0, std::f32::consts::TAU).cos()
            };
            let away = vec2(offset(), offset());
            let at = self.inside(enemy.position + away);

            if !self.open_ground(at) {
                continue;
            }

            let big = species == Species::Skeleton && self.rng.percent(BIG_PERCENT);

            self.raise(species, at, big);
        }
    }

    /// An enemy that climbs out of the ground and stays when day comes.
    pub(crate) fn raise(&mut self, species: Species, at: Vec2, big: bool) {
        let mut enemy = self.enemy_at(species, at);

        enemy.big = big;
        self.spawned_anew(&mut enemy);
        self.arena.scene.enemies.push(enemy);
    }

    pub(super) fn dark_beet(&mut self, enemy: &mut Enemy, prey: Prey) {
        if enemy.mind.third == 0 && enemy.health <= enemy.max_health * ENRAGED_SHARE {
            enemy.mind.third = 1;
            enemy.mind.cooldown /= 2;
        }

        self.fire_volleys(enemy, prey);

        if enemy.mind.stage == Stage::Jump {
            self.burrow(enemy, prey);

            return;
        }

        if enemy.mind.left > 0 {
            enemy.mind.left -= 1;

            return;
        }

        enemy.pose = Pose::Idle;

        for timer in &mut enemy.mind.timers {
            *timer = timer.saturating_sub(1);
        }

        let cooldown = enemy.mind.cooldown;
        let [dig, volley, stream] = enemy.mind.timers;

        if dig == 0 {
            enemy.mind.timers[0] = cooldown * 3 / 2;
            enemy.mind.stage = Stage::Jump;
            enemy.mind.count = 0;
            enemy.mind.left = BUSY;
            self.sound(Sfx::BeetBurrow);
        } else if volley == 0 {
            enemy.mind.timers[1] = cooldown * 2;
            enemy.mind.volleys[0] = (VOLLEYS, 1);
            enemy.mind.left = BUSY;
        } else if stream == 0 {
            enemy.mind.timers[2] = cooldown * 4;
            enemy.mind.volleys[1] = (STREAM, 1);
            enemy.mind.left = BUSY;
        }
    }

    /// As it comes up the dark beet says one of its four lines: always the first
    /// of them, the others now and then.
    fn taunt(&mut self, enemy: &mut Enemy) {
        const LINES: u8 = 4;
        const PERCENT: u32 = 25;

        if enemy.mind.line != 0 && !self.rng.percent(PERCENT) {
            return;
        }

        let words = Line::Key(format!("dialogueDarkBeet{}", enemy.mind.line));
        let listeners: Vec<PlayerId> = self.players.keys().copied().collect();

        for player in listeners {
            self.say(player, Some(enemy.id), vec![words.clone()], None);
        }

        enemy.mind.line = (enemy.mind.line + 1) % LINES;
    }

    /// Goes under, comes up near the player and throws a ring out.
    fn burrow(&mut self, enemy: &mut Enemy, prey: Prey) {
        enemy.mind.count += 1;
        enemy.pose = Pose::Windup;

        if enemy.mind.count == BURROW_TICKS as i32 {
            let from = enemy.position;

            self.sound(Sfx::BeetUnburrow);

            for _ in 0..BURROW_TRIES {
                let mut offset = || {
                    let far = self.rng.between(-BURROW_RANGE, BURROW_RANGE);

                    far * self.rng.between(0.0, std::f32::consts::TAU).cos()
                };
                let to = prey.position + vec2(offset(), offset());

                if to.x != from.x && to.y != from.y && self.open_ground(to) {
                    enemy.position = self.inside(to);

                    break;
                }
            }
        }

        if enemy.mind.count < (BURROW_TICKS + UNBURROW_TICKS) as i32 {
            return;
        }

        enemy.mind.stage = Stage::Idle;
        enemy.mind.left = BUSY;
        enemy.pose = Pose::Attack;

        self.sound(Sfx::BeetCircle);
        self.taunt(enemy);

        for number in 0..RING {
            let turn = std::f32::consts::TAU * f32::from(number) / f32::from(RING);

            self.arena
                .scene
                .shots
                .push(Shot::beet(enemy.position, turn));
        }
    }

    fn fire_volleys(&mut self, enemy: &mut Enemy, prey: Prey) {
        let towards = aim(enemy.position, prey.position);
        let [(bursts, burst_wait), (shots, shot_wait)] = enemy.mind.volleys;

        if bursts > 0 {
            if burst_wait > 1 {
                enemy.mind.volleys[0].1 -= 1;
            } else {
                self.sound(Sfx::BeetBurst);

                for number in 0..VOLLEY {
                    let degrees = f32::from(number) * 10.0 - 40.0;

                    self.arena
                        .scene
                        .shots
                        .push(Shot::beet(enemy.position, towards + degrees.to_radians()));
                }

                enemy.mind.volleys[0] = (bursts - 1, VOLLEY_GAP);
                enemy.pose = Pose::Attack;
            }
        }

        if shots > 0 {
            if shot_wait > 1 {
                enemy.mind.volleys[1].1 -= 1;
            } else {
                let turn = self.rng.between(-STREAM_SPREAD, STREAM_SPREAD).to_radians();

                self.sound(Sfx::BeetShot);

                self.arena
                    .scene
                    .shots
                    .push(Shot::beet(enemy.position, towards + turn));
                enemy.mind.volleys[1] = (shots - 1, STREAM_GAP);
                enemy.pose = Pose::Attack;
            }
        }
    }

    pub(super) fn guardian(&mut self, enemy: &mut Enemy, prey: Prey) {
        let hurried = u32::from(enemy.health < enemy.max_health * 0.25);
        let state = enemy.mind.timers[0] as u8;
        let tick = enemy.mind.count;

        enemy.mind.count += 1;

        let done = match state {
            THROWING => self.toss(enemy, prey, tick, hurried),
            BURNING_BEAM => {
                if tick == 0 {
                    enemy.mind.goal = enemy.position + LASER_MOUTH;
                }

                enemy.pose = Pose::Windup;
                self.sweep(enemy, prey, hurried);

                tick > LASER_TICKS + 2 * hurried as i32
            }
            DASHING => {
                if tick == 0 {
                    let speed = DASH_SPEED.0 + DASH_SPEED.1 * hurried as f32;

                    enemy.mind.velocity =
                        (prey.position - enemy.position).normalize_or_zero() * speed;
                }

                enemy.pose = Pose::Walk;
                self.shift(enemy, enemy.mind.velocity);

                tick > DASH_TICKS
            }
            ENCIRCLING => self.encircle(enemy, prey, tick),
            _ => {
                enemy.pose = Pose::Idle;

                if tick >= GUARD_IDLE {
                    enemy.mind.timers[0] = self.rng.range(1, GUARD_STATES + hurried);
                    enemy.mind.count = 0;
                }

                false
            }
        };

        if done {
            enemy.mind.timers[0] = 0;
            enemy.mind.count = 0;
            enemy.mind.velocity = Vec2::ZERO;
        }
    }

    /// Throws crystals one by one. Says whether the last has gone.
    fn toss(&mut self, enemy: &mut Enemy, prey: Prey, tick: i32, hurried: u32) -> bool {
        enemy.pose = Pose::Attack;

        if tick == 0 {
            enemy.mind.rest = self.rng.range(2 + 2 * hurried, 6);
        }

        if tick % TOSS_TICKS != TOSS_AT {
            return false;
        }

        if enemy.mind.rest == 0 {
            return true;
        }

        enemy.mind.rest -= 1;

        let to = prey.position
            + vec2(
                self.rng.between(-TOSS_SPREAD, TOSS_SPREAD),
                self.rng.between(-TOSS_SPREAD, TOSS_SPREAD),
            );
        let to = self.inside(to);

        self.sound(Sfx::CrystalToss);

        let crystal = self.summon(Species::ToxicCrystal, enemy.position, None);

        Self::take_off(crystal, to);
        crystal.mind.left = TOSSED_LIFE;

        false
    }

    /// A ring of crystals, then a shot a second. Says whether it is over.
    fn encircle(&mut self, enemy: &mut Enemy, prey: Prey, tick: i32) -> bool {
        enemy.pose = Pose::Attack;

        if tick == 0 {
            self.sound(Sfx::CrystalRing);

            for number in 0..=8_u8 {
                let turn = std::f32::consts::FRAC_PI_4 * f32::from(number);
                let at = self.inside(enemy.position + Vec2::from_angle(turn) * RING_RADIUS);

                self.summon(Species::ToxicCrystal, at, None).mind.left = RING_LIFE;
            }

            return false;
        }

        if tick % SPIT_EVERY == 0 {
            let turn = self.rng.between(-SPIT_SPREAD, SPIT_SPREAD).to_radians();

            self.arena.scene.shots.push(Shot::toxin(
                enemy.position,
                aim(enemy.position, prey.position) + turn,
            ));

            return false;
        }

        tick > SPIT_TICKS
    }

    /// The beam's tip follows the player, and wears down what grows on the way.
    fn sweep(&mut self, enemy: &mut Enemy, prey: Prey, hurried: u32) {
        let from = enemy.position + LASER_MOUTH;
        let away = prey.position - from;
        let way = away.normalize_or_zero();
        let reach = away.length().min(LASER_REACH);
        let mut end = from + way * reach;
        let mut worn = None;

        for step in 0..=(reach / LASER_STEP) as u32 {
            let at = from + way * (step as f32 * LASER_STEP);

            if let Some(object) = self
                .map
                .objects()
                .iter()
                .find(|object| gather::breakable(object) && object.area().contains(at))
            {
                worn = Some(object.id);
                end = at;

                break;
            }
        }

        if let Some(id) = worn {
            self.wear_down(id, LASER_WEAR);
        }

        let follow = LASER_FOLLOW.0 + LASER_FOLLOW.1 * hurried as f32;

        enemy.mind.goal = enemy.mind.goal.lerp(end, follow);

        if super::ai::crosses(self.body.at(prey.position), from, enemy.mind.goal)
            && self.hurt_player(prey.id, 1)
        {
            self.sound(Sfx::GuardianLaserFire);
        }

        self.arena.scene.beams.push(Beam {
            kind: BeamKind::Toxic,
            from,
            to: enemy.mind.goal,
            ticks: 2,
        });
    }

    /// A crystal in flight lands and starts its time.
    pub(super) fn land_crystal(enemy: &mut Enemy) -> bool {
        if enemy.mind.stage != Stage::Jump {
            return false;
        }

        if Self::leap(enemy, 1.0, TOSS_ARC) {
            enemy.mind.clock = 0;
        }

        true
    }
}
