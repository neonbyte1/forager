//! What is in the way and how it goes: breakable walls, vines, ice and doors. Also
//! what fire lights.

use crate::Sfx;
use glam::{Vec2, vec2};

use super::plan::{Plan, plan};
use super::{FIRE_BRAZIERS, Piece, Thing};
use crate::map::Area;
use crate::story::feat;
use crate::{ICE, Impact, World};

const SECRET_WORTH: f64 = 34.0;

/// A shot this near to a box has hit it.
const SHOT_SLACK: f32 = 3.0;
/// An explosion reaches this much less far than its radius.
const BLAST_SLACK: f32 = 10.0;
const VINE_BURN_TICKS: u16 = 120;
const THAW_PER_TICK: f32 = 0.33;
/// Ice this thin melts faster.
const THIN_ICE: f32 = 90.0;
const THIN_THAW_PER_TICK: f32 = 0.6;
/// Mirrors of the world are told of the thaw in steps of this much ice.
const THAW_STEP: f32 = 18.0;
/// Ticks from the last death, or the last of the ice, to the door being gone.
const OPENING_TICKS: u16 = 60;
const LIT: u8 = 1;
const DEMON_PICKAXE: u16 = 119;
/// Where the chests of the temple's braziers appear, from the room's corner.
const BRAZIER_CHESTS: [Vec2; 3] = [vec2(320.0, 536.0), vec2(352.0, 536.0), vec2(384.0, 536.0)];

/// Whether fire reached a box in the last step.
fn burnt(impacts: &[Impact], area: Area, explosions: bool) -> bool {
    impacts.iter().any(|impact| match *impact {
        Impact::Fire { at } => area.distance(at) <= SHOT_SLACK,
        Impact::Explosion { at, radius } => explosions && area.distance(at) <= radius - BLAST_SLACK,
        _ => false,
    })
}

impl World {
    /// Explosions, ice bolts and what shines break walls, for good.
    pub(super) fn break_walls(&mut self, pieces: &[Piece]) {
        for wall in pieces.iter().filter(|piece| piece.thing == Thing::Wall) {
            let Some(object) = self
                .map
                .objects()
                .iter()
                .find(|object| object.id == wall.id)
            else {
                continue;
            };
            let shape = object.shape();
            let broken = self.impacts().iter().any(|impact| match *impact {
                Impact::Explosion { at, radius } => shape.within(at, radius - BLAST_SLACK),
                Impact::Ice { at, .. } => shape.within(at, SHOT_SLACK),
                Impact::Beam { from, to } | Impact::Gaze { from, to } => shape.crosses(from, to),
                _ => false,
            });

            if !broken {
                continue;
            }

            if let Ok(instance) = i32::try_from(wall.instance) {
                self.dungeon.finds.secrets.retain(|&left| left != instance);
            }

            self.feat_add(feat::SECRETS, SECRET_WORTH);

            self.sound(Sfx::Secret);
            self.remove_object(wall.id);
        }
    }

