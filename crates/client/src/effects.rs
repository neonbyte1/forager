//! What moves only for the eyes: debris, collapsing objects, hopping drops, shaking.

use std::collections::{BTreeMap, BTreeSet};

use forager_sim::{MUSHROOM, Object, ShotKind, World};
use macroquad::prelude::*;
use macroquad::rand::gen_range;

use crate::hud::elastic;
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
/// How long and how far the screen shakes when a puzzle pays.
const QUAKE_SECONDS: f64 = 0.5;
const QUAKE_DISTANCE: f32 = 3.0;
/// The colour of each mushroom, by its frame.
const MUSHROOM_COLORS: [Color; 6] = [RED, YELLOW, PURPLE, BLUE, ORANGE, GREEN];
const STEPS: f32 = 60.0;
/// A stalled frame catches up no further than this.
const MOST_STEPS: f32 = 6.0;
const MOTE_GREEN: f32 = 128.0 / 255.0;
const MOTE_KEEP: f32 = 0.95;
const MOTE_DIRECTION: (f32, f32) = (30.0, 150.0);
const MOTE_SPEED: (f32, f32) = (0.2, 0.6);
const MOTE_SIZE: (f32, f32) = (3.0, 6.0);
const MOTE_TICKS: f32 = 200.0;
const BOLT_MOTE_PERCENT: f32 = 45.0;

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
    /// What flies off, where the sprite as a whole does not say.
    color: Option<Color>,
}

impl Mote {
    fn new(at: Vec2) -> Self {
        let direction = gen_range(MOTE_DIRECTION.0, MOTE_DIRECTION.1).to_radians();
        let speed = gen_range(MOTE_SPEED.0, MOTE_SPEED.1);

        Self {
            at,
            step: vec2(direction.cos(), -direction.sin()) * speed,
            size: gen_range(MOTE_SIZE.0, MOTE_SIZE.1),
            age: 0.0,
        }
    }

    fn radius(&self) -> f32 {
        elastic(self.size, 0.0, self.age, MOTE_TICKS)
    }
}

fn remember(object: &Object) -> Option<(u32, Known)> {
    let area = object.area();
    let known = Known {
        sprite: object.sprite.clone()?,
        position: object.position,
        middle: (area.min + area.max) * 0.5,
        color: (object.name == MUSHROOM)
            .then(|| MUSHROOM_COLORS.get(usize::from(object.frame)).copied())
            .flatten(),
    };

    Some((object.id, known))
}

/// A green dot rising off what is poisoned (`objSmallWhiteCircle`).
struct Mote {
    at: Vec2,
    step: Vec2,
    size: f32,
    age: f32,
}

#[derive(Default)]
pub struct Effects {
    motes: Vec<Mote>,
    /// Steps of the original's sixty a second that no mote has been made for.
    pending: f32,
    known: BTreeMap<u32, Known>,
    shaking: BTreeMap<u32, f64>,
    debris: Vec<Debris>,
    collapses: Vec<Collapse>,
    /// When each drop on the ground appeared.
    drops: BTreeMap<u32, f64>,
    started: bool,
    /// Until when the screen shakes.
    quaking: f64,
}

impl Effects {
    pub fn new(objects: &[Object]) -> Self {
        let known = objects.iter().filter_map(remember).collect();

        Self {
            known,
            ..Self::default()
        }
    }

