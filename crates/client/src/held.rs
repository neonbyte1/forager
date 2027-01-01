//! The selection cursor and the pickaxe in a player's hand.

use anyhow::Result;
use forager_assets::Assets;
use forager_sim::{Object, TILE};
use macroquad::prelude::*;

use crate::sprite::Animation;

/// The game has cursors of one to five tiles.
const CURSORS: usize = 5;
const CURSOR_FRAMES_PER_SECOND: f64 = 12.0;
/// Share of the swing's cooldown during which the pickaxe is seen.
const SWING_SHOWN: f32 = 0.7;
/// Radians before and after the direction swung in.
const SWEEP_BACK: f32 = 1.4;
const SWEEP_PAST: f32 = 0.9;
/// Where the hand is, relative to the player's position.
const HAND: Vec2 = vec2(0.0, -5.0);
/// How far from the hand the pickaxe's grip is.
const ARM: f32 = 5.0;
/// The direction the pickaxe sprite's head points from its grip.
const SPRITE_ANGLE: f32 = -std::f32::consts::FRAC_PI_4;

pub struct Held {
    cursors: Vec<Animation>,
    pickaxe: Option<Animation>,
}

impl Held {
    pub fn load(assets: &mut Assets, pickaxe: &str) -> Result<Self> {
        let cursors = (1..=CURSORS)
            .map(|size| Animation::load(assets, &format!("sprCursor{size}x{size}")))
            .collect::<Result<_>>()?;
        let pickaxe = assets
            .item_sprite(pickaxe)
            .map(str::to_owned)
            .map(|sprite| Animation::load(assets, &sprite))
            .transpose()?;

        Ok(Self { cursors, pickaxe })
    }

    /// Brackets around the object a swing would hit.
    pub fn draw_cursor(&self, object: &Object, view: Rect, scale: f32) {
        let area = object.area();
        let tiles = ((area.max - area.min).max_element() / TILE).ceil() as usize;
        let cursor = &self.cursors[tiles.clamp(1, CURSORS) - 1];
        let frame = (get_time() * CURSOR_FRAMES_PER_SECOND) as usize;

        cursor.draw(
            frame,
            (area.min + area.max) * 0.5 - view.point(),
            scale,
            false,
            WHITE,
        );
    }

    /// The pickaxe sweeping across the direction swung in, while a swing lasts.
    pub fn draw_swing(
        &self,
        position: Vec2,
        (left, seconds): (f32, f32),
        angle: f32,
        view: Rect,
        scale: f32,
    ) {
        let Some(pickaxe) = &self.pickaxe else {
            return;
        };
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

        pickaxe.draw_turned(grip, scale, turn, west);
    }
}
