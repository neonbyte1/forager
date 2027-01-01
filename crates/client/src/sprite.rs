//! Sprites of the game as textures.

use anyhow::{Result, ensure};
use forager_assets::Assets;
use macroquad::prelude::*;

pub struct Animation {
    frames: Vec<Texture2D>,
    origin: Vec2,
}

impl Animation {
    pub fn load(assets: &mut Assets, name: &str) -> Result<Self> {
        let (images, (x, y)) = assets.frames(name)?;

        ensure!(!images.is_empty(), "sprite {name} has no frames");

        Ok(Self {
            frames: images.iter().map(texture).collect(),
            origin: vec2(x as f32, y as f32),
        })
    }

    /// Draws with the sprite's origin at `at`, in view pixels. `frame` wraps around.
    pub fn draw(&self, frame: usize, at: Vec2, scale: f32, flipped: bool, tint: Color) {
        let texture = &self.frames[frame % self.frames.len()];
        let corner = placed(self.origin, texture.size(), at, flipped).point();

        draw(texture, corner, scale, flipped, tint);
    }

    /// Draws the first frame turned by `rotation` radians around its origin.
    pub fn draw_turned(&self, frame: usize, at: Vec2, scale: f32, rotation: f32, flipped: bool) {
        let texture = &self.frames[frame % self.frames.len()];
        let corner = placed(self.origin, texture.size(), at, flipped);
        let pivot = (at * scale).round();

        draw_texture_ex(
            texture,
            (corner.x * scale).round(),
            (corner.y * scale).round(),
            WHITE,
            DrawTextureParams {
                dest_size: Some(texture.size() * scale),
                flip_x: flipped,
                rotation,
                pivot: Some(pivot),
                ..Default::default()
            },
        );
    }

    /// Draws a frame to fill `area`, in screen pixels, mirrored if asked.
    pub fn draw_mirrored(&self, frame: usize, area: Rect, flipped: bool) {
        draw_texture_ex(
            &self.frames[frame % self.frames.len()],
            area.x,
            area.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(area.size()),
                flip_x: flipped,
                ..Default::default()
            },
        );
    }

    /// Draws the first frame to fill `area`, turned by `rotation` radians around
    /// `pivot`, all in screen pixels.
    pub fn draw_frame_rotated(
        &self,
        frame: usize,
        area: Rect,
        pivot: Vec2,
        rotation: f32,
        tint: Color,
    ) {
        draw_texture_ex(
            &self.frames[frame % self.frames.len()],
            area.x,
            area.y,
            tint,
            DrawTextureParams {
                dest_size: Some(area.size()),
                rotation,
                pivot: Some(pivot),
                ..Default::default()
            },
        );
    }

    /// Draws a frame to fill `area`, in screen pixels.
    pub fn draw_stretched(&self, frame: usize, area: Rect, tint: Color) {
        draw_texture_ex(
            &self.frames[frame % self.frames.len()],
            area.x,
            area.y,
            tint,
            DrawTextureParams {
                dest_size: Some(area.size()),
                ..Default::default()
            },
        );
    }

    /// The area the sprite covers when drawn with its origin at `at`.
    pub fn bounds(&self, at: Vec2) -> Rect {
        // All frames of a sprite share one size.
        placed(self.origin, self.frames[0].size(), at, false)
    }

    /// Draws with the image's corner at `at`, ignoring the origin.
    pub fn draw_frame(&self, frame: usize, at: Vec2, scale: f32) {
        draw(
            &self.frames[frame % self.frames.len()],
            at,
            scale,
            false,
            WHITE,
        );
    }
}

fn placed(origin: Vec2, size: Vec2, at: Vec2, flipped: bool) -> Rect {
    // Mirror around the origin, not around the middle of the image.
    let origin_x = if flipped { size.x - origin.x } else { origin.x };

    Rect::new(at.x - origin_x, at.y - origin.y, size.x, size.y)
}

pub fn texture(image: &forager_assets::RgbaImage) -> Texture2D {
    let texture = Texture2D::from_rgba8(image.width() as u16, image.height() as u16, image);

    texture.set_filter(FilterMode::Nearest);

    texture
}

fn draw(texture: &Texture2D, corner: Vec2, scale: f32, flipped: bool, tint: Color) {
    let corner = (corner * scale).round();

    draw_texture_ex(
        texture,
        corner.x,
        corner.y,
        tint,
        DrawTextureParams {
            dest_size: Some(texture.size() * scale),
            flip_x: flipped,
            ..Default::default()
        },
    );
}

#[cfg(test)]
mod tests;