    pub fn hit(&mut self, hit: Hit, objects: &[Object], scenery: &Scenery, now: f64) {
        let (id, count) = match hit {
            // A dummy shakes by the blow itself, which comes with this.
            Hit::Harmed(..) => return,
            Hit::Struck(id) => {
                self.shaking.insert(id, now + SHAKE_SECONDS);

                (id, DEBRIS_PER_HIT)
            }
            Hit::Broke(id) => (id, DEBRIS_PER_BREAK),
            Hit::Solved => {
                self.quaking = now + QUAKE_SECONDS;

                return;
            }
            Hit::Appeared(id) => {
                self.known.extend(
                    objects
                        .iter()
                        .find(|object| object.id == id)
                        .and_then(remember),
                );

                return;
            }
        };
        let Some(known) = self.known.get(&id) else {
            return;
        };
        let color = known.color.unwrap_or_else(|| scenery.color(&known.sprite));
        let middle = known.middle;

        self.scatter(middle, color, count, now);

        let Some(known) = self.known.get(&id) else {
            return;
        };

        if matches!(hit, Hit::Broke(_)) {
            self.collapses.push(Collapse {
                sprite: known.sprite.clone(),
                position: known.position,
                born: now,
            });
        }
    }

    /// Bits flying from a point, for what leaves no picture behind.
    pub fn burst(&mut self, at: Vec2, color: Color, now: f64) {
        self.scatter(at, color, DEBRIS_PER_BREAK, now);
    }

    /// Spread evenly upwards and sideways, at two speeds.
    fn scatter(&mut self, from: Vec2, color: Color, count: usize, now: f64) {
        for index in 0..count {
            let angle = -std::f32::consts::PI * (index as f32 + 0.5) / count as f32;
            let speed = DEBRIS_SPEED * if index % 2 == 0 { 1.0 } else { 0.6 };

            self.debris.push(Debris {
                from,
                velocity: vec2(angle.cos(), angle.sin()) * speed,
                color,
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

    /// Moves the motes on and gives off new ones: one a step from all that is
    /// poisoned, and one most other steps from a venomous bolt.
    pub fn poison(&mut self, world: &World, seconds: f32) {
        self.pending = (self.pending + seconds * STEPS).min(MOST_STEPS);

        while self.pending >= 1.0 {
            self.pending -= 1.0;

            self.motes.retain_mut(|mote| {
                mote.age += 1.0;
                mote.at += mote.step;

                mote.radius() > 0.0
            });

            let scene = world.scene();
            let objects = world
                .map()
                .objects()
                .iter()
                .filter(|object| scene.envenomed.contains(&object.id))
                .map(|object| object.position);
            let enemies = scene
                .enemies
                .iter()
                .filter(|enemy| enemy.poisoned > 0)
                .map(|enemy| enemy.position);

            for at in objects.chain(enemies) {
                let off = vec2(gen_range(-6.0, 6.0), gen_range(-6.0, 4.0));

                self.motes.push(Mote::new(at + off));
            }

            for shot in &scene.shots {
                if shot.kind == ShotKind::Venom && gen_range(0.0, 100.0) <= BOLT_MOTE_PERCENT {
                    let off = vec2(gen_range(-4.0, 4.0), gen_range(-4.0, 4.0));

                    self.motes.push(Mote::new(shot.position + off));
                }
            }
        }
    }

    /// How far a struck object is drawn from where it stands.
    pub fn shake(&self, id: u32, now: f64) -> Vec2 {
        if self.shaking.contains_key(&id) {
            vec2((now * SHAKE_SPEED).sin() as f32 * SHAKE_DISTANCE, 0.0)
        } else {
            Vec2::ZERO
        }
    }

    /// Shakes the whole picture for a moment.
    pub fn jolt(&mut self, now: f64) {
        self.quaking = now + QUAKE_SECONDS;
    }

    /// How far the whole picture is moved.
    pub fn quake(&self, now: f64) -> Vec2 {
        if self.quaking > now {
            vec2(0.0, (now * SHAKE_SPEED).sin() as f32 * QUAKE_DISTANCE)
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

        for mote in &self.motes {
            // It pales towards white by a twentieth each step.
            let pale = 1.0 - MOTE_KEEP.powf(mote.age);
            let color = Color::new(pale, MOTE_GREEN + (1.0 - MOTE_GREEN) * pale, pale, 1.0);
            let at = (mote.at - view.point()) * scale;

            draw_circle(at.x, at.y, mote.radius() * scale, color);
        }
    }
}
