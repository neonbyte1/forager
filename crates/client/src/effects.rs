//! What moves only for the eyes: debris, collapsing objects, hopping drops, shaking.

use std::collections::{BTreeMap, BTreeSet};

use forager_sim::Object;
use macroquad::prelude::*;

use crate::scenery::Scenery;
use crate::session::Hit;

/// How long a struck object trembles, in seconds.
const SHAKE_SECONDS: f64 = 0.15;
/// How fast it trembles, in radians per second.
const SHAKE_SPEED: f64 = 80.0;
/// World pixels to either side.
const SHAKE_DISTANCE: f32 = 1.5;
const COLLAPSE_SECONDS: f64 = 0.2;
const DEBRIS_SECONDS: f64 = 0.5;
const DEBRIS_PER_HIT: usize = 5;
const DEBRIS_PER_BREAK: usize = 14;
const DEBRIS_SIZE: f32 = 2.0;
/// World pixels per second, and per second squared.
const DEBRIS_SPEED: f32 = 45.0;
const GRAVITY: f32 = 160.0;
const HOP_SECONDS: f64 = 0.35;
const HOP_HEIGHT: f32 = 10.0;

struct Debris {
    from: Vec2,
    velocity: Vec2,
    color: Color,
    born: f64,
}

struct Collapse {
    sprite: String,
    position: Vec2,
    born: f64,
}

/// What is remembered of an object, which is gone by the time its end is shown.
struct Known {
    sprite: String,
    position: Vec2,
    middle: Vec2,
}

#[derive(Default)]
pub struct Effects {
    known: BTreeMap<u32, Known>,
    shaking: BTreeMap<u32, f64>,
    debris: Vec<Debris>,
    collapses: Vec<Collapse>,
    /// When each drop on the ground appeared.
    drops: BTreeMap<u32, f64>,
    started: bool,
}

impl Effects {
    pub fn new(objects: &[Object]) -> Self {
        let known = objects
            .iter()
            .filter_map(|object| {
                let area = object.area();
                let known = Known {
                    sprite: object.sprite.clone()?,
                    position: object.position,
                    middle: (area.min + area.max) * 0.5,
                };

                Some((object.id, known))
            })
            .collect();

        Self {
            known,
            ..Self::default()
        }
    }

    pub fn hit(&mut self, hit: Hit, scenery: &Scenery, now: f64) {
        let (id, count) = match hit {
            Hit::Struck(id) => {
                self.shaking.insert(id, now + SHAKE_SECONDS);

                (id, DEBRIS_PER_HIT)
            }
            Hit::Broke(id) => (id, DEBRIS_PER_BREAK),
        };
        let Some(known) = self.known.get(&id) else {
            return;
        };
        let color = scenery.color(&known.sprite);

        for index in 0..count {
            // Spread evenly upwards and sideways, at two speeds.
            let angle = -std::f32::consts::PI * (index as f32 + 0.5) / count as f32;
            let speed = DEBRIS_SPEED * if index % 2 == 0 { 1.0 } else { 0.6 };

            self.debris.push(Debris {
                from: known.middle,
                velocity: vec2(angle.cos(), angle.sin()) * speed,
                color,
                born: now,
            });
        }

        if matches!(hit, Hit::Broke(_)) {
            self.collapses.push(Collapse {
                sprite: known.sprite.clone(),
                position: known.position,
                born: now,
            });
        }
    }

    /// Notes which drops are new, and forgets what has run its course.
    pub fn update(&mut self, drops: impl Iterator<Item = u32>, now: f64) {
        let present: BTreeSet<u32> = drops.collect();
        // What already lay there when the game began does not hop.
        let born = if self.started { now } else { now - HOP_SECONDS };

        self.started = true;
        self.drops.retain(|id, _| present.contains(id));

        for id in present {
            self.drops.entry(id).or_insert(born);
        }

        self.shaking.retain(|_, until| *until > now);
        self.debris.retain(|d| now - d.born < DEBRIS_SECONDS);
        self.collapses.retain(|c| now - c.born < COLLAPSE_SECONDS);
    }

    /// How far a struck object is drawn from where it stands.
    pub fn shake(&self, id: u32, now: f64) -> Vec2 {
        if self.shaking.contains_key(&id) {
            vec2((now * SHAKE_SPEED).sin() as f32 * SHAKE_DISTANCE, 0.0)
        } else {
            Vec2::ZERO
        }
    }

    /// How high above the ground a new drop is.
    pub fn hop(&self, drop: u32, now: f64) -> f32 {
        self.drops.get(&drop).map_or(0.0, |born| {
            let share = ((now - born) / HOP_SECONDS).clamp(0.0, 1.0) as f32;

            (share * std::f32::consts::PI).sin() * HOP_HEIGHT
        })
    }

    pub fn draw(&self, scenery: &Scenery, view: Rect, scale: f32, now: f64) {
        for collapse in &self.collapses {
            let share = ((now - collapse.born) / COLLAPSE_SECONDS) as f32;

            scenery.draw_collapse(&collapse.sprite, collapse.position, share, view, scale);
        }

        for debris in &self.debris {
            let age = (now - debris.born) as f32;
            let fall = vec2(0.0, GRAVITY * age * age * 0.5);
            let at = (debris.from + debris.velocity * age + fall - view.point()) * scale;
            let size = DEBRIS_SIZE * scale;

            draw_rectangle(at.x, at.y, size, size, debris.color);
        }
    }
}
