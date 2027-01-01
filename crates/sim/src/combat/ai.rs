//! What every enemy shares: its memory, whom it sees, how it moves and what burns,
//! freezes and poisons it. Behaviour is that of Forager 4.1.9.

use crate::Sfx;
use crate::mask::Shape;
use glam::Vec2;

use super::{Blow, Enemy, Pose, Species};
use crate::map::Area;
use crate::{PlayerId, World, blocked, vec2};

/// Blocks skeletons and nothing else, until a player comes near.
pub(super) const SKELETON_WALL: &str = "objSkellieCollision";
/// Dungeon doorways stop what flies.
const DOORWAY: &str = "objDungeonDoorway";
const SKELETON_WALL_REACH: f32 = 32.0;
const SKELETON_MASK: &str = "Forager.SkeletonMask";
/// Ticks between two bites of fire and of venom, and what each takes.
const BITE_TICKS: u16 = 20;
const BURN_BITE: f32 = 0.4;
const VENOM_BITE: f32 = 0.6;
/// How much faster ice lets go of a boss.
const BOSS_THAW: u16 = 10;
/// Ticks a skeleton takes to climb out of the ground: its picture's fourteen frames.
const SKELETON_RISING: u32 = 56;
const HARD_COOLDOWN: f32 = 0.75;
/// Deaths after which the bosses of sigils go.
pub(super) const DEATHS_ENDURED: u32 = 5;
/// Percent of blows that make the demon boss and the skeleton king answer at once.
const PROVOKED_PERCENT: u32 = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Stage {
    #[default]
    Idle,
    Chase,
    Attack,
    Jump,
}

/// Whom a walker is after.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Target {
    #[default]
    None,
    Player(PlayerId),
    Animal(u32),
    Structure(u32),
}

impl Mind {
    /// The deaths a boss has seen by now.
    pub(super) const fn seen(&self, deaths: u32) -> u32 {
        self.endured + deaths.saturating_sub(self.deaths_at)
    }
}

/// What an enemy remembers between ticks.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Mind {
    pub stage: Stage,
    /// Whether its numbers have been rolled.
    tempered: bool,
    /// Ticks between attacks.
    pub cooldown: u32,
    /// Its own speed.
    pub speed: f32,
    /// Ticks it has acted.
    pub clock: u32,
    /// Counts towards a strike, or the shots of one.
    pub count: i32,
    /// Ticks until the stage or the wandering changes.
    pub left: u32,
    /// Ticks until the next attack.
    pub rest: u32,
    /// A third timer of some bosses.
    pub third: u32,
    /// The dark beet's burrow, volley and stream.
    pub timers: [u32; 3],
    /// Deaths a saved boss had already seen when it was loaded.
    pub endured: u32,
    /// Which of the dark beet's four lines it says next.
    pub line: u8,
    pub velocity: Vec2,
    /// The speed it wishes for while it has nothing to do.
    pub wander: Vec2,
    pub goal: Vec2,
    pub from: Vec2,
    pub route: Vec<Vec2>,
    pub target: Target,
    /// Whether the attack under way has hurt somebody; for the skeleton king
    /// whether he holds his bone.
    pub struck: bool,
    /// What a charge has run over already.
    pub trampled: Vec<u32>,
    /// The loop walked, its corner and the next point.
    pub circuit: Option<(usize, Vec2, usize)>,
    /// Whose fire or venom is at work.
    pub hurt_by: Option<PlayerId>,
    /// Whether it stays when day comes.
    pub survives_day: bool,
    /// A watcher a boss called, which needs no power.
    pub always_on: bool,
    /// Ticks until it is out of the ground.
    pub rising: u32,
    /// How far through a jump of sixty parts it is.
    pub progress: f32,
    /// Shots left and ticks to the next of the dark beet's volley and stream.
    pub volleys: [(u32, u32); 2],
    /// The deaths counted when a sigil summoned it.
    pub deaths_at: u32,
}

