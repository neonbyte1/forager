//! What flies, explodes, burns and shines.

use glam::Vec2;

use super::{Blow, Impact, Species, Weapon};
use crate::map::Area;
use crate::{PlayerId, RAINBOW, World, gather};

/// A shot that gets this near to a box hits it.
const HIT_SLACK: f32 = 3.0;
const SKULL_HEARTS: u8 = 1;
/// Ticks a shot flies at most.
const SHOT_TICKS: u16 = 180;
const VENOM_TICKS: u16 = 40;
const FIRE_ACCELERATION: f32 = 0.02;
const FIRE_TOP_SPEED: f32 = 1.3;
const FIRE_BLAST_RADIUS: f32 = 32.0;
/// What an explosion of a perk reaches.
pub(super) const PERK_BLAST_RADIUS: f32 = 32.0;
const BOMB_RADIUS: f32 = 64.0;
const BOMB_FUSE: u16 = 150;
const BLAST_SHOWN: u16 = 30;
/// Hearts any explosion takes from a player.
const BLAST_HEARTS: u8 = 1;
const OBJECT_BURN_TICKS: u16 = 240;
const OBJECT_BURN_DAMAGE: f32 = 0.02;
const ICE_FREEZE: u16 = 240;
const BOLT_CHILL: u16 = 120;
const POISON_TICKS: u16 = 100;
const DEMON_BOW_BURN: u16 = 300;
const CRYSTAL_BOW_TIER: u8 = 4;
const DEMON_BOW_TIER: u8 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotKind {
    Arrow,
    /// A skeleton's.
    BoneArrow,
    IceBolt,
    Fireball,
    Venom,
}

impl ShotKind {
    pub const ALL: [Self; 5] = [
        Self::Arrow,
        Self::BoneArrow,
        Self::IceBolt,
        Self::Fireball,
        Self::Venom,
    ];
    /// A fireball starts slowly and gathers speed.
    pub(crate) const FIRE_START: f32 = 0.25;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub kind: ShotKind,
    pub position: Vec2,
    pub velocity: Vec2,
    /// Whether it is meant for the players.
    pub hostile: bool,
    /// Health for an enemy, hearts for a player.
    damage: f32,
    ticks: u16,
    blow: Blow,
}

impl Shot {
    /// A shot as a mirror sees it.
    pub fn seen(kind: ShotKind, position: Vec2, velocity: Vec2, hostile: bool) -> Self {
        Self {
            kind,
            position,
            velocity,
            hostile,
            damage: 0.0,
            ticks: SHOT_TICKS,
            blow: Blow {
                weapon: Weapon::Other,
                by: None,
            },
        }
    }

    pub(super) fn hostile(kind: ShotKind, position: Vec2, velocity: Vec2, hearts: u8) -> Self {
        Self {
            damage: f32::from(hearts),
            ..Self::seen(kind, position, velocity, true)
        }
    }

    pub(super) fn enemy_fire(position: Vec2, turn: f32) -> Self {
        let velocity = Vec2::from_angle(turn) * ShotKind::FIRE_START;

        Self::hostile(ShotKind::Fireball, position, velocity, SKULL_HEARTS)
    }

