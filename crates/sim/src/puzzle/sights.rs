//! Puzzles that react to what strikes the world: the eye statue and the monolith,
//! and handing every blow to whatever it reaches.

use glam::Vec2;

use super::{CUBE, FROZEN_CHEST, MUSHROOM, hittable};
use crate::map::Area;
use crate::{Impact, MIRROR, Object, REACH, World};

/// Wants a shot from below.
pub const EYE: &str = "objEyeStatue";
/// Wants a sword in the night.
pub const MONOLITH: &str = "objPictographMonolith";
/// Decoration that shots pass through.
pub const RAINBOW: &str = "objRainbow";
const EYE_CHEST: Vec2 = Vec2::new(0.0, 32.0);
const MONOLITH_CHEST: Vec2 = Vec2::new(0.0, -64.0);
/// The cosine of the five degrees a shot may be off straight up.
const UPWARDS: f32 = 0.996_194_7;
/// A shot this near to a box has hit it.
const SHOT_SLACK: f32 = 3.0;
const DEMON_PICKAXE: &str = "Forager.demonpickaxe";
const BOW: &str = "Forager.Bow";
const DEMON_BOW: &str = "Forager.demonbow";

const AIM_SLACK: f32 = 16.0;

impl World {
    /// The puzzle object a pickaxe swung from `from` towards `at` would hit.
    pub(crate) fn puzzle_target(&self, from: Vec2, at: Vec2) -> Option<&Object> {
        self.map
            .objects()
            .iter()
            .filter(|object| hittable(&object.name) && object.area().distance(from) <= REACH)
            .map(|object| (object, object.area().distance(at)))
            .filter(|&(_, distance)| distance <= AIM_SLACK)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(object, _)| object)
    }

    pub(super) fn react(&mut self) {
        for index in 0..self.impacts().len() {
            match self.impacts()[index] {
                Impact::Sword { area, from, .. } => self.cut(area, from),
                Impact::Pickaxe { at, from } => self.chop(at, from),
                Impact::Arrow { at, direction } => {
                    self.strike_eye(at, direction);

                    if self.gear_in(BOW) == Some(DEMON_BOW)
                        && let Some(id) = self.shot_object(FROZEN_CHEST, at)
                    {
                        self.ignite(id);
                    }
                }
                Impact::Ice { at, direction } => self.strike_eye(at, direction),
                Impact::Beam { from, to } => self.charge_along(from, to),
                Impact::Fire { .. } | Impact::Explosion { .. } => {}
            }
        }
    }

    fn cut(&mut self, area: Area, from: Vec2) {
        let struck: Vec<Object> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                [MONOLITH, MUSHROOM, CUBE, MIRROR].contains(&object.name.as_str())
                    && object.area().overlaps(area)
            })
            .cloned()
            .collect();

        for object in struck {
            match object.name.as_str() {
                MONOLITH => self.strike_monolith(&object),
                MUSHROOM => self.hit_mushroom(&object),
                MIRROR => self.turn_mirror(object.id),
                _ => self.push(from, &object),
            }
        }
    }

    fn chop(&mut self, at: Vec2, from: Vec2) {
        let Some(object) = self.puzzle_target(from, at).cloned() else {
            return;
        };

        match object.name.as_str() {
            MUSHROOM => self.hit_mushroom(&object),
            CUBE => self.push(from, &object),
            MIRROR => self.turn_mirror(object.id),
            FROZEN_CHEST if self.tool() == DEMON_PICKAXE => self.ignite(object.id),
            _ => self.twitch(object.id),
        }
    }

    /// The object of a name that a shot at `at` is hitting.
    fn shot_object(&self, name: &str, at: Vec2) -> Option<u32> {
        self.map
            .objects()
            .iter()
            .find(|object| object.name == name && object.area().distance(at) <= SHOT_SLACK)
            .map(|object| object.id)
    }

    fn strike_eye(&mut self, at: Vec2, direction: Vec2) {
        // Up on screen is towards smaller y.
        if -direction.y < UPWARDS {
            return;
        }

        let Some(eye) = self
            .shot_object(EYE, at)
            .and_then(|id| self.object_at(id))
            .filter(|eye| !eye.riddle.solved)
        else {
            return;
        };
        let (id, position) = (eye.id, eye.position);

        self.remember(id, |riddle| riddle.solved = true);
        self.reward(position + EYE_CHEST);
    }

    fn strike_monolith(&mut self, monolith: &Object) {
        if monolith.riddle.solved || !self.is_night(monolith.position) {
            return;
        }

        self.remember(monolith.id, |riddle| riddle.solved = true);
        self.reward(monolith.position + MONOLITH_CHEST);
    }
}
