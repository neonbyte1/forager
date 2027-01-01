//! The fight on the wire: enemies and everything that flies, burns or shines. All of
//! it is sent with every state, so that a lost one is made up for by the next.

use forager_sim::{
    Ally, Beam, BeamKind, Blast, Bomb, Enemy, Pose, Scene, Shot, ShotKind, Species, Vec2, vec2,
};
use serde::{Deserialize, Serialize};

/// Far above what the game gets to.
const MAX_THINGS: usize = 2048;
const POSES: [Pose; 4] = [Pose::Idle, Pose::Walk, Pose::Windup, Pose::Attack];

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
struct EnemyData {
    id: u32,
    species: u8,
    x: f32,
    y: f32,
    health: f32,
    max_health: f32,
    facing_left: bool,
    pose: u8,
    frozen: bool,
    burning: bool,
    poisoned: bool,
    flash: bool,
    big: bool,
    /// How high above the ground it jumps.
    lift: f32,
    /// A watcher's charge, from 0 to 1.
    charge: f32,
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
struct AllyData {
    x: f32,
    y: f32,
    facing_left: bool,
    big: bool,
    ticks: u16,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct FightData {
    enemies: Vec<EnemyData>,
    shots: Vec<ShotData>,
    beams: Vec<BeamData>,
    /// Place, radius and ticks left.
    blasts: Vec<(f32, f32, f32, u16)>,
    /// Place and fuse.
    bombs: Vec<(f32, f32, u16)>,
    allies: Vec<AllyData>,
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
        Self {
            enemies: scene
                .enemies
                .iter()
                .map(|enemy| EnemyData {
                    id: enemy.id,
                    species: number(&Species::ALL, enemy.species),
                    x: enemy.position.x,
                    y: enemy.position.y,
                    health: enemy.health,
                    max_health: enemy.max_health,
                    facing_left: enemy.facing_left,
                    pose: number(&POSES, enemy.pose),
                    frozen: enemy.frozen > 0,
                    burning: enemy.burning > 0,
                    poisoned: enemy.poisoned > 0,
                    flash: enemy.flash > 0,
                    big: enemy.big,
                    lift: enemy.lift,
                    charge: enemy.charge,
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
                .map(|bomb| (bomb.position.x, bomb.position.y, bomb.fuse))
                .collect(),
            allies: scene
                .allies
                .iter()
                .map(|ally| AllyData {
                    x: ally.position.x,
                    y: ally.position.y,
                    facing_left: ally.facing_left,
                    big: ally.big,
                    ticks: ally.ticks,
                })
                .collect(),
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
            self.allies.len(),
        ];

        if lengths.iter().any(|&length| length > MAX_THINGS) {
            return None;
        }

        let enemies = self
            .enemies
            .into_iter()
            .map(|data| {
                let species = *Species::ALL.get(usize::from(data.species))?;
                let position = finite(data.x, data.y)?;

                if !data.health.is_finite() || !data.max_health.is_finite() {
                    return None;
                }

                let mut enemy = Enemy::new(species, data.id, position);

                enemy.health = data.health;
                enemy.max_health = data.max_health;
                enemy.facing_left = data.facing_left;
                enemy.pose = *POSES.get(usize::from(data.pose))?;
                enemy.frozen = u16::from(data.frozen);
                enemy.burning = u16::from(data.burning);
                enemy.poisoned = u16::from(data.poisoned);
                enemy.flash = u16::from(data.flash);
                enemy.big = data.big;
                enemy.lift = data.lift;
                enemy.charge = data.charge;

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
            .map(|(x, y, fuse)| Some(Bomb::seen(finite(x, y)?, fuse)))
            .collect::<Option<_>>()?;
        let allies = self
            .allies
            .into_iter()
            .map(|data| {
                let position = finite(data.x, data.y)?;

                Some(Ally::seen(position, data.facing_left, data.big, data.ticks))
            })
            .collect::<Option<_>>()?;

        Some(Scene {
            enemies,
            shots,
            beams,
            blasts,
            bombs,
            allies,
        })
    }
}
