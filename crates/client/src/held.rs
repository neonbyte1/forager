//! The selection cursor and the tool in a player's hand.

use anyhow::Result;
use forager_assets::Assets;
use forager_sim::{Object, TILE};
use macroquad::prelude::*;

use crate::sprite::Animation;

/// The game has cursors of one to five tiles.
const CURSORS: usize = 5;
const CURSOR_FRAMES_PER_SECOND: f64 = 12.0;
/// Share of the swing's cooldown during which the tool is seen.
const SWING_SHOWN: f32 = 0.7;
/// Radians before and after the direction swung in.
const SWEEP_BACK: f32 = 1.4;
const SWEEP_PAST: f32 = 0.9;
/// Where the hand is, relative to the player's position.
const HAND: Vec2 = vec2(0.0, -5.0);
/// How far from the hand the tool's grip is.
const ARM: f32 = 5.0;
/// The direction a tool sprite's head points from its grip.
const SPRITE_ANGLE: f32 = -std::f32::consts::FRAC_PI_4;

pub struct Held {
    cursors: Vec<Animation>,
}

impl Held {
    pub fn load(assets: &mut Assets) -> Result<Self> {
        let cursors = (1..=CURSORS)
            .map(|size| Animation::load(assets, &format!("sprCursor{size}x{size}")))
            .collect::<Result<_>>()?;

        Ok(Self { cursors })
    }

    /// Brackets around the object a swing would hit.
    pub fn draw_cursor(&self, object: &Object, view: Rect, scale: f32) {
        let area = object.area();
        let tiles = ((area.max - area.min).max_element() / TILE).ceil() as usize;

        self.cursor(tiles, (area.min + area.max) * 0.5, view, scale);
    }

    /// Brackets around the square of tiles a shovel would dig from the aimed one.
    pub fn draw_dig_cursor(&self, aim: Vec2, tiles: u8, view: Rect, scale: f32) {
        let corner = (aim / TILE).floor() * TILE;
        let middle = corner + Vec2::splat(f32::from(tiles) * TILE * 0.5);

        self.cursor(tiles.into(), middle, view, scale);
    }

    fn cursor(&self, tiles: usize, middle: Vec2, view: Rect, scale: f32) {
        let cursor = &self.cursors[tiles.clamp(1, CURSORS) - 1];
        let frame = (get_time() * CURSOR_FRAMES_PER_SECOND) as usize;

        cursor.draw(frame, middle - view.point(), scale, false, WHITE);
    }

    /// The tool sweeping across the direction swung in, while a swing lasts.
    pub fn draw_swing(
        tool: &Animation,
        position: Vec2,
        (left, seconds): (f32, f32),
        angle: f32,
        view: Rect,
        scale: f32,
    ) {
        let share = (seconds - left) / (seconds * SWING_SHOWN);

        if left <= 0.0 || !(0.0..1.0).contains(&share) {
            return;
        }

        // Always over the top, so mirrored when swinging to the west.
        let west = angle.cos() < 0.0;
        let side = if west { -1.0 } else { 1.0 };
        let now = angle + side * (share * (SWEEP_BACK + SWEEP_PAST) - SWEEP_BACK);
        let grip = position + HAND + vec2(now.cos(), now.sin()) * ARM - view.point();
        let turn = if west {
            now - std::f32::consts::PI + SPRITE_ANGLE.abs()
        } else {
            now - SPRITE_ANGLE
        };

        tool.draw_turned(0, grip, scale, turn, west);
    }
}
