//! The pictures of buffs, and how the game writes times.

use anyhow::Result;
use forager_assets::Assets;
use macroquad::prelude::*;

use crate::sprite::Animation;

const BUFF_SPRITE: &str = "sprBuffs";

pub struct Status {
    buffs: Animation,
}

impl Status {
    pub fn load(assets: &mut Assets) -> Result<Self> {
        Ok(Self {
            buffs: Animation::load(assets, BUFF_SPRITE)?,
        })
    }

    /// The picture of a buff with its top left corner at `at`, in screen pixels.
    pub fn draw_buff(&self, id: usize, at: Vec2, scale: f32) {
        self.buffs.draw_frame(id, at / scale, scale);
    }
}

/// `DrawTime`: minutes and seconds.
pub fn clock(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}
