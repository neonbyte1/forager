//! What shows that droids and boons are at work: the droids, their lasers, boosted
//! structures and resting shrines.

use anyhow::Result;
use forager_assets::Assets;
use forager_sim::{Droid, Map, SHRINE, TILE};
use macroquad::prelude::*;

use crate::font::Font;
use crate::sprite::Animation;
use crate::status::clock;

/// The skins of the game's table are not mapped, so all droids look alike.
const DROID_SPRITE: &str = "sprDroidEntity";
const LASER: Color = Color::from_rgba(255, 80, 80, 220);
const LASER_WIDTH: f32 = 1.0;
const BOOSTED: Color = Color::from_rgba(255, 230, 90, 255);
const BOOST_PULSES: f64 = 6.0;
const DROID_FRAMES_PER_SECOND: f64 = 8.0;
/// A droid in a structure is drawn this much smaller.
const TENDING_SCALE: f32 = 0.5;
const TICKS_PER_SECOND: u32 = 60;
const TEXT_SCALE: f32 = 2.0;

pub struct Marks {
    droid: Animation,
}

impl Marks {
    pub fn load(assets: &mut Assets) -> Result<Self> {
        Ok(Self {
            droid: Animation::load(assets, DROID_SPRITE)?,
        })
    }

    pub fn draw(&self, map: &Map, droids: &[Droid], font: &Font, view: Rect, scale: f32) {
        let frame = (get_time() * DROID_FRAMES_PER_SECOND) as usize;
        let pulse = ((get_time() * BOOST_PULSES).sin() as f32).mul_add(0.3, 0.6);

        for object in map.objects() {
            let area = object.area();
            let upkeep = object.upkeep;
            let centre = (area.min.x + area.max.x) * 0.5;

            if upkeep.boost > 0 {
                let corner = (area.min - view.point()) * scale;
                let size = (area.max - area.min) * scale;

                draw_rectangle_lines(
                    corner.x,
                    corner.y,
                    size.x,
                    size.y,
                    scale,
                    Color {
                        a: pulse,
                        ..BOOSTED
                    },
                );
            }

            if upkeep.droid.is_some() {
                let at = vec2(area.max.x, area.min.y) - view.point();

                self.droid.draw(
                    frame,
                    at / TENDING_SCALE,
                    scale * TENDING_SCALE,
                    false,
                    WHITE,
                );
            }

            if object.name == SHRINE && upkeep.cooldown > 0 {
                let above = vec2(centre, area.min.y - TILE * 0.5) - view.point();
                let left = upkeep.cooldown.div_ceil(TICKS_PER_SECOND);

                font.draw(&clock(left), above * scale, TEXT_SCALE, WHITE);
            }
        }

        for droid in droids {
            let at = droid.position - view.point();

            if let Some(target) = droid.laser {
                let from = at * scale;
                let to = (target - view.point()) * scale;

                draw_line(from.x, from.y, to.x, to.y, LASER_WIDTH * scale, LASER);
            }

            self.droid.draw(frame, at, scale, false, WHITE);
        }
    }
}