    pub(super) fn friendly(
        kind: ShotKind,
        position: Vec2,
        velocity: Vec2,
        damage: f32,
        blow: Blow,
    ) -> Self {
        Self {
            damage,
            ticks: if kind == ShotKind::Venom {
                VENOM_TICKS
            } else {
                SHOT_TICKS
            },
            blow,
            ..Self::seen(kind, position, velocity, false)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeamKind {
    Thunder,
    Watcher,
    /// Of the crystal cave.
    Laser,
    /// Around the thunderbound.
    Lightning,
}

impl BeamKind {
    pub const ALL: [Self; 4] = [Self::Thunder, Self::Watcher, Self::Lightning, Self::Laser];
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    pub kind: BeamKind,
    pub from: Vec2,
    pub to: Vec2,
    /// Ticks it stays seen.
    pub ticks: u16,
}

/// An explosion that is still seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blast {
    pub position: Vec2,
    pub radius: f32,
    /// Ticks it stays seen.
    pub ticks: u16,
}

/// A bomb that was put down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bomb {
    pub position: Vec2,
    pub fuse: u16,
    damage: f32,
    by: Option<PlayerId>,
}

impl Bomb {
    /// A bomb as a mirror sees it.
    pub const fn seen(position: Vec2, fuse: u16) -> Self {
        Self {
            position,
            fuse,
            damage: 0.0,
            by: None,
        }
    }
}

/// How far `point` is from the nearest point of the box.
fn near(area: Area, point: Vec2) -> f32 {
    area.distance(point)
}

impl World {
    /// Where a straight beam ends: at the first solid thing, or after `reach`.
    pub(super) fn beam_end(&self, from: Vec2, way: Vec2, reach: f32) -> Vec2 {
        const STEP: f32 = 4.0;

        let steps = (reach / STEP) as u32;
        let mut end = from;

        for step in 1..=steps {
            end = from + way * (step as f32 * STEP);

            if self.solid_at(end).is_some() {
                break;
            }
        }

        end
    }

    /// The solid object covering a point.
    fn solid_at(&self, point: Vec2) -> Option<usize> {
        self.map.objects().iter().position(|object| {
            object.solid && object.name != RAINBOW && object.area().contains(point)
        })
    }

    pub(super) fn place_bomb(&mut self, position: Vec2, damage: f32, by: PlayerId) {
        self.arena.scene.bombs.push(Bomb {
            position,
            fuse: BOMB_FUSE,
            damage,
            by: Some(by),
        });
    }

    pub(super) fn run_bombs(&mut self) {
        let mut burst = Vec::new();

        self.arena.scene.bombs.retain_mut(|bomb| {
            bomb.fuse = bomb.fuse.saturating_sub(1);

            if bomb.fuse == 0 {
                burst.push(*bomb);
            }

            bomb.fuse > 0
        });

        for bomb in burst {
            let blow = Blow {
                weapon: Weapon::Bomb,
                by: bomb.by,
            };

            self.explode(bomb.position, BOMB_RADIUS, bomb.damage, true, blow);
        }
    }

    /// Hurts enemies around a point, sets what grows there on fire and, unless a perk
    /// made it, hurts players.
    pub(super) fn explode(&mut self, at: Vec2, radius: f32, damage: f32, hurts: bool, blow: Blow) {
        for index in 0..self.arena.scene.enemies.len() {
            if near(self.arena.scene.enemies[index].area(), at) <= radius {
                self.damage_enemy(index, damage, blow);
            }
        }

        if hurts {
            let caught: Vec<PlayerId> = self
                .players
                .iter()
                .filter(|(_, player)| near(self.body.at(player.position), at) <= radius)
                .map(|(&id, _)| id)
                .collect();

            for id in caught {
                self.hurt_player(id, BLAST_HEARTS);
            }
        }

        for object in self.map.objects() {
            if gather::breakable(object) && near(object.area(), at) <= radius {
                self.arena.burning.insert(object.id, OBJECT_BURN_TICKS);
            }
        }

        self.arena.scene.blasts.push(Blast {
            position: at,
            radius,
            ticks: BLAST_SHOWN,
        });
        self.arena.impacts.push(Impact::Explosion { at, radius });
    }

    /// Takes health from something that grows or can be mined, breaking it once
    /// none is left. Quiet until then, as it happens every tick.
    pub(super) fn wear_down(&mut self, id: u32, amount: f32) {
        let Some(index) = self
            .map
            .objects()
            .iter()
            .position(|object| object.id == id && gather::breakable(object))
        else {
            return;
        };
        let object = self.map.object_mut(index);

        object.health -= amount;

        if object.health <= 0.0 {
            self.damage_object(index, 0.0, false);
        }
    }

    pub(super) fn burn_objects(&mut self) {
        let burning: Vec<u32> = self.arena.burning.keys().copied().collect();

        self.arena.burning.retain(|_, ticks| {
            *ticks = ticks.saturating_sub(1);

            *ticks > 0
        });

        for id in burning {
            self.wear_down(id, OBJECT_BURN_DAMAGE);
        }
    }

