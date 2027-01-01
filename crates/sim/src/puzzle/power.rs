//! Receptors, which beams, the thunderbound and, in the desert tower, electric
//! cubes charge, and the cubes that are pushed and pulled there.

use crate::Sfx;
use std::collections::BTreeMap;

use glam::Vec2;

use super::{CHEST_SMALL, DESERT_SEAL};
use crate::map::Area;
use crate::vitals::buff;
use crate::{Change, Object, PlayerId, World};

pub const RECEPTOR: &str = "objReceptorBig";
pub const CUBE: &str = "objElectricCube";
const DARK: u8 = 0;
const LIT: u8 = 8;
/// Ticks a thunder rod and a watcher's gaze leave a receptor charged.
pub(super) const THUNDER_CHARGE: u8 = 30;
pub(super) const GAZE_CHARGE: u8 = 5;
const THUNDERBOUND_REACH: f32 = 32.0;
const CUBE_REACH: f32 = 24.0;
/// Ticks between a lit overworld receptor and its chests.
const PAYING_TICKS: u16 = 60;
const PAYING_CHESTS: [(f32, f32); 4] = [(-32.0, -32.0), (32.0, -32.0), (-32.0, 32.0), (32.0, 32.0)];
/// The receptors of the desert tower that have to be lit, alone, from the room's
/// corner.
const REQUIRED: [(f32, f32); 7] = [
    (288.0, 336.0),
    (352.0, 336.0),
    (352.0, 400.0),
    (416.0, 400.0),
    (416.0, 464.0),
    (352.0, 528.0),
    (416.0, 528.0),
];
/// Pixels per tick of a hit cube, of a pulled one, and what it loses every tick.
const PUSH_SPEED: f32 = 3.0;
const PULL_SPEED: f32 = 1.5;
/// Pixels per tick a player steps back while pulling.
const PULL_STEP: f32 = 1.0;
const FRICTION: f32 = 0.15;
/// How far to either side a cube looks for a way past a corner.
const CORNER_LOOK: f32 = 8.0;

/// A speed after a tick of friction.
fn slowed(speed: f32) -> f32 {
    speed.signum() * (speed.abs() - FRICTION).max(0.0)
}

impl World {
    /// Sends a cube away from `from`.
    pub(super) fn push(&mut self, from: Vec2, cube: &Object) {
        self.sound(Sfx::ElectricHit);
        self.impel(from, cube, PUSH_SPEED);
    }

    /// Draws a cube that was moved before towards the player, who steps back with
    /// it.
    pub(super) fn pull(&mut self, player: PlayerId, cube: &Object) {
        if !self.riddles.moved.contains(&cube.id) {
            return;
        }

        let Some(from) = self.players.get(&player).map(|player| player.position) else {
            return;
        };
        let velocity = self.impel(from, cube, -PULL_SPEED);

        self.sound(Sfx::UseStructure);

        if let Some(player) = self.players.get_mut(&player) {
            player.velocity = velocity.signum() * velocity.abs().min(Vec2::splat(PULL_STEP));
        }
    }

    /// Along each axis on which `from` is beyond the cube's box.
    fn impel(&mut self, from: Vec2, cube: &Object, speed: f32) -> Vec2 {
        let area = cube.area();
        let away = |from: f32, min: f32, max: f32| {
            if from < min {
                speed
            } else if from > max {
                -speed
            } else {
                0.0
            }
        };
        let velocity = Vec2::new(
            away(from.x, area.min.x, area.max.x),
            away(from.y, area.min.y, area.max.y),
        );

        self.twitch(cube.id);

        if velocity != Vec2::ZERO {
            self.riddles.sliding.insert(cube.id, velocity);
            self.riddles.moved.insert(cube.id);
        }

        velocity
    }

    /// Cubes move a pixel at a time, slow down on each axis by itself and stop at
    /// anything solid. One that catches a corner slips round it, which is how they
    /// get into ways no wider than themselves.
    pub(super) fn slide_cubes(&mut self) {
        let sliding = std::mem::take(&mut self.riddles.sliding);

        for (id, velocity) in sliding {
            let Some(cube) = self.object_at(id) else {
                continue;
            };
            let (from, extent) = (cube.position, cube.extent);
            let velocity = Vec2::new(slowed(velocity.x), slowed(velocity.y));
            let mut at = from;

            for (axis, side, speed) in [
                (Vec2::Y, Vec2::X, velocity.y),
                (Vec2::X, Vec2::Y, velocity.x),
            ] {
                if speed != 0.0 {
                    at = self.slide_along(extent, at, axis * speed.signum(), side, speed.abs());
                }
            }

            if at != from {
                let change = Change::Moved(id, at);

                self.apply(change.clone());
                self.changes.push(change);
            }

            if velocity != Vec2::ZERO {
                self.riddles.sliding.insert(id, velocity);
            }
        }
    }

    fn slide_along(&self, extent: Area, mut at: Vec2, way: Vec2, side: Vec2, speed: f32) -> Vec2 {
        for _ in 0..speed.ceil() as u32 {
            if self.blocks_cube(extent, at, at + way) {
                break;
            }

            at += way;
        }

        for nudge in [-side, side] {
            if !self.blocks_cube(extent, at, at + nudge * CORNER_LOOK + way) {
                at += nudge;
            }
        }

        at
    }

