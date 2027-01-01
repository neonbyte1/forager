//! Item pictures in the world, loaded when first seen.

use std::collections::BTreeMap;

use forager_assets::Assets;
use macroquad::prelude::*;

use crate::sprite::Animation;

/// Icons by item, loaded when first seen.
#[derive(Default)]
pub struct Icons {
    loaded: BTreeMap<String, Option<Animation>>,
}

impl Icons {
    /// The item's picture, loaded on first use. Some items have none.
    pub fn get(&mut self, assets: &mut Assets, item: &str) -> Option<&Animation> {
        if !self.loaded.contains_key(item) {
            let icon = assets
                .item_sprite(item)
                .map(str::to_owned)
                .and_then(|sprite| Animation::load(assets, &sprite).ok());

            self.loaded.insert(item.to_owned(), icon);
        }

        self.loaded.get(item)?.as_ref()
    }

    /// Draws the item centred on `at`, in view pixels. Items without a picture are
    /// left out.
    pub fn draw(&mut self, assets: &mut Assets, item: &str, at: Vec2, scale: f32) {
        if let Some(icon) = self.get(assets, item) {
            let size = icon.bounds(Vec2::ZERO).size();

            icon.draw_frame(0, at - size * 0.5, scale);
        }
    }
}