    pub(super) fn run_shots(&mut self) {
        let scene = &mut self.arena.scene;

        scene.blasts.retain_mut(|blast| {
            blast.ticks = blast.ticks.saturating_sub(1);

            blast.ticks > 0
        });
        scene.beams.retain_mut(|beam| {
            beam.ticks = beam.ticks.saturating_sub(1);

            beam.ticks > 0
        });

        let shots = std::mem::take(&mut scene.shots);

        for mut shot in shots {
            if self.fly(&mut shot) {
                self.arena.scene.shots.push(shot);
            }
        }
    }

    /// Moves a shot on by a tick. Says whether it is still flying.
    fn fly(&mut self, shot: &mut Shot) -> bool {
        if shot.kind == ShotKind::Fireball {
            let speed = (shot.velocity.length() + FIRE_ACCELERATION).min(FIRE_TOP_SPEED);

            shot.velocity = shot.velocity.normalize_or_zero() * speed;
        }

        shot.position += shot.velocity;
        shot.ticks = shot.ticks.saturating_sub(1);

        let at = shot.position;

        match shot.kind {
            ShotKind::Arrow => self.arena.impacts.push(Impact::Arrow {
                at,
                direction: shot.velocity.normalize_or_zero(),
            }),
            // A wizrob's bolt does nothing to walls and statues.
            ShotKind::IceBolt if !shot.hostile => self.arena.impacts.push(Impact::Ice {
                at,
                direction: shot.velocity.normalize_or_zero(),
            }),
            ShotKind::Fireball => self.arena.impacts.push(Impact::Fire { at }),
            ShotKind::IceBolt | ShotKind::BoneArrow | ShotKind::Venom => {}
        }

        let struck = if shot.hostile {
            self.strike_player(shot)
        } else {
            self.strike_enemy(shot)
        };
        let outside = at.cmplt(Vec2::ZERO).any() || at.cmpgt(self.map.size()).any();
        let spent = struck || outside || shot.ticks == 0 || self.solid_at(at).is_some();

        if spent && shot.kind == ShotKind::Fireball && !outside {
            let damage = shot.damage * 2.0;

            self.explode(at, FIRE_BLAST_RADIUS, damage, true, shot.blow);
        }

        !spent
    }

    fn strike_player(&mut self, shot: &Shot) -> bool {
        let Some(id) = self
            .players
            .iter()
            .filter(|(_, player)| player.fighter.dead == 0)
            .find(|(_, player)| near(self.body.at(player.position), shot.position) <= HIT_SLACK)
            .map(|(&id, _)| id)
        else {
            return false;
        };

        // A fireball does its harm by exploding.
        if shot.kind != ShotKind::Fireball
            && self.hurt_player(id, shot.damage as u8)
            && shot.kind == ShotKind::IceBolt
        {
            self.chill_player(id, BOLT_CHILL);
        }

        true
    }

    fn strike_enemy(&mut self, shot: &Shot) -> bool {
        let Some(index) = self
            .arena
            .scene
            .enemies
            .iter()
            .position(|enemy| enemy.alive() && near(enemy.area(), shot.position) <= HIT_SLACK)
        else {
            return false;
        };

        if shot.kind == ShotKind::Fireball {
            return true;
        }

        let enemy = &mut self.arena.scene.enemies[index];
        let freezes = enemy.species != Species::Spikes;

        match (shot.kind, shot.blow.weapon) {
            (ShotKind::IceBolt, _) if freezes => enemy.frozen = ICE_FREEZE,
            (ShotKind::Venom, _) => {
                enemy.poisoned = POISON_TICKS;
                enemy.mind.hurt_by = shot.blow.by;
            }
            (ShotKind::Arrow, Weapon::Bow(tier)) => {
                if tier >= CRYSTAL_BOW_TIER && freezes {
                    enemy.frozen = ICE_FREEZE;
                }

                if tier >= DEMON_BOW_TIER {
                    enemy.burning = DEMON_BOW_BURN;
                }
            }
            _ => {}
        }

        if shot.kind != ShotKind::Venom {
            self.damage_enemy(index, shot.damage, shot.blow);
        }

        true
    }
}
