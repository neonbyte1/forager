//! What the sky of Forager 4.1.9 does: the particles of its weather, lightning,
//! stars coming down and the flash of the screen.

use std::collections::BTreeSet;

use anyhow::Result;
use forager_assets::Assets;
use forager_sim::{DUST, RAIN, SNOW, WEATHERS, World, weather_region};
use macroquad::miniquad::{BlendFactor, BlendValue};
use macroquad::prelude::*;
use macroquad::rand::gen_range;

use crate::audio::{Audio, sound};
use crate::gui::faded;
use crate::lighting::material;
use crate::sprite::{Animation, texture};

const TICKS_PER_SECOND: f32 = 60.0;
const RAIN_SPRITE: &str = "sprRainBig";
const SNOW_SPRITE: &str = "sprSnowBig";
const STAR_SPRITE: &str = "sprStarfall";
const SHADOW_SPRITE: &str = "sprShadow";
/// Ticks a called star takes to come down, and the pixels it falls in each.
const STAR_FALL: f32 = 168.0;
const STAR_SPEED: f32 = 4.0;
const SHADOW_GROWTH: f32 = 3.0;
/// The meteor is drawn turned by 315 degrees, the way of the original's.
const STAR_TURN: f32 = std::f32::consts::FRAC_PI_4;
/// Chances in a hundred per tick of a spark and a puff behind the meteor.
const SPARKS: f32 = 85.0;
const PUFFS: f32 = 36.0;
const IMPACT_FLASH: f32 = 0.85;
/// How much of the flash goes each tick.
const FLASH_FADE: f32 = 0.025;
const THUNDER_REACH: f32 = 1000.0;
const THUNDER_PITCH: f32 = 0.3;
const BOLT_ABOVE: f32 = 10.0;
const BOLT_SWAY: f32 = 10.0;
const BOLT_PIECES: u16 = 8;
const BOLT_JAG: f32 = 6.0;
/// The colours the trivia washes the ground between, as hues of the full circle,
/// the seconds a sway takes, and how much of the wash comes or goes each tick.
const WASH_HUES: [f32; 2] = [0.0, 292.0 / 360.0];
const WASH_SECONDS: f64 = 30.0;
const WASH_STEP: f32 = 0.08;
/// Grey laid over the wash, as a share of it.
const WASH_GREY: f32 = 0.25;
const WASH_MUTE: Color = Color::new(128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0, 1.0);
/// The engine's own smoke shape, and its side in pixels.
const SMOKE_SHAPE: &str = "pt_shape_smoke";
const PUFF_SIDE: u16 = 64;

/// A kind of particle: what `WeatherControl` sets for it.
struct Look {
    life: (f32, f32),
    /// Degrees, counted anticlockwise from east.
    direction: (f32, f32),
    speed: (f32, f32),
    size: (f32, f32),
    growth: f32,
    alpha: [f32; 3],
    colors: [Color; 3],
    added: bool,
}

const fn rgb(red: u8, green: u8, blue: u8) -> Color {
    Color::from_rgba(red, green, blue, 255)
}

/// By weather: snow, dust, rain and smoke.
const LOOKS: [Look; WEATHERS] = [
    Look {
        life: (40.0, 90.0),
        direction: (225.0, 305.0),
        speed: (0.06, 1.0),
        size: (0.2, 0.4),
        growth: 0.0,
        alpha: [0.2, 1.0, 0.0],
        colors: [WHITE, rgb(203, 219, 252), rgb(99, 155, 255)],
        added: true,
    },
    Look {
        life: (60.0, 90.0),
        direction: (350.0, 395.0),
        speed: (1.56, 2.5),
        size: (1.0, 1.5),
        growth: 0.01,
        alpha: [0.0, 0.6, 0.0],
        colors: [rgb(102, 57, 49), rgb(217, 160, 102), rgb(223, 113, 38)],
        added: false,
    },
    Look {
        life: (60.0, 95.0),
        direction: (270.0, 270.0),
        speed: (3.83, 7.5),
        size: (0.8, 1.5),
        growth: -0.01,
        alpha: [0.75, 0.9, 0.0],
        colors: [rgb(34, 32, 52), rgb(63, 63, 116), rgb(48, 96, 130)],
        added: true,
    },
    Look {
        life: (90.0, 140.0),
        direction: (55.0, 85.0),
        speed: (0.2, 0.26),
        size: (1.5, 2.0),
        growth: 0.01,
        alpha: [0.0, 0.6, 0.0],
        colors: [rgb(27, 33, 41), rgb(27, 33, 41), rgb(132, 126, 135)],
        added: false,
    },
];
/// Sparks behind a falling star: yellow turning red, and dark puffs.
const SPARK: Look = Look {
    life: (10.0, 20.0),
    direction: (45.0, 135.0),
    speed: (0.1, 0.3),
    size: (0.1, 0.15),
    growth: 0.0,
    alpha: [1.0, 0.8, 0.0],
    colors: [YELLOW, ORANGE, RED],
    added: true,
};
const PUFF: Look = Look {
    life: (20.0, 40.0),
    direction: (60.0, 120.0),
    speed: (0.1, 0.4),
    size: (0.2, 0.4),
    growth: 0.005,
    alpha: [0.4, 0.3, 0.0],
    colors: [GRAY, GRAY, DARKGRAY],
    added: false,
};

