//! The fight on the wire: enemies and everything that flies, burns or shines. All of
//! it is sent with every state, so that a lost one is made up for by the next.

use forager_sim::{
    Beam, BeamKind, Blast, Bobber, Bolt, Bomb, Enemy, PlayerId, Pose, Scene, Shot, ShotKind,
    SlotGame, Species, Vec2, VoidView, WEATHERS, vec2,
};
use serde::{Deserialize, Serialize};

/// Far above what the game gets to.
const MAX_THINGS: usize = 2048;
const POSES: [Pose; 4] = [Pose::Idle, Pose::Walk, Pose::Windup, Pose::Attack];

/// An enemy in few bytes, as every state holds hundreds of them: places and health
/// are counted in [`FINE`]th parts, which takes one to three bytes each.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
struct EnemyData {
    id: u32,
    species: u8,
    x: i32,
    y: i32,
    health: u32,
    max_health: u32,
    /// [`FACING_LEFT`] and the other bits.
    flags: u8,
    pose: u8,
    /// How high above the ground it jumps.
    lift: i32,
    /// A watcher's charge, in 255ths.
    charge: u8,
}

const FINE: f32 = 8.0;
const FACING_LEFT: u8 = 1;
const FROZEN: u8 = 1 << 1;
const BURNING: u8 = 1 << 2;
const POISONED: u8 = 1 << 3;
const FLASH: u8 = 1 << 4;
const BIG: u8 = 1 << 5;

fn fine(value: f32) -> i32 {
    (value * FINE).round() as i32
}