    /// A fireball sets a vined wall alight; it is gone a little later, until the next
    /// visit.
    pub(super) fn burn_vines(&mut self, pieces: &[Piece]) {
        for vine in pieces.iter().filter(|piece| piece.thing == Thing::Vine) {
            let Some(shape) = self
                .map
                .objects()
                .iter()
                .find(|object| object.id == vine.id)
            else {
                continue;
            };
            let shape = shape.shape();
            let alight = self.impacts().iter().any(
                |impact| matches!(*impact, Impact::Fire { at } if shape.within(at, SHOT_SLACK)),
            );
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
                self.sound(Sfx::Secret);
                self.remove_object(vine.id);
            }
        }
    }

    /// Whether the demon pickaxe struck a box.
    fn scorched(&self, area: Area) -> bool {
        let demon = crate::registry::item_number(DEMON_PICKAXE)
            .is_some_and(|demon| crate::gear::tier(self.tool()) >= crate::gear::tier(demon.key));

        demon
            && self.impacts().iter().any(|impact| {
                matches!(*impact, Impact::Pickaxe { at, .. } if area.distance(at) <= SHOT_SLACK)
            })
    }

    /// Fire and the demon pickaxe light braziers and lanterns; all braziers
    /// together pay, and stay lit.
    pub(super) fn light_braziers(&mut self, pieces: &[Piece]) {
        let mut lit_now = None;
        let mut dark = false;

        for brazier in pieces {
            if !matches!(brazier.thing, Thing::Brazier | Thing::Lantern) || brazier.frame != 0 {
                continue;
            }

            if burnt(self.impacts(), brazier.area, true) || self.scorched(brazier.area) {
                self.switch(brazier.id, LIT);
                self.sound(Sfx::Torch);

                if brazier.thing == Thing::Brazier {
                    lit_now = Some(brazier.position);
                }
            } else {
                dark |= brazier.thing == Thing::Brazier;
            }
        }

        self.count_lanterns(pieces);

        if let Some(at) = lit_now
            && !dark
            && self.riddles.progress[FIRE_BRAZIERS] == 0
        {
            let corner = self.corner_of(at);

            self.riddles.progress[FIRE_BRAZIERS] = 1;
            self.sound(Sfx::Secret);
            self.chest_row(corner, BRAZIER_CHESTS);
        }
    }

    /// The share of the skull maze's lanterns that burn.
    fn count_lanterns(&mut self, pieces: &[Piece]) {
        let lanterns: Vec<u32> = pieces
            .iter()
            .filter(|piece| piece.thing == Thing::Lantern)
            .map(|piece| piece.id)
            .collect();
        let lit = self
            .map
            .objects()
            .iter()
            .filter(|object| object.frame != 0 && lanterns.contains(&object.id))
            .count();

        if lit > 0 {
            let share = lit as f64 / lanterns.len() as f64 * 100.0;

            self.feat_set(feat::SKULL_LANTERNS, share);
        }
    }

    /// An ice door that a laser reaches melts away.
    pub(super) fn melt(&mut self, pieces: &[Piece]) {
        for piece in pieces {
            if piece.thing != Thing::Door || !piece.frozen {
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
            let thawed = (before + THAW_PER_TICK + extra).min(ICE);

            riddle.thawed = thawed;
            riddle.burn -= 1;

            if thawed >= ICE
                || riddle.burn == 0
                || (thawed / THAW_STEP).floor() != (before / THAW_STEP).floor()
            {
                self.remember(piece.id, |_| {});
            }
        }
    }

    /// Enemy doors open when all they list are dead, ice doors once they are
    /// thawed, and key doors for the key of their colour that reaches them.
    pub(super) fn open_doors(&mut self, pieces: &[Piece]) {
        for door in pieces.iter().filter(|piece| piece.thing == Thing::Door) {
            match plan(door.instance) {
                Some(Plan::EnemyDoor { listed, .. }) => {
                    if listed.iter().any(|&enemy| self.enemy_alive(enemy)) {
                        self.dungeon.opening.remove(&door.id);
                    } else {
                        self.open_in_time(door.id);
                    }
                }
                Some(Plan::IceDoor { .. }) if !door.frozen => self.open_in_time(door.id),
                Some(Plan::KeyDoor { tint, .. }) => self.call_keys(door, tint as u8, pieces),
                _ => {}
            }
        }
    }

    fn open_in_time(&mut self, door: u32) {
        let ticks = self.dungeon.opening.entry(door).or_default();

        *ticks += 1;

        if *ticks >= OPENING_TICKS {
            self.dungeon.opening.remove(&door);
            self.sound(Sfx::Secret);
            self.remove_object(door);
        }
    }

    /// A carried key of the door's colour flies to it once its carrier is in the
    /// door's part of the dungeon; nobody has to touch the door.
    fn call_keys(&mut self, door: &Piece, colour: u8, pieces: &[Piece]) {
        let Some(zone) = self.zone_of(door.position) else {
            return;
        };

        for key in pieces.iter().filter(|piece| piece.thing == Thing::Key) {
            let Some(carry) = self.dungeon.carried.get(&key.id) else {
                continue;
            };
            let here = self
                .players
                .get(&carry.by)
                .is_some_and(|player| zone.contains(player.position));

            if carry.door.is_none() && key.frame == colour && here {
                self.dungeon.carried.insert(
                    key.id,
                    super::things::Carry {
                        door: Some(door.id),
                        ..*carry
                    },
                );
            }
        }
    }
}