#[derive(Clone, Copy)]
enum Shape {
    Rain,
    Snow,
    Soft,
}

struct Particle {
    look: &'static Look,
    shape: Shape,
    at: Vec2,
    step: Vec2,
    size: f32,
    age: f32,
    life: f32,
}

impl Particle {
    fn new(look: &'static Look, shape: Shape, at: Vec2) -> Self {
        let direction = gen_range(look.direction.0, look.direction.1 + f32::EPSILON).to_radians();
        let speed = gen_range(look.speed.0, look.speed.1 + f32::EPSILON);

        Self {
            look,
            shape,
            at,
            // Upwards is up on the screen, whose rows count downwards.
            step: vec2(direction.cos(), -direction.sin()) * speed,
            size: gen_range(look.size.0, look.size.1),
            age: 0.0,
            life: gen_range(look.life.0, look.life.1),
        }
    }

    /// The colour and strength at this point of its life.
    fn color(&self) -> Color {
        let share = (self.age / self.life).clamp(0.0, 1.0) * 2.0;
        let (from, part) = if share < 1.0 {
            (0, share)
        } else {
            (1, share - 1.0)
        };
        let blend = |from: f32, to: f32| from + (to - from) * part;
        let (a, b) = (self.look.colors[from], self.look.colors[from + 1]);

        Color::new(
            blend(a.r, b.r),
            blend(a.g, b.g),
            blend(a.b, b.b),
            blend(self.look.alpha[from], self.look.alpha[from + 1]),
        )
    }
}

pub struct Atmosphere {
    rain: Animation,
    snow: Animation,
    star: Animation,
    shadow: Animation,
    soft: Texture2D,
    /// Adds what is drawn to the picture, as the rain, the snow and the sparks are.
    add: Material,
    particles: Vec<Particle>,
    /// Strength and rate of each weather that ever was on here: its emitter is
    /// never cleared, as in the original.
    streams: [Option<(f32, f32)>; WEATHERS],
    flash: f32,
    /// How far in the wash of the trivia is.
    washed: f32,
    /// Where stars were coming down a moment ago.
    falling: Vec<(Vec2, u16)>,
    /// The bolts already heard.
    bolts: BTreeSet<(u32, u32)>,
    in_void: bool,
    /// Ticks not yet simulated.
    pending: f32,
}

impl Atmosphere {
    pub fn load(assets: &mut Assets) -> Result<Self> {
        Ok(Self {
            rain: Animation::load(assets, RAIN_SPRITE)?,
            snow: Animation::load(assets, SNOW_SPRITE)?,
            star: Animation::load(assets, STAR_SPRITE)?,
            shadow: Animation::load(assets, SHADOW_SPRITE)?,
            soft: texture(&assets.particle_shape(SMOKE_SHAPE)?),
            add: material(
                BlendFactor::Value(BlendValue::SourceAlpha),
                BlendFactor::One,
            )?,
            particles: Vec::new(),
            streams: [None; WEATHERS],
            flash: 0.0,
            washed: 0.0,
            falling: Vec::new(),
            bolts: BTreeSet::new(),
            in_void: false,
            pending: 0.0,
        })
    }

