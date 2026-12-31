//! The game's bitmap font.

use std::collections::BTreeMap;

use anyhow::{Result, ensure};
use forager_assets::Assets;
use macroquad::prelude::*;

use crate::sprite::texture;

const GAME_FONT: &str = "fntText";
const SHADOW: Color = Color::from_rgba(30, 24, 40, 255);

struct Letter {
    image: Texture2D,
    advance: f32,
    offset: f32,
}

pub struct Font {
    letters: BTreeMap<char, Letter>,
}

impl Font {
    pub fn load(assets: &mut Assets) -> Result<Self> {
        let letters: BTreeMap<char, Letter> = assets
            .font(GAME_FONT)?
            .into_iter()
            .map(|(character, glyph)| {
                let letter = Letter {
                    image: texture(&glyph.image),
                    advance: glyph.advance as f32,
                    offset: glyph.offset as f32,
                };

                (character, letter)
            })
            .collect();

        ensure!(!letters.is_empty(), "font {GAME_FONT} has no characters");

        Ok(Self { letters })
    }

    /// Screen pixels the text takes at `scale`. Unknown characters take none.
    pub fn width(&self, text: &str, scale: f32) -> f32 {
        text.chars()
            .filter_map(|character| self.letters.get(&character))
            .map(|letter| letter.advance * scale)
            .sum()
    }

    /// Draws the text centred on `at`, in screen pixels, with a shadow.
    pub fn draw(&self, text: &str, at: Vec2, scale: f32, color: Color) {
        let height = self
            .letters
            .values()
            .map(|letter| letter.image.height())
            .fold(0.0, f32::max);
        let corner = (at - vec2(self.width(text, scale), height * scale) * 0.5).round();

        for (shift, tint) in [(scale, SHADOW), (0.0, color)] {
            let mut pen = corner.x + shift;

            for letter in text.chars().filter_map(|c| self.letters.get(&c)) {
                draw_texture_ex(
                    &letter.image,
                    pen + letter.offset * scale,
                    corner.y + shift,
                    tint,
                    DrawTextureParams {
                        dest_size: Some(letter.image.size() * scale),
                        ..Default::default()
                    },
                );
                pen += letter.advance * scale;
            }
        }
    }
}
