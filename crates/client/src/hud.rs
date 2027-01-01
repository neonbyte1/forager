//! Item pictures, on the ground, in the inventory bar and in the hotbar.

use std::cell::Cell;
use std::collections::BTreeMap;

use forager_assets::Assets;
use forager_sim::{Inventory, World};
use macroquad::prelude::*;

use crate::sprite::Animation;

/// Screen pixels per sprite pixel in the bar.
const ICON_SCALE: f32 = 1.5;
/// Screen pixels per slot of the bar.
const SLOT: f32 = 36.0;
const MARGIN: f32 = 8.0;
const COUNT_FONT_SIZE: f32 = 16.0;
const SLOT_BACKGROUND: Color = Color::from_rgba(0, 0, 0, 140);
/// Screen pixels between the hotbar and what is below it.
const HOTBAR_GAP: f32 = 8.0;
/// Places of the hotbar that have a number key.
const NUMBERED: usize = 10;
const SELECTED_LINE: f32 = 3.0;
const COIN_ITEM: &str = "Forager.coin";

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

    /// The filled slots along the bottom of the window, with the coins first. Returns
    /// where they start from the top.
    pub fn draw_inventory(&mut self, assets: &mut Assets, inventory: &Inventory) -> f32 {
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

        top
    }

    /// The hotbar, centred above `bottom`. A long one shows the stretch around what
    /// is selected. Items that are carried show how many there are.
    pub fn draw_hotbar(
        &mut self,
        assets: &mut Assets,
        world: &World,
        (at, selected): (forager_sim::Vec2, u8),
        bottom: f32,
    ) {
        let items: Vec<&str> = world.hotbar(at).collect();

        if items.is_empty() {
            return;
        }

        let selected = usize::from(selected).min(items.len() - 1);
        let shown = ((screen_width() / SLOT) as usize).clamp(1, items.len());
        let first = selected.saturating_sub(shown / 2).min(items.len() - shown);
        let left = (screen_width() - shown as f32 * SLOT) * 0.5;
        let top = bottom - HOTBAR_GAP - SLOT;

        for (place, item) in items.iter().enumerate().skip(first).take(shown) {
            let corner = vec2(left + (place - first) as f32 * SLOT, top);

            draw_rectangle(corner.x, corner.y, SLOT, SLOT, SLOT_BACKGROUND);
            self.draw(assets, item, (corner + SLOT * 0.5) / ICON_SCALE, ICON_SCALE);

            if place == selected {
                draw_rectangle_lines(corner.x, corner.y, SLOT, SLOT, SELECTED_LINE, YELLOW);
            }

            if place < NUMBERED {
                draw_text(
                    ((place + 1) % NUMBERED).to_string(),
                    corner.x + MARGIN * 0.5,
                    corner.y + MARGIN * 1.5,
                    COUNT_FONT_SIZE,
                    LIGHTGRAY,
                );
            }

            let carried = world
                .inventory()
                .slots
                .iter()
                .flatten()
                .find(|(held, _)| held == item);

            if let Some((_, count)) = carried {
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
}

thread_local! {
    /// The option that lets things bounce.
    static BOUNCING: Cell<bool> = const { Cell::new(true) };
}

pub fn set_bouncing(bouncing: bool) {
    BOUNCING.set(bouncing);
}

/// `ElasticEaseOutShortcut`: overshoots from `from` and settles on `to`, or is
/// there at once where nothing may bounce.
pub fn elastic(from: f32, to: f32, ticks: f32, length: f32) -> f32 {
    let share = (ticks / length).clamp(0.0, 1.0);

    if share >= 1.0 || !BOUNCING.get() {
        return to;
    }

    let swing = ((share - 0.075) * std::f32::consts::TAU / 0.3).sin();

    from + (to - from) * (2.0_f32.powf(-10.0 * share) * swing + 1.0)
}