    /// Flashes the screen this strongly.
    pub fn flash(&mut self, strength: f32) {
        self.flash = self.flash.max(strength);
    }

    /// Moves everything on. Returns whether a star has just landed.
    pub fn update(
        &mut self,
        world: &World,
        audio: &mut Audio,
        ear: Vec2,
        weather: bool,
        elapsed: f32,
    ) -> bool {
        // Another room of the game keeps no particles.
        if std::mem::replace(&mut self.in_void, world.in_void()) != world.in_void() {
            self.particles.clear();
            self.streams = [None; WEATHERS];
        }

        let scene = world.scene();
        let landed = self
            .falling
            .iter()
            .any(|&(at, left)| left <= 2 && !scene.falling.iter().any(|&(other, _)| other == at));

        self.falling.clone_from(&scene.falling);

        if landed {
            self.flash(IMPACT_FLASH);
        }

        for bolt in &scene.bolts {
            if self
                .bolts
                .insert((bolt.at.x.to_bits(), bolt.at.y.to_bits()))
            {
                let near = ((THUNDER_REACH - bolt.at.distance(ear)) / THUNDER_REACH).max(0.0);

                self.flash(near);
                audio.play_tuned(sound::THUNDER, near, THUNDER_PITCH + 2.0 * near);
            }
        }

        if scene.bolts.is_empty() {
            self.bolts.clear();
        }

        for (stream, spell) in self.streams.iter_mut().zip(scene.weather) {
            *stream = spell.or(*stream);
        }

        self.pending = (self.pending + elapsed * TICKS_PER_SECOND).min(TICKS_PER_SECOND);

        while self.pending >= 1.0 {
            self.pending -= 1.0;
            self.tick(world, weather && !world.in_void());
        }

        landed
    }

    fn tick(&mut self, world: &World, weather: bool) {
        self.flash = (self.flash - FLASH_FADE).max(0.0);

        self.particles.retain_mut(|particle| {
            particle.age += 1.0;
            particle.at += particle.step;
            particle.size = (particle.size + particle.look.growth).max(0.0);

            particle.age < particle.life
        });

        for &(at, left) in &world.scene().falling {
            let above = at - Vec2::splat(f32::from(left) * STAR_SPEED);

            if gen_range(0.0, 100.0) <= SPARKS {
                let across = gen_range(-10.0, 10.0);

                self.particles.push(Particle::new(
                    &SPARK,
                    Shape::Soft,
                    above + vec2(across, 0.0),
                ));
            }

            if gen_range(0.0, 100.0) <= PUFFS {
                self.particles
                    .push(Particle::new(&PUFF, Shape::Soft, above));
            }
        }

        if !weather {
            return;
        }

        let size = world.map().overworld_size();

        for (kind, stream) in self.streams.iter().enumerate() {
            let Some((strength, rate)) = *stream else {
                continue;
            };

            if gen_range(0.0, 1.0) >= strength / rate.abs() {
                continue;
            }

            let (low, high) = weather_region(kind, size);
            let at = vec2(gen_range(low.x, high.x), gen_range(low.y, high.y));
            let shape = match kind {
                SNOW => Shape::Snow,
                RAIN => Shape::Rain,
                DUST => Shape::Soft,
                _ => Shape::Soft,
            };

            self.particles.push(Particle::new(&LOOKS[kind], shape, at));
        }
    }

    /// The wash `HopFrog`'s trivia lays over the world.
    pub fn draw_wash(&mut self, quiz: bool, elapsed: f32) {
        let target = f32::from(u8::from(quiz));
        let step = WASH_STEP * elapsed * TICKS_PER_SECOND;

        self.washed += (target - self.washed).clamp(-step, step);

        if self.washed <= 0.0 {
            return;
        }

        let turn = (get_time() / WASH_SECONDS * std::f64::consts::TAU).sin() as f32;
        let hue = WASH_HUES[0] + (WASH_HUES[1] - WASH_HUES[0]) * (0.5 + 0.5 * turn);
        let color = macroquad::color::hsl_to_rgb(hue, 1.0, 0.5);

        for layer in [
            faded(color, self.washed),
            faded(WASH_MUTE, self.washed * WASH_GREY),
        ] {
            draw_rectangle(0.0, 0.0, screen_width(), screen_height(), layer);
        }
    }

