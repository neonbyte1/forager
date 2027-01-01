//! Puzzles that react to what strikes the world: the eye statue, the monolith and
//! rune tablets, and handing every blow to whatever it reaches.

use crate::Sfx;
use glam::Vec2;

use super::power::{GAZE_CHARGE, THUNDER_CHARGE};
use super::{BRAZIER, CUBE, FROZEN_CHEST, MUSHROOM, hittable};
use crate::gather::pointed;
use crate::map::Area;
use crate::{Impact, MIRROR, Object, World};

/// Wants a shot from below.
pub const EYE: &str = "objEyeStatue";
/// Wants a sword in the night.
pub const MONOLITH: &str = "objPictographMonolith";
/// Decoration that shots pass through.
pub const RAINBOW: &str = "objRainbow";
pub(super) const RUNE_HINT: &str = "objRunicHint";
const EYE_CHEST: Vec2 = Vec2::new(0.0, 32.0);
const MONOLITH_CHEST: Vec2 = Vec2::new(0.0, -64.0);
/// The cosine of the five degrees a shot may be off straight up.
const UPWARDS: f32 = 0.996_194_7;
/// A shot this near to a box has hit it.
const SHOT_SLACK: f32 = 3.0;
/// An explosion reaches this much less far than its radius, and a skull brazier
/// only this near.
const BLAST_SLACK: f32 = 10.0;
const BRAZIER_SLACK: f32 = 40.0;
const DEMON_PICKAXE: u16 = 119;
const DEMON_BOW: u16 = 285;

impl World {
    /// The puzzle object a pickaxe pointed at `at` would hit, by somebody whose
    /// middle is `from`.
    pub(crate) fn puzzle_target(&self, from: Vec2, at: Vec2) -> Option<&Object> {
        self.map
            .objects()
            .iter()
            .filter(|object| hittable(&object.name) && pointed(object.area(), from, at))
            .map(|object| (object, object.area().distance(at)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(object, _)| object)
    }

    /// Whether the gear in this slot is `number` or better.
    fn carries(&self, number: u16) -> bool {
        crate::registry::item_number(number).is_some_and(|wanted| {
            crate::registry::category_of_item(wanted)
                .and_then(|category| self.worn(category.key))
                .is_some_and(|worn| crate::gear::tier(worn) >= crate::gear::tier(wanted.key))
        })
    }

    pub(super) fn react(&mut self) {
        for index in 0..self.impacts().len() {
            match self.impacts()[index] {
                Impact::Sword { area, from, cuts } => self.cut(area, from, cuts),
                Impact::Pickaxe { at, from } => self.chop(at, from),
                Impact::Arrow { at, direction } => {
                    self.strike_eye(at, direction);
                    self.shot_at_puzzle(at, at - direction);

                    if self.carries(DEMON_BOW)
                        && let Some(id) = self.shot_object(FROZEN_CHEST, at)
                    {
                        self.ignite(id);
                    }
                }
                Impact::Ice { at, direction } => {
                    self.strike_eye(at, direction);
                    self.shot_at_puzzle(at, at - direction);
                }
                Impact::Beam { from, to } => self.charge_along(from, to, THUNDER_CHARGE),
                Impact::Gaze { from, to } => self.charge_along(from, to, GAZE_CHARGE),
                Impact::Explosion { at, radius } => self.blasted(at, radius),
                Impact::Fire { .. } => {}
            }
        }
    }

    /// Arrows and bolts push cubes and shake mirrors.
    fn shot_at_puzzle(&mut self, at: Vec2, from: Vec2) {
        if let Some(id) = self.shot_object(CUBE, at)
            && let Some(cube) = self.object_at(id).cloned()
        {
            self.push(from, &cube);
        }

        if let Some(id) = self.shot_object(MIRROR, at) {
            self.shake_mirror(id);
        }
    }

    /// Explosions hit mushrooms, light skull braziers from closer and melt frozen
    /// chests.
    fn blasted(&mut self, at: Vec2, radius: f32) {
        let within = |object: &Object, slack: f32| object.area().distance(at) <= radius - slack;
        let hit: Vec<Object> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                object.name == MUSHROOM && within(object, BLAST_SLACK)
                    || object.name == BRAZIER && within(object, BRAZIER_SLACK)
            })
            .cloned()
            .collect();

        for object in hit {
            if object.name == MUSHROOM {
                self.hit_mushroom(&object);
            } else {
                self.light_brazier(&object);
            }
        }

        self.blast_chest(at, radius);
    }

    /// Any sword calls on the monolith; only the best cut mushrooms and push cubes.
    fn cut(&mut self, area: Area, from: Vec2, cuts: bool) {
        let struck: Vec<Object> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                [MONOLITH, MUSHROOM, CUBE, MIRROR].contains(&object.name.as_str())
                    && object.shape().overlaps(area)
            })
            .cloned()
            .collect();

        for object in struck {
            match object.name.as_str() {
                MONOLITH => self.strike_monolith(&object),
                MIRROR => self.shake_mirror(object.id),
                MUSHROOM if cuts => self.hit_mushroom(&object),
                CUBE if cuts => self.push(from, &object),
                _ => {}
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
            MIRROR => {
                self.sound(Sfx::HitRock);
                self.shake_mirror(object.id);
            }
            FROZEN_CHEST if self.carries(DEMON_PICKAXE) => {
                self.sound(Sfx::HitRock);
                self.ignite(object.id);
            }
            _ => {
                self.sound(crate::sound::hit_of(&object).unwrap_or(Sfx::HitRock));
                self.twitch(object.id);
            }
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
        self.sound(Sfx::Secret);
        self.reward(position + EYE_CHEST);
    }

    fn strike_monolith(&mut self, monolith: &Object) {
        if monolith.riddle.solved || !self.is_night(monolith.position) {
            return;
        }

        self.remember(monolith.id, |riddle| riddle.solved = true);
        self.reward(monolith.position + MONOLITH_CHEST);
    }

    /// Rune tablets over water go as soon as the game runs.
    pub(super) fn drown_rune_tablets(&mut self) {
        let drowned: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == RUNE_HINT && !self.map.walkable(object.position))
            .map(|object| object.id)
            .collect();

        for id in drowned {
            self.remove_object(id);
        }
    }
}