impl Mind {
    pub(super) fn new(position: Vec2) -> Self {
        Self {
            goal: position,
            from: position,
            survives_day: true,
            ..Self::default()
        }
    }

    /// Puts electric spikes on the loop that starts where they stand.
    pub(super) fn settle(&mut self, species: Species, local: Vec2, corner: Vec2) {
        if species == Species::ElectricSpikes {
            self.circuit = super::casters::LOOPS
                .iter()
                .position(|points| Vec2::from(points[0]) == local)
                .map(|number| (number, corner, 1));
        }
    }
}

/// A player an enemy can go after.
#[derive(Clone, Copy)]
pub(super) struct Prey {
    pub id: PlayerId,
    pub position: Vec2,
    /// Between the boxes.
    pub gap: f32,
}

impl World {
    /// The nearest player an enemy can act on: one in its part of a dungeon, or
    /// one outdoors.
    pub(super) fn prey(&self, enemy: &Enemy) -> Option<Prey> {
        let area = enemy.area();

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
                gap: area.gap(self.body.at(player.position)),
            })
            .min_by(|a, b| {
                a.position
                    .distance(enemy.position)
                    .total_cmp(&b.position.distance(enemy.position))
            })
    }

    /// Whether a shape touches a player's body.
    pub(super) fn touches(&self, shape: Shape<'_>, player: PlayerId) -> bool {
        self.players
            .get(&player)
            .is_some_and(|player| shape.overlaps(self.body.at(player.position)))
    }

    pub(super) fn think(&mut self) {
        self.drop_skeleton_walls();

        // Whoever is summoned meanwhile lands in the emptied list.
        let mut enemies = std::mem::take(&mut self.arena.scene.enemies);
        let day = !self.clock.is_night();
        let deaths = self.arena.deaths;

        enemies.retain_mut(|enemy| {
            if !enemy.alive() {
                return true;
            }

            let leaves = enemy.species.is_overlord() && enemy.mind.seen(deaths) >= DEATHS_ENDURED;
            // Skeletons of the night go back into the ground.
            let buried = day && !enemy.mind.survives_day;

            if leaves || buried {
                return false;
            }

            self.animate(enemy);

            // Ice holds the picture it had.
            if enemy.frozen == 0 {
                self.reshape(enemy);
            }

            // A crystal that burst is gone without anybody having killed it.
            !(enemy.species == Species::ToxicCrystal && enemy.mind.stage == Stage::Attack)
        });

        enemies.append(&mut self.arena.scene.enemies);
        self.arena.scene.enemies = enemies;
    }

    /// Rolls what the game rolls when it creates an enemy.
    fn temper(&mut self, enemy: &mut Enemy) {
        let (low, high) = enemy.species.stats().cooldown;
        let mut cooldown = self.rng.range(low, high);

        if self.character.is_hard() {
            cooldown = (cooldown as f32 * HARD_COOLDOWN) as u32;
        }

        let (slow, fast) = match enemy.species {
            Species::Slime | Species::SlimeKing => (0.8, 1.0),
            Species::Boar => (0.3, 0.5),
            Species::UndeadBoar => (0.4, 0.8),
            Species::Skeleton if enemy.big => (0.1, 0.2),
            Species::Skeleton | Species::Archer => (0.2, 0.3),
            Species::Demon => (0.8, 1.2),
            Species::Wizrob | Species::WizrobBoss | Species::FloatingSkull => (0.5, 1.0),
            _ => (0.01, 0.01),
        };
        let speed = self.rng.between(slow, fast);
        let first_rest = match enemy.species {
            Species::Boar | Species::UndeadBoar | Species::Slime => cooldown,
            Species::Wizrob | Species::FloatingSkull => cooldown / 2,
            Species::WizrobBoss => cooldown,
            Species::DemonBoss => super::casters::FIRST_YELL,
            Species::SkeletonKing => super::overlords::FIRST_THROW,
            _ => 0,
        };
        let mind = &mut enemy.mind;

        mind.tempered = true;
        mind.cooldown = cooldown;
        mind.speed = speed;
        mind.rest = first_rest;

        if matches!(enemy.species, Species::Skeleton | Species::Archer) {
            mind.rising = SKELETON_RISING;
        }

        match enemy.species {
            Species::ThunderBoss => mind.left = cooldown / 2,
            Species::SlimeKing => mind.left = self.rng.range(15, 30),
            Species::DarkBeet => {
                mind.timers = [cooldown * 3 / 2, cooldown, cooldown * 2];
            }
            Species::SkeletonKing => {
                mind.third = self.rng.range(600, 900);
                mind.struck = true;
            }
            _ => {}
        }
    }

    fn animate(&mut self, enemy: &mut Enemy) {
        if !enemy.mind.tempered {
            self.temper(enemy);
        }

        enemy.flash = enemy.flash.saturating_sub(1);
        self.suffer(enemy);

        if !enemy.alive() {
            return;
        }

        if enemy.frozen > 0 {
            let thaw = if enemy.species.shrugs_ice() {
                BOSS_THAW
            } else {
                1
            };

            enemy.frozen = enemy.frozen.saturating_sub(thaw);
            enemy.pose = Pose::Idle;

            return;
        }

        // Spikes are sprung elsewhere.
        if enemy.species == Species::Spikes {
            return;
        }

        // Nothing stirs while everybody sleeps, and the original keeps only what
        // is on somebody's screen awake.
        if self.all_asleep() || !self.in_view(enemy.position) {
            return;
        }

        let Some(prey) = self.prey(enemy) else {
            return;
        };

        if enemy.mind.rising > 0 {
            enemy.mind.rising -= 1;
            enemy.pose = Pose::Windup;

            return;
        }

        enemy.mind.clock = enemy.mind.clock.wrapping_add(1);

        match enemy.species {
            Species::Skeleton | Species::Archer | Species::Demon => self.walker(enemy, prey),
            Species::Boar | Species::UndeadBoar => self.boar(enemy, prey),
            Species::Slime => self.slime(enemy, prey),
            Species::ThunderSpirit | Species::ThunderBoss => self.spirit(enemy, prey),
            Species::Watcher => self.watcher(enemy, prey),
            Species::ElectricSpikes => self.circle(enemy, prey),
            Species::Wizrob => self.wizrob(enemy, prey),
            Species::WizrobBoss => self.wizrob_boss(enemy, prey),
            Species::FloatingSkull => self.skull(enemy, prey),
            Species::DemonBoss => self.demon_boss(enemy, prey),
            Species::SlimeKing => self.slime_king(enemy, prey),
            Species::SkeletonKing => self.skeleton_king(enemy, prey),
            Species::DarkBeet => self.dark_beet(enemy, prey),
            Species::ToxicGuardian => self.guardian(enemy, prey),
            Species::ToxicCrystal => self.crystal(enemy),
            Species::Spikes => {}
        }
    }

    /// Fire and venom bite every third of a second. A floating skull does not mind
    /// fire.
    fn suffer(&mut self, enemy: &mut Enemy) {
        let bite = |left: &mut u16, damage: f32| {
            if *left == 0 {
                return 0.0;
            }

            *left -= 1;

            if left.is_multiple_of(BITE_TICKS) {
                damage
            } else {
                0.0
            }
        };
        let burn = if enemy.species == Species::FloatingSkull {
            0.0
        } else {
            BURN_BITE
        };
        let damage = bite(&mut enemy.burning, burn) + bite(&mut enemy.poisoned, VENOM_BITE);

        if damage > 0.0 {
            enemy.health -= damage;

            if !enemy.alive() {
                let blow = Blow {
                    by: enemy.mind.hurt_by,
                    ..Blow::NOBODY
                };

                self.arena.fallen.push((enemy.id, blow));
            }
        }
    }

    /// What a blow makes of an enemy besides hurting it.
    pub(super) fn provoke(&mut self, index: usize) {
        let enemy = &mut self.arena.scene.enemies[index];
        let answers = match enemy.species {
            Species::DemonBoss => true,
            // Only while he holds his bone.
            Species::SkeletonKing => enemy.mind.struck,
            _ => false,
        };

        if answers && self.rng.percent(PROVOKED_PERCENT) {
            enemy.mind.rest = 1;
        }
    }

    /// Whether the skeleton mask keeps this one from seeking anybody.
    pub(super) fn masked(&self, enemy: &Enemy) -> bool {
        matches!(enemy.species, Species::Skeleton | Species::Archer)
            && !enemy.big
            && self.worn(SKELETON_MASK).is_some()
    }

    /// Markers that stop skeletons go once a player is near.
    fn drop_skeleton_walls(&mut self) {
        let bodies: Vec<Area> = self
            .players
            .values()
            .map(|player| self.body.at(player.position))
            .collect();
        let gone: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                object.name == SKELETON_WALL
                    && bodies
                        .iter()
                        .any(|body| body.gap(object.area()) <= SKELETON_WALL_REACH)
            })
            .map(|object| object.id)
            .collect();

        for id in gone {
            self.remove_object(id);
        }
    }

    /// Whether a marker that only some enemies mind is in the way.
    fn fenced(&self, enemy: &Enemy, to: Vec2) -> bool {
        let marker = match enemy.species {
            Species::Skeleton | Species::Archer => SKELETON_WALL,
            Species::FloatingSkull => DOORWAY,
            _ => return false,
        };
        let after = enemy.extent.at(to);

        self.map
            .objects()
            .iter()
            .any(|object| object.name == marker && object.area().overlaps(after))
    }

    /// Moves by `delta` unless something solid or water is in the way.
    pub(super) fn shift(&self, enemy: &mut Enemy, delta: Vec2) {
        if delta == Vec2::ZERO {
            return;
        }

        let from = enemy.position;
        let to = blocked(&self.map, enemy.extent, from, from + delta);

        if !self.fenced(enemy, to) {
            enemy.position = to;
        }

        if delta.x != 0.0 {
            enemy.facing_left = delta.x < 0.0;
        }
    }

    /// Brings the speed nearer the wished one on each axis and walks with it.
    pub(super) fn drift(&self, enemy: &mut Enemy, wish: Vec2, grip: f32) {
        let towards = |from: f32, to: f32| crate::player::approach(from, to, grip);

        enemy.mind.velocity = vec2(
            towards(enemy.mind.velocity.x, wish.x),
            towards(enemy.mind.velocity.y, wish.y),
        );
        enemy.pose = if enemy.mind.velocity == Vec2::ZERO {
            Pose::Idle
        } else {
            Pose::Walk
        };
        self.shift(enemy, enemy.mind.velocity);
    }

    /// Stands about and now and then walks a second in one of eight ways.
    pub(super) fn roam(&mut self, enemy: &mut Enemy, (low, high): (u32, u32), walk: u32) {
        let speed = enemy.mind.speed;

        if enemy.mind.left == 0 {
            enemy.mind.left = self.rng.range(low, high);
            enemy.mind.count = walk as i32;
            enemy.mind.wander = vec2(
                self.rng.between(speed * 0.5, speed) * self.rng.step(),
                self.rng.between(speed * 0.5, speed) * self.rng.step(),
            );
        }

        enemy.mind.left -= 1;

        let wish = if enemy.mind.count > 0 {
            enemy.mind.count -= 1;

            enemy.mind.wander
        } else {
            Vec2::ZERO
        };

        self.drift(enemy, wish, speed * 0.25);
    }

    /// Adds an enemy that something called.
    pub(super) fn summon(
        &mut self,
        species: Species,
        position: Vec2,
        zone: Option<Area>,
    ) -> &mut Enemy {
        let mut enemy = self.enemy_at(species, position);

        enemy.zone = zone;

        if species == Species::Demon {
            self.sound(Sfx::DemonSpawn);
        }

        let index = self.arena.scene.enemies.len();

        self.arena.scene.enemies.push(enemy);

        &mut self.arena.scene.enemies[index]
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