    /// Whether any of the trivia's wash shows, during which nothing is lit.
    pub fn washing(&self) -> bool {
        self.washed > 0.0
    }

    /// Stars on their way, particles and lightning, over the world.
    pub fn draw(&self, world: &World, view: Rect, scale: f32, weather: bool) {
        for &(at, left) in &world.scene().falling {
            let share = 1.0 - f32::from(left) / STAR_FALL;
            let shadow = share * SHADOW_GROWTH;
            let bounds = self.shadow.bounds(Vec2::ZERO);
            let corner = (at - view.point() + bounds.point() * shadow) * scale;
            let area = Rect::new(
                corner.x,
                corner.y,
                bounds.w * shadow * scale,
                bounds.h * shadow * scale,
            );

            // Drawn twice by the original, which darkens it.
            for _ in 0..2 {
                self.shadow
                    .draw_stretched(0, area, faded(WHITE, shadow.min(1.0)));
            }

            let above = at - Vec2::splat(f32::from(left) * STAR_SPEED) - view.point();

            self.star.draw_turned(0, above, scale, STAR_TURN, false);
        }

        let mut adding = false;

        for particle in &self.particles {
            let sprite = match particle.shape {
                Shape::Rain => Some(&self.rain),
                Shape::Snow => Some(&self.snow),
                Shape::Soft => None,
            };
            let side = sprite.map_or_else(
                || Vec2::splat(f32::from(PUFF_SIDE)),
                |sprite| sprite.bounds(Vec2::ZERO).size(),
            ) * particle.size;
            let area = Rect::new(
                particle.at.x - side.x * 0.5,
                particle.at.y - side.y * 0.5,
                side.x,
                side.y,
            );

            // A sheet of rain is far larger than a drop, so its whole area counts.
            if !area.overlaps(&view) {
                continue;
            }

            if particle.look.added != adding {
                adding = particle.look.added;

                if adding {
                    gl_use_material(&self.add);
                } else {
                    gl_use_default_material();
                }
            }

            let corner = (area.point() - view.point()) * scale;
            let color = particle.color();

            if let Some(sprite) = sprite {
                sprite.draw_stretched(
                    0,
                    Rect::new(corner.x, corner.y, side.x * scale, side.y * scale),
                    color,
                );
            } else {
                draw_texture_ex(
                    &self.soft,
                    corner.x,
                    corner.y,
                    color,
                    DrawTextureParams {
                        dest_size: Some(side * scale),
                        ..Default::default()
                    },
                );
            }
        }

        if adding {
            gl_use_default_material();
        }

        if weather {
            Self::draw_bolts(world, view, scale);
        }
    }

    /// `DrawLightning`: a jagged line with a glow around it, from above the view
    /// down to where it struck.
    fn draw_bolts(world: &World, view: Rect, scale: f32) {
        for bolt in &world.scene().bolts {
            let sway = (bolt.at.x % (2.0 * BOLT_SWAY)) - BOLT_SWAY;
            let top = vec2(bolt.at.x + sway, view.y - BOLT_ABOVE);
            let mut from = bolt.at;

            for piece in 1..=BOLT_PIECES {
                let share = f32::from(piece) / f32::from(BOLT_PIECES);
                let mut to = bolt.at.lerp(top, share);

                if piece < BOLT_PIECES {
                    to.x += gen_range(-BOLT_JAG, BOLT_JAG);
                }

                let (a, b) = ((from - view.point()) * scale, (to - view.point()) * scale);

                for (width, color) in [
                    (5.0, faded(YELLOW, 0.1)),
                    (3.0, faded(YELLOW, 0.1)),
                    (1.5, YELLOW),
                    (0.5, WHITE),
                ] {
                    draw_line(a.x, a.y, b.x, b.y, width * scale, color);
                }

                from = to;
            }
        }
    }

    /// The flash over everything of the world.
    pub fn draw_flash(&self) {
        if self.flash > 0.0 {
            draw_rectangle(
                0.0,
                0.0,
                screen_width(),
                screen_height(),
                faded(WHITE, self.flash),
            );
        }
    }
}