fn coarse(value: i32) -> f32 {
    value as f32 / FINE
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
struct ShotData {
    kind: u8,
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
    hostile: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
struct BeamData {
    kind: u8,
    from: (f32, f32),
    to: (f32, f32),
    ticks: u16,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
struct VoidData {
    level: u32,
    /// Ticks left of the level.
    left: u32,
    prize: Option<(f32, f32)>,
    over: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct FightData {
    enemies: Vec<EnemyData>,
    shots: Vec<ShotData>,
    beams: Vec<BeamData>,
    /// Place, radius and ticks left.
    blasts: Vec<(f32, f32, f32, u16)>,
    /// Place, fuse and whether it is an electromagnetic grenade.
    bombs: Vec<(f32, f32, u16, bool)>,
    bobbers: Vec<BobberData>,
    slot_games: Vec<SlotData>,
    /// Place of a falling atomic bomb and its ticks in the air.
    atomic: Option<(f32, f32, u16)>,
    void: Option<VoidData>,
    /// Place and ticks left of each falling star.
    falling: Vec<(f32, f32, u16)>,
    /// Strength and rate of each kind of weather that is on.
    weather: [Option<(f32, f32)>; WEATHERS],
    bolts: Vec<(f32, f32, u8)>,
    envenomed: Vec<u32>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
struct BobberData {
    owner: u32,
    origin: (f32, f32),
    target: f32,
    out: u16,
    catch: Option<u16>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
struct SlotData {
    player: u32,
    machine: u32,
    at: (f32, f32),
    reels: [u16; 3],
    stopped: u8,
}

/// The place of a value in a list of all of its kind.
fn number<T: Copy + PartialEq>(all: &[T], value: T) -> u8 {
    all.iter()
        .position(|&other| other == value)
        .and_then(|place| u8::try_from(place).ok())
        .unwrap_or_default()
}

fn finite(x: f32, y: f32) -> Option<Vec2> {
    Some(vec2(x, y)).filter(|at| at.is_finite())
}

impl FightData {
    pub fn of(scene: &Scene) -> Self {
        Self::seen(scene, |_| true)
    }

    /// Only the enemies standing where `seen` says. Dungeons hold far more of them
    /// than the overworld, and nobody sees into another room.
    pub fn seen(scene: &Scene, seen: impl Fn(Vec2) -> bool) -> Self {
        Self {
            enemies: scene
                .enemies
                .iter()
                .filter(|enemy| seen(enemy.position))
                .map(|enemy| EnemyData {
                    id: enemy.id,
                    species: number(&Species::ALL, enemy.species),
                    x: fine(enemy.position.x),
                    y: fine(enemy.position.y),
                    // What still stands is never shown without health.
                    health: fine(enemy.health).max(1) as u32,
                    max_health: fine(enemy.max_health).max(1) as u32,
                    flags: [
                        (enemy.facing_left, FACING_LEFT),
                        (enemy.frozen > 0, FROZEN),
                        (enemy.burning > 0, BURNING),
                        (enemy.poisoned > 0, POISONED),
                        (enemy.flash > 0, FLASH),
                        (enemy.big, BIG),
                    ]
                    .into_iter()
                    .filter_map(|(set, bit)| set.then_some(bit))
                    .sum(),
                    pose: number(&POSES, enemy.pose),
                    lift: fine(enemy.lift),
                    charge: (enemy.charge * f32::from(u8::MAX)) as u8,
                })
                .collect(),
            shots: scene
                .shots
                .iter()
                .map(|shot| ShotData {
                    kind: number(&ShotKind::ALL, shot.kind),
                    x: shot.position.x,
                    y: shot.position.y,
                    dx: shot.velocity.x,
                    dy: shot.velocity.y,
                    hostile: shot.hostile,
                })
                .collect(),
            beams: scene
                .beams
                .iter()
                .map(|beam| BeamData {
                    kind: number(&BeamKind::ALL, beam.kind),
                    from: beam.from.into(),
                    to: beam.to.into(),
                    ticks: beam.ticks,
                })
                .collect(),
            blasts: scene
                .blasts
                .iter()
                .map(|blast| {
                    (
                        blast.position.x,
                        blast.position.y,
                        blast.radius,
                        blast.ticks,
                    )
                })
                .collect(),
            bombs: scene
                .bombs
                .iter()
                .map(|bomb| (bomb.position.x, bomb.position.y, bomb.fuse, bomb.emp))
                .collect(),
            bobbers: scene
                .bobbers
                .iter()
                .map(|bobber| BobberData {
                    owner: bobber.owner.number(),
                    origin: bobber.origin.into(),
                    target: bobber.target,
                    out: bobber.out,
                    catch: bobber.catch,
                })
                .collect(),
            slot_games: scene
                .slot_games
                .iter()
                .map(|game| SlotData {
                    player: game.player.number(),
                    machine: game.machine,
                    at: game.at.into(),
                    reels: game.reels,
                    stopped: game.stopped,
                })
                .collect(),
            atomic: scene.atomic.map(|(at, age)| (at.x, at.y, age)),
            void: scene.void.map(|run| VoidData {
                level: run.level,
                left: run.left,
                prize: run.prize.map(Into::into),
                over: run.over,
            }),
            falling: scene
                .falling
                .iter()
                .map(|&(at, ticks)| (at.x, at.y, ticks))
                .collect(),
            weather: scene.weather,
            bolts: scene
                .bolts
                .iter()
                .map(|bolt| (bolt.at.x, bolt.at.y, bolt.left))
                .collect(),
            envenomed: scene.envenomed.clone(),
        }
    }

    /// `None` if the values make no sense.
    pub fn into_scene(self) -> Option<Scene> {
        let lengths = [
            self.enemies.len(),
            self.shots.len(),
            self.beams.len(),
            self.blasts.len(),
            self.bombs.len(),
            self.bobbers.len(),
            self.slot_games.len(),
            self.falling.len(),
            self.bolts.len(),
            self.envenomed.len(),
        ];

        if lengths.iter().any(|&length| length > MAX_THINGS) {
            return None;
        }

        let enemies = self
            .enemies
            .into_iter()
            .map(|data| {
                let species = *Species::ALL.get(usize::from(data.species))?;
                let position = vec2(coarse(data.x), coarse(data.y));
                let mut enemy = Enemy::new(species, data.id, position);
                let flag = |bit| data.flags & bit != 0;

                enemy.health = data.health as f32 / FINE;
                enemy.max_health = data.max_health as f32 / FINE;
                enemy.facing_left = flag(FACING_LEFT);
                enemy.pose = *POSES.get(usize::from(data.pose))?;
                enemy.frozen = u16::from(flag(FROZEN));
                enemy.burning = u16::from(flag(BURNING));
                enemy.poisoned = u16::from(flag(POISONED));
                enemy.flash = u16::from(flag(FLASH));
                enemy.big = flag(BIG);
                enemy.lift = coarse(data.lift);
                enemy.charge = f32::from(data.charge) / f32::from(u8::MAX);

                Some(enemy)
            })
            .collect::<Option<_>>()?;
        let shots = self
            .shots
            .into_iter()
            .map(|data| {
                Some(Shot::seen(
                    *ShotKind::ALL.get(usize::from(data.kind))?,
                    finite(data.x, data.y)?,
                    finite(data.dx, data.dy)?,
                    data.hostile,
                ))
            })
            .collect::<Option<_>>()?;
        let beams = self
            .beams
            .into_iter()
            .map(|data| {
                Some(Beam {
                    kind: *BeamKind::ALL.get(usize::from(data.kind))?,
                    from: finite(data.from.0, data.from.1)?,
                    to: finite(data.to.0, data.to.1)?,
                    ticks: data.ticks,
                })
            })
            .collect::<Option<_>>()?;
        let blasts = self
            .blasts
            .into_iter()
            .map(|(x, y, radius, ticks)| {
                Some(Blast {
                    position: finite(x, y)?,
                    radius: Some(radius).filter(|radius| radius.is_finite())?,
                    ticks,
                })
            })
            .collect::<Option<_>>()?;
        let bombs = self
            .bombs
            .into_iter()
            .map(|(x, y, fuse, emp)| {
                let mut bomb = Bomb::new(finite(x, y)?, emp);

                bomb.fuse = fuse;

                Some(bomb)
            })
            .collect::<Option<_>>()?;
        let bobbers = self
            .bobbers
            .into_iter()
            .map(|data| {
                let origin = finite(data.origin.0, data.origin.1)?;
                let target = Some(data.target).filter(|target| target.is_finite())?;
                let mut bobber =
                    Bobber::shown(PlayerId::from_number(data.owner), origin, target, data.out);

                bobber.catch = data.catch;

                Some(bobber)
            })
            .collect::<Option<_>>()?;
        let slot_games = self
            .slot_games
            .into_iter()
            .map(|data| {
                Some(SlotGame::seen(
                    PlayerId::from_number(data.player),
                    data.machine,
                    finite(data.at.0, data.at.1)?,
                    data.reels,
                    data.stopped,
                ))
            })
            .collect::<Option<_>>()?;
        let atomic = match self.atomic {
            Some((x, y, age)) => Some((finite(x, y)?, age)),
            None => None,
        };

        let void = match self.void {
            Some(run) => Some(VoidView {
                level: run.level,
                left: run.left,
                prize: match run.prize {
                    Some((x, y)) => Some(finite(x, y)?),
                    None => None,
                },
                over: run.over,
            }),
            None => None,
        };
        let falling = self
            .falling
            .into_iter()
            .map(|(x, y, ticks)| Some((finite(x, y)?, ticks)))
            .collect::<Option<_>>()?;
        let bolts = self
            .bolts
            .into_iter()
            .map(|(x, y, left)| {
                Some(Bolt {
                    at: finite(x, y)?,
                    left,
                })
            })
            .collect::<Option<_>>()?;

        if self
            .weather
            .iter()
            .flatten()
            .any(|&(strength, rate)| !strength.is_finite() || !rate.is_finite())
        {
            return None;
        }

        Some(Scene {
            void,
            falling,
            weather: self.weather,
            bolts,
            enemies,
            shots,
            beams,
            blasts,
            bombs,
            bobbers,
            slot_games,
            atomic,
            envenomed: self.envenomed,
        })
    }
}
