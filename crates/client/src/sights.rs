//! What puzzles and the time of day add to the picture: moving flames, ice on a
//! frozen chest, the night and the monolith's glow in it.

use anyhow::Result;
use forager_assets::Assets;
use forager_sim::{BRAZIER, ICE, MONOLITH, Map, Object, World};
use macroquad::prelude::*;

use crate::sprite::Animation;

const ICE_SPRITE: &str = "sprFreezeEffectChest";
const FROZEN_CHEST: &str = "objFrozenChest";
/// The frames of a burning brazier, and how fast they change.
const FLAMES: u8 = 5;
const FLAME_FRAMES_PER_SECOND: f64 = 8.0;
/// The night at its darkest.
const NIGHT: Color = Color::new(0.03, 0.04, 0.2, 0.55);
const GLOW: Color = Color::new(0.4, 0.9, 1.0, 0.35);
const GLOW_RADIUS: f32 = 9.0;
/// How far above the monolith's origin its carving is.
const GLOW_HEIGHT: f32 = 16.0;
const PULSE_SPEED: f64 = 3.0;
/// Flames over a burning chest: how many, their size and how high they reach.
const SPARKS: u8 = 6;
const SPARK_SIZE: f32 = 2.0;
const SPARK_SPREAD: f32 = 4.0;
const SPARK_RISE: f32 = 12.0;
const SPARK_SPEED: f64 = 1.5;
const SPARK_COLORS: [Color; 2] = [ORANGE, YELLOW];
/// The faintest the ice gets before it is gone.
const THIN_ICE: f32 = 0.2;

pub struct Sights {
    ice: Animation,
}

impl Sights {
    pub fn load(assets: &mut Assets) -> Result<Self> {
        Ok(Self {
            ice: Animation::load(assets, ICE_SPRITE)?,
        })
    }

    /// The frame an object shows right now where that is not the one it holds.
    pub fn frame(object: &Object, now: f64) -> Option<u8> {
        (object.name == BRAZIER && object.frame > 0)
            .then(|| 1 + ((now * FLAME_FRAMES_PER_SECOND) as u64 % u64::from(FLAMES)) as u8)
    }

    /// What lies over an object that has just been drawn.
    pub fn draw_over(&self, object: &Object, view: Rect, scale: f32, now: f64) {
        if object.name != FROZEN_CHEST {
            return;
        }

        let left = 1.0 - object.riddle.thawed / ICE;
        let alpha = THIN_ICE + (1.0 - THIN_ICE) * left.clamp(0.0, 1.0);

        self.ice.draw(
            0,
            object.position - view.point(),
            scale,
            false,
            Color::new(1.0, 1.0, 1.0, alpha),
        );

        if object.riddle.burn == 0 {
            return;
        }

        for spark in 0..SPARKS {
            let share = (now * SPARK_SPEED + f64::from(spark) / f64::from(SPARKS)).fract() as f32;
            let across = (f32::from(spark) - f32::from(SPARKS - 1) * 0.5) * SPARK_SPREAD;
            let at = (object.position + vec2(across, -share * SPARK_RISE) - view.point()) * scale;
            let color = SPARK_COLORS[usize::from(spark) % SPARK_COLORS.len()];
            let size = SPARK_SIZE * scale;

            draw_rectangle(at.x, at.y, size, size, color);
        }
    }

    /// Darkens the overworld at night, with the monolith shining through.
    pub fn draw_night(world: &World, map: &Map, view: Rect, scale: f32, now: f64) {
        let darkness = if world.clock().is_night() { 1.0 } else { 0.0 };

        if darkness <= 0.0 || view.center().x >= map.overworld_size().x {
            return;
        }

        let shade = Color {
            a: NIGHT.a * darkness,
            ..NIGHT
        };

        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), shade);

        let pulse = 0.5 + 0.5 * (now * PULSE_SPEED).sin() as f32;

        for object in map.objects() {
            if object.name == MONOLITH && !object.riddle.solved && world.is_night(object.position) {
                let at = (object.position - vec2(0.0, GLOW_HEIGHT) - view.point()) * scale;
                let color = Color {
                    a: GLOW.a * (0.5 + pulse),
                    ..GLOW
                };

                draw_circle(at.x, at.y, GLOW_RADIUS * scale, color);
            }
        }
    }
}
