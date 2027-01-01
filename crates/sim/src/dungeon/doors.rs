//! What is in the way and how it goes: breakable walls, vines, ice and doors. Also
//! what fire lights.

use glam::{Vec2, vec2};

use super::plan::{Plan, plan};
use super::{Piece, Thing};
use crate::map::Area;
use crate::{ICE, Impact, World};

/// A shot this near to a box has hit it.
const SHOT_SLACK: f32 = 3.0;
const VINE_BURN_TICKS: u16 = 120;
const THAW_PER_TICK: f32 = 0.33;
/// Ice this thin melts faster.
const THIN_ICE: f32 = 90.0;
const THIN_THAW_PER_TICK: f32 = 0.6;
/// What is left of the ice when it breaks.
const LAST_ICE: f32 = 1.0;
/// Mirrors of the world are told of the thaw in steps of this much ice.
const THAW_STEP: f32 = 18.0;
/// Ticks from the last death to the door being gone.
const OPENING_TICKS: u16 = 60;
/// A player this close to a door touches it.
const TOUCH: f32 = 2.0;
const LIT: u8 = 1;
/// Where the chests of the temple's braziers appear, from the room's corner.
const BRAZIER_CHESTS: [Vec2; 3] = [vec2(320.0, 536.0), vec2(352.0, 536.0), vec2(384.0, 536.0)];

/// Whether fire reached a box in the last step.
fn burnt(impacts: &[Impact], area: Area, explosions: bool) -> bool {
    impacts.iter().any(|impact| match *impact {
        Impact::Fire { at } => area.distance(at) <= SHOT_SLACK,
        Impact::Explosion { at, radius } => explosions && area.distance(at) <= radius,
        _ => false,
    })
}

impl World {
    /// Explosions and ice bolts break walls, for good.
    pub(super) fn break_walls(&mut self, pieces: &[Piece]) {
        for wall in pieces.iter().filter(|piece| piece.thing == Thing::Wall) {
            let broken = self.impacts().iter().any(|impact| match *impact {
                Impact::Explosion { at, radius } => wall.area.distance(at) <= radius,
                Impact::Ice { at, .. } => wall.area.distance(at) <= SHOT_SLACK,
                _ => false,
            });

            if !broken {
                continue;
            }

            if let Ok(instance) = i32::try_from(wall.instance) {
                self.dungeon.finds.secrets.push(instance);
            }

            self.remove_object(wall.id);
        }
    }

    /// A fireball sets a vined wall alight; it is gone a little later, until the next
    /// visit.
    pub(super) fn burn_vines(&mut self, pieces: &[Piece]) {
        for vine in pieces.iter().filter(|piece| piece.thing == Thing::Vine) {
            let alight = burnt(self.impacts(), vine.area, false);
            let Some(object) = self.map.object_by_id(vine.id) else {
                continue;
            };

            if object.riddle.burn == 0 {
                if alight {
                    self.remember(vine.id, |riddle| riddle.burn = VINE_BURN_TICKS);
                }

                continue;
            }

            object.riddle.burn -= 1;

            if object.riddle.burn == 0 {
                self.remove_object(vine.id);
            }
        }
    }

    /// Fire lights braziers and lanterns; all braziers together pay.
    pub(super) fn light_braziers(&mut self, pieces: &[Piece]) {
        let mut lit_now = None;
        let mut dark = false;

        for brazier in pieces {
            if !matches!(brazier.thing, Thing::Brazier | Thing::Lantern) || brazier.frame != 0 {
                continue;
            }

            if burnt(self.impacts(), brazier.area, true) {
                self.switch(brazier.id, LIT);

                if brazier.thing == Thing::Brazier {
                    lit_now = Some(brazier.position);
                }
            } else {
                dark |= brazier.thing == Thing::Brazier;
            }
        }

        if let Some(at) = lit_now
            && !dark
        {
            let corner = self.corner_of(at);

            self.chest_row(corner, BRAZIER_CHESTS);
        }
    }

    /// Ice under a laser thaws; a door breaks, a key or chest comes free.
    pub(super) fn melt(&mut self, pieces: &[Piece]) {
        for piece in pieces {
            if !matches!(piece.thing, Thing::Door | Thing::Key | Thing::FrozenChest) {
                continue;
            }

            let Some(object) = self.map.object_by_id(piece.id) else {
                continue;
            };
            let riddle = &mut object.riddle;

            if riddle.burn == 0 {
                continue;
            }

            let before = riddle.thawed;
            let extra = if ICE - before < THIN_ICE {
                THIN_THAW_PER_TICK
            } else {
                0.0
            };
            let thawed = before + THAW_PER_TICK + extra;

            riddle.thawed = thawed;
            riddle.burn -= 1;

            if ICE - thawed <= LAST_ICE {
                if piece.thing == Thing::Door {
                    self.remove_object(piece.id);
                } else {
                    self.remember(piece.id, |riddle| {
                        riddle.thawed = ICE;
                        riddle.burn = 0;
                    });
                }
            } else if riddle.burn == 0
                || (thawed / THAW_STEP).floor() != (before / THAW_STEP).floor()
            {
                self.remember(piece.id, |_| {});
            }
        }
    }

    /// Enemy doors open when all they list are dead, key doors for who carries the
    /// key of their colour.
    pub(super) fn open_doors(&mut self, area: Area, pieces: &[Piece]) {
        for door in pieces.iter().filter(|piece| piece.thing == Thing::Door) {
            match plan(door.instance) {
                Some(Plan::EnemyDoor { listed, .. }) => {
                    if listed.iter().any(|&enemy| self.enemy_alive(enemy)) {
                        self.dungeon.opening.remove(&door.id);

                        continue;
                    }

                    let ticks = self.dungeon.opening.entry(door.id).or_default();

                    *ticks += 1;

                    if *ticks >= OPENING_TICKS {
                        self.dungeon.opening.remove(&door.id);
                        self.remove_object(door.id);
                    }
                }
                Some(Plan::KeyDoor { tint, .. }) => {
                    let opener = self
                        .dungeon
                        .carried
                        .iter()
                        .find(|&(&key, &carrier)| {
                            pieces.iter().any(|piece| {
                                piece.id == key && piece.frame == tint as u8 && !piece.frozen
                            }) && self.players.get(&carrier).is_some_and(|player| {
                                player.fighter.dead == 0 && area.contains(player.position)
                            }) && self
                                .body_of(carrier)
                                .is_some_and(|body| body.gap(door.area) <= TOUCH)
                        })
                        .map(|(&key, _)| key);

                    if let Some(key) = opener {
                        self.dungeon.carried.remove(&key);
                        self.remove_object(key);
                        self.remove_object(door.id);
                    }
                }
                _ => {}
            }
        }
    }
}
