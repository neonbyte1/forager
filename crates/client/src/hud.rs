//! Item pictures, on the ground and in the inventory bar.

use std::collections::BTreeMap;

use forager_assets::Assets;
use forager_sim::Inventory;
use macroquad::prelude::*;

use crate::sprite::Animation;

/// Screen pixels per sprite pixel in the bar.
const ICON_SCALE: f32 = 2.0;
/// Screen pixels per slot of the bar.
const SLOT: f32 = 48.0;
const MARGIN: f32 = 8.0;
const COUNT_FONT_SIZE: f32 = 20.0;
const SLOT_BACKGROUND: Color = Color::from_rgba(0, 0, 0, 140);
const COIN_ITEM: &str = "Forager.coin";

/// Icons by item, loaded when first seen.
#[derive(Default)]
pub struct Icons {
    loaded: BTreeMap<String, Option<Animation>>,
}

impl Icons {
    /// Draws the item centred on `at`, in view pixels. Items without a picture are
    /// left out.
    pub fn draw(&mut self, assets: &mut Assets, item: &str, at: Vec2, scale: f32) {
        let icon = self.loaded.entry(item.to_owned()).or_insert_with(|| {
            let sprite = assets.item_sprite(item)?.to_owned();

            Animation::load(assets, &sprite).ok()
        });

        if let Some(icon) = icon {
            let size = icon.bounds(Vec2::ZERO).size();

            icon.draw_frame(0, at - size * 0.5, scale);
        }
    }

    /// The filled slots along the bottom of the window, with the coins first.
    pub fn draw_inventory(&mut self, assets: &mut Assets, inventory: &Inventory) {
        let coins = (inventory.coins > 0.0).then(|| (COIN_ITEM, inventory.coins.floor() as u64));
        let filled = inventory
            .slots
            .iter()
            .flatten()
            .map(|(item, count)| (item.as_str(), u64::from(*count)));
        let entries: Vec<(&str, u64)> = coins.into_iter().chain(filled).collect();
        let per_row = ((screen_width() / SLOT) as usize).max(1);
        let rows = entries.len().div_ceil(per_row);
        let top = screen_height() - rows as f32 * SLOT;

        for (index, (item, count)) in entries.into_iter().enumerate() {
            let corner = vec2(
                (index % per_row) as f32 * SLOT,
                top + (index / per_row) as f32 * SLOT,
            );

            draw_rectangle(corner.x, corner.y, SLOT, SLOT, SLOT_BACKGROUND);
            self.draw(assets, item, (corner + SLOT * 0.5) / ICON_SCALE, ICON_SCALE);
            draw_text(
                count.to_string(),
                corner.x + MARGIN * 0.5,
                corner.y + SLOT - MARGIN * 0.5,
                COUNT_FONT_SIZE,
                WHITE,
            );
        }
    }
}
