//! The original's screen space and how its functions draw into it: 720 units high,
//! at least 1280 wide, whatever the window's size.

use std::collections::BTreeMap;

use forager_assets::Assets;
use macroquad::prelude::*;

pub use self::text::{Align, Face};

use self::text::Fonts;
use crate::sprite::texture;

mod text;

const DESIGN: Vec2 = vec2(1280.0, 720.0);

struct Sprite {
    frames: Vec<Texture2D>,
    origin: Vec2,
}

/// Draws in the original's screen units. Sprites are loaded when first drawn.
pub struct Gui<'a> {
    pub assets: &'a mut Assets,
    sprites: BTreeMap<String, Option<Sprite>>,
    /// Sprite names of items, as the data file spells them.
    icons: BTreeMap<String, Option<String>>,
    fonts: Fonts,
}

/// Screen pixels per unit.
pub fn unit() -> f32 {
    (vec2(screen_width(), screen_height()) / DESIGN).min_element()
}

/// The window in units; wider or taller than the original's where its shape differs.
pub fn size() -> Vec2 {
    vec2(screen_width(), screen_height()) / unit()
}

/// Where the mouse is, in units.
pub fn mouse() -> Vec2 {
    Vec2::from(mouse_position()) / unit()
}

/// An alpha over a colour.
pub fn faded(color: Color, alpha: f32) -> Color {
    Color {
        a: color.a * alpha,
        ..color
    }
}

impl<'a> Gui<'a> {
    pub fn new(assets: &'a mut Assets) -> anyhow::Result<Self> {
        let fonts = Fonts::load(assets)?;

        Ok(Self {
            assets,
            sprites: BTreeMap::new(),
            icons: BTreeMap::new(),
            fonts,
        })
    }

    /// Writes in `language` from here on.
    pub fn speak(&mut self, language: &str) -> anyhow::Result<()> {
        self.fonts.speak(self.assets, language)
    }

    fn sprite_data(&mut self, name: &str) -> Option<&Sprite> {
        if !self.sprites.contains_key(name) {
            let loaded = self
                .assets
                .frames(name)
                .ok()
                .filter(|(images, _)| !images.is_empty())
                .map(|(images, (x, y))| Sprite {
                    frames: images.iter().map(texture).collect(),
                    origin: vec2(x as f32, y as f32),
                });

            self.sprites.insert(name.to_owned(), loaded);
        }

        self.sprites.get(name)?.as_ref()
    }

    /// `draw_sprite_ext`: the origin lands on `at`; a negative scale mirrors.
    pub fn sprite_ext(
        &mut self,
        name: &str,
        frame: usize,
        at: Vec2,
        scale: Vec2,
        rotation: f32,
        tint: Color,
    ) {
        let Some(sprite) = self.sprite_data(name) else {
            return;
        };
        let texture = &sprite.frames[frame % sprite.frames.len()];
        let unit = unit();
        let size = texture.size() * scale.abs();
        let mirrored = vec2(
            if scale.x < 0.0 {
                size.x - sprite.origin.x * -scale.x
            } else {
                sprite.origin.x * scale.x
            },
            if scale.y < 0.0 {
                size.y - sprite.origin.y * -scale.y
            } else {
                sprite.origin.y * scale.y
            },
        );
        let corner = (at - mirrored) * unit;

        draw_texture_ex(
            texture,
            corner.x.round(),
            corner.y.round(),
            tint,
            DrawTextureParams {
                dest_size: Some(size * unit),
                flip_x: scale.x < 0.0,
                flip_y: scale.y < 0.0,
                rotation,
                pivot: Some(at * unit),
                ..Default::default()
            },
        );
    }

    pub fn sprite(&mut self, name: &str, frame: usize, at: Vec2, scale: f32, tint: Color) {
        self.sprite_ext(name, frame, at, Vec2::splat(scale), 0.0, tint);
    }

    /// An item's picture with its own origin on `at`.
    pub fn item(&mut self, item: &str, at: Vec2, scale: f32, tint: Color) {
        if let Some(name) = self.icon(item) {
            self.sprite(&name, 0, at, scale, tint);
        }
    }

    /// The sprite an item is shown with.
    pub fn icon(&mut self, item: &str) -> Option<String> {
        if !self.icons.contains_key(item) {
            let name = self.assets.item_sprite(item).map(str::to_owned);

            self.icons.insert(item.to_owned(), name);
        }

        self.icons.get(item)?.clone()
    }

    pub fn rect(&self, area: Rect, color: Color) {
        let unit = unit();

        draw_rectangle(
            area.x * unit,
            area.y * unit,
            area.w * unit,
            area.h * unit,
            color,
        );
    }

    /// `draw_text_transformed` with a sprite font; lines are split at `\n`.
    pub fn text(&self, face: Face, text: &str, at: Vec2, scale: f32, align: Align, color: Color) {
        self.fonts.draw(face, text, (at, 0.0), scale, align, color);
    }
}