    /// As what is solid blocks, but a barrier only stops a cube while shut.
    fn blocks_cube(&self, extent: Area, from: Vec2, to: Vec2) -> bool {
        let (before, after) = (extent.at(from), extent.at(to));

        self.map.objects().iter().any(|object| {
            object.solid
                && (object.name != crate::BARRIER || object.frame == 0)
                && object.shape().overlaps(after)
                && !object.shape().overlaps(before)
        })
    }

    /// A beam charges the receptors it crosses, of the towers and of the tomb.
    pub(super) fn charge_along(&mut self, from: Vec2, to: Vec2, ticks: u8) {
        let crossed: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                [RECEPTOR, crate::DUNGEON_RECEPTOR].contains(&object.name.as_str())
                    && crate::combat::crosses(object.area(), from, to)
            })
            .map(|object| object.id)
            .collect();

        for id in crossed {
            let left = self.riddles.charged.entry(id).or_default();

            *left = (*left).max(ticks);
        }
    }

    /// Whether anything charges a receptor now.
    fn powered(&self, receptor: &Object) -> bool {
        let area = receptor.area();

        self.riddles.charged.contains_key(&receptor.id)
            || (self.has_buff(buff::THUNDERBOUND)
                && self.players.iter().any(|(&id, player)| {
                    player.fighter.dead == 0
                        && self
                            .body_of(id)
                            .is_some_and(|body| body.gap(area) <= THUNDERBOUND_REACH)
                }))
            || (!self.outdoors(receptor.position)
                && self
                    .map
                    .objects()
                    .iter()
                    .any(|cube| cube.name == CUBE && cube.area().gap(area) <= CUBE_REACH))
    }

    pub(super) fn charge_receptors(&mut self) {
        let receptors: Vec<(Object, bool)> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == RECEPTOR)
            .map(|receptor| (receptor.clone(), self.powered(receptor)))
            .collect();

        self.riddles.charged.retain(|_, ticks| {
            *ticks -= 1;

            *ticks > 0
        });

        // For each room: lit receptors that should be, less those that should not.
        let mut towers: BTreeMap<usize, i32> = BTreeMap::new();

        for (receptor, powered) in &receptors {
            let id = receptor.id;

            if self.outdoors(receptor.position) {
                self.light_single(receptor, *powered);

                continue;
            }

            let lit = *powered || receptor.riddle.solved;

            if lit != (receptor.frame == LIT) {
                self.sound(if lit {
                    Sfx::ReceptorOn
                } else {
                    Sfx::ReceptorOff
                });
            }

            self.switch(id, if lit { LIT } else { DARK });

            let Some((number, room)) = self
                .map
                .rooms()
                .iter()
                .enumerate()
                .find(|(_, room)| room.area.contains(receptor.position))
            else {
                continue;
            };
            let required = REQUIRED.contains(&(receptor.position - room.area.min).into());

            *towers.entry(number).or_default() += match (*powered, required) {
                (false, _) => 0,
                (true, true) => 1,
                (true, false) => -1,
            };
        }

        for (room, lit) in towers {
            if lit == REQUIRED.len() as i32 && !self.owns(DESERT_SEAL.category) {
                self.power_tower(room, &receptors);
            }
        }
    }

    /// The single receptor of the overworld stays lit and pays a little later.
    fn light_single(&mut self, receptor: &Object, powered: bool) {
        let id = receptor.id;

        if receptor.riddle.solved {
            return;
        }

        if powered && !self.riddles.paying.contains_key(&id) {
            self.riddles.paying.insert(id, PAYING_TICKS);
            self.switch(id, LIT);
            self.sound(Sfx::ReceptorOn);

            return;
        }

        let Some(left) = self.riddles.paying.get_mut(&id) else {
            // Lit when the game was saved, before it paid.
            if receptor.frame != DARK {
                self.sound(Sfx::ReceptorOff);
            }

            self.switch(id, DARK);

            return;
        };

        *left -= 1;

        if *left > 0 {
            return;
        }

        self.riddles.paying.remove(&id);
        self.remember(id, |riddle| riddle.solved = true);

        for (x, y) in PAYING_CHESTS {
            self.spawn(CHEST_SMALL, receptor.position + Vec2::new(x, y), 0);
        }

        self.changes.push(Change::Solved(receptor.position));
    }

    fn power_tower(&mut self, room: usize, receptors: &[(Object, bool)]) {
        let area = self.map.rooms()[room].area;
        let Some(player) = self
            .players
            .iter()
            .find(|(_, player)| area.contains(player.position))
            .map(|(&id, _)| id)
        else {
            return;
        };

        for (receptor, _) in receptors {
            if area.contains(receptor.position) {
                self.remember(receptor.id, |riddle| riddle.solved = true);
                self.switch(receptor.id, LIT);
            }
        }

        self.solve(DESERT_SEAL, player);
    }
}
