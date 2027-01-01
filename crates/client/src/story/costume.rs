//! `objPlayer_Draw_0`: wings, backpack, body and head of what is worn.

use std::collections::BTreeMap;

use forager_assets::Assets;
use forager_sim::registry::{self, Slot};
use macroquad::prelude::*;

use crate::sprite::Animation;

/// The body that shimmers and tints the head along.
const RAINBOW_BODY: u8 = 78;
/// Hue turns a second of the shimmer.
const RAINBOW_TURNS: f64 = 0.5;
/// The order they are drawn in, by slot.
const LAYERS: [Slot; 4] = [Slot::Wings, Slot::Backpack, Slot::Body, Slot::Head];

#[derive(Default)]
pub struct Costume {
    /// `None` for a sprite the game's data lacks.
    sprites: BTreeMap<&'static str, Option<Animation>>,
}

/// How a player is to be drawn right now.
#[derive(Clone, Copy)]
pub struct Stance {
    pub walking: bool,
    pub frame: usize,
    /// In view pixels.
    pub at: Vec2,
    pub scale: f32,
    pub flipped: bool,
}

impl Costume {
    fn animation(&mut self, assets: &mut Assets, name: &'static str) -> Option<&Animation> {
        self.sprites
            .entry(name)
            .or_insert_with(|| Animation::load(assets, name).ok())
            .as_ref()
    }

    /// Draws head, body, backpack and wings in `worn`, the body tinted with `tint`
    /// and the rest with `others`.
    pub fn draw(
        &mut self,
        assets: &mut Assets,
        worn: [u8; 4],
        stance: Stance,
        tint: Color,
        others: Color,
    ) {
        let body = worn[Slot::Body as usize];
        let shimmer = (body == RAINBOW_BODY).then(|| {
            let hue = (get_time() * RAINBOW_TURNS).fract() as f32;

            macroquad::color::hsl_to_rgb(hue, 1.0, 0.65)
        });

        for slot in LAYERS {
            let number = worn[slot as usize];
            let Some((idle, walk)) = registry::cosmetics()
                .get(usize::from(number))
                .and_then(|cosmetic| cosmetic.sprites)
            else {
                continue;
            };
            let colour = match slot {
                Slot::Body => shimmer.unwrap_or(tint),
                Slot::Head => shimmer.unwrap_or(others),
                Slot::Wings | Slot::Backpack => others,
            };
            let name = if stance.walking { walk } else { idle };

            if let Some(animation) = self.animation(assets, name) {
                animation.draw(
                    stance.frame,
                    stance.at,
                    stance.scale,
                    stance.flipped,
                    colour,
                );
            }
        }
    }
}
