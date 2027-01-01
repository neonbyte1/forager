//! What shows that droids and boons are at work: the droids, their lasers, boosted
//! structures and resting shrines.

pub mod skins;

use anyhow::{Context, Result};
use forager_assets::Assets;
use forager_sim::{Droid, Map, SHRINE, TILE};
use macroquad::prelude::*;

use self::skins::SKINS;
use crate::font::Font;
use crate::sprite::Animation;
use crate::status::clock;

/// What `genericDroids` draws every droid as.
const GENERIC_SPRITE: &str = "sprDroid";
const LASER_ALPHA: u8 = 220;
/// How much smaller `babyDroids` draws them.
const BABY_SIZE: f32 = 0.85;
/// The name under a droid: its size and where its middle is from the droid.
const NAME_SCALE: f32 = 0.3;
const NAME_AT: Vec2 = vec2(3.5, 4.0);
/// Where a tending droid stands from its structure, and how far and how often it
/// bobs.
const TENDING_AT: f32 = 10.0;
const BOB: f32 = 2.0;
const BOB_SECONDS: f64 = 1.5;
const LASER_WIDTH: f32 = 1.0;
const BOOSTED: Color = Color::from_rgba(255, 230, 90, 255);
const BOOST_PULSES: f64 = 6.0;
const DROID_FRAMES_PER_SECOND: f64 = 8.0;
const TICKS_PER_SECOND: u32 = 60;
const TEXT_SCALE: f32 = 2.0;

/// What the secret settings make of droids.
#[derive(Clone, Copy)]
pub struct Looks {
    pub generic: bool,
    pub baby: bool,
}

struct Skin {
    animation: Animation,
    name: String,
    color: Color,
}

pub struct Marks {
    skins: Vec<Skin>,
    generic: Animation,
}

impl Marks {
    pub fn load(assets: &mut Assets) -> Result<Self> {
        let mut names = assets.droid_names().unwrap_or_default().into_iter();
        let sprites: Vec<(String, [u8; 3])> = SKINS
            .iter()
            .map(|&(number, color)| {
                assets
                    .sprite_at(number.into())
                    .map(|name| (name.to_owned(), color))
                    .with_context(|| format!("no droid sprite {number}"))
            })
            .collect::<Result<_>>()?;
        let skins = sprites
            .into_iter()
            .map(|(sprite, [red, green, blue])| {
                Ok(Skin {
                    animation: Animation::load(assets, &sprite)?,
                    name: names.next().unwrap_or_default(),
                    color: Color::from_rgba(red, green, blue, u8::MAX),
                })
            })
            .collect::<Result<_>>()?;

        Ok(Self {
            skins,
            generic: Animation::load(assets, GENERIC_SPRITE)?,
        })
    }

    /// Draws the droid of skin `number` at `at`, in view pixels, with its name.
    fn droid(
        &self,
        number: u16,
        at: Vec2,
        (frame, looks): (usize, Looks),
        font: &Font,
        scale: f32,
    ) {
        let Some(skin) = self.skins.get(usize::from(number)) else {
            return;
        };
        let size = if looks.baby { BABY_SIZE } else { 1.0 };
        let animation = if looks.generic {
            &self.generic
        } else {
            &skin.animation
        };

        animation.draw(frame, at / size, scale * size, false, WHITE);

        if !looks.generic {
            font.draw(
                &skin.name,
                (at + NAME_AT) * scale,
                NAME_SCALE * scale,
                skin.color,
            );
        }
    }

    pub fn draw(
        &self,
        map: &Map,
        droids: &[Droid],
        looks: Looks,
        font: &Font,
        view: Rect,
        scale: f32,
    ) {
        let frame = (get_time() * DROID_FRAMES_PER_SECOND) as usize;
        let pulse = ((get_time() * BOOST_PULSES).sin() as f32).mul_add(0.3, 0.6);
        let bob =
            ((get_time() / BOB_SECONDS * std::f64::consts::TAU).sin() as f32 + 1.0) * BOB / 2.0;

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

            if let Some(number) = upkeep.droid {
                let at =
                    vec2(object.position.x + TENDING_AT, object.position.y + bob) - view.point();

                self.droid(number, at, (0, looks), font, scale);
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
                let mut color = self
                    .skins
                    .get(usize::from(droid.skin))
                    .map_or(WHITE, |skin| skin.color);

                color.a = f32::from(LASER_ALPHA) / f32::from(u8::MAX);
                draw_line(from.x, from.y, to.x, to.y, LASER_WIDTH * scale, color);
            }

            self.droid(droid.skin, at, (frame, looks), font, scale);
        }
    }
}
