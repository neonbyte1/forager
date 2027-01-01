//! The recipe list of a crafting station.

use forager_assets::Assets;
use forager_sim::{Offer, Station, World};
use macroquad::prelude::*;

use crate::font::Font;
use crate::hud::Icons;

const WIDTH: f32 = 620.0;
const ROW: f32 = 34.0;
const PADDING: f32 = 12.0;
const TITLE_SCALE: f32 = 2.0;
const TEXT_SCALE: f32 = 1.0;
const ICON_SCALE: f32 = 1.5;
/// Where the columns start, from the panel's left edge.
const ICON_COLUMN: f32 = 26.0;
const NEEDS_COLUMN: f32 = 230.0;
const NEED_WIDTH: f32 = 56.0;
const BACKGROUND: Color = Color::from_rgba(40, 32, 52, 235);
const SELECTED: Color = Color::from_rgba(255, 255, 255, 40);
const MISSING: Color = Color::from_rgba(240, 110, 110, 255);
const MAX_AMOUNT: u32 = 999;
/// What the game shows instead of the name of a recipe that cannot be used yet.
const LOCKED_NAME: &str = "???????";

/// An order the player confirmed.
pub struct Order {
    pub station: u32,
    pub item: &'static str,
    pub amount: u32,
}

pub struct Panel {
    pub station: u32,
    kind: Station,
    selected: usize,
    amount: u32,
}

impl Panel {
    /// Opens on what the station made last.
    pub fn open(station: u32, kind: Station, last: &str, world: &World) -> Self {
        let selected = world
            .offers(kind)
            .iter()
            .position(|offer| offer.recipe.item == last)
            .unwrap_or(0);

        Self {
            station,
            kind,
            selected,
            amount: 1,
        }
    }

    /// Takes this frame's keys and mouse, and says what was ordered.
    pub fn input(&mut self, world: &World) -> Option<Order> {
        let offers = world.offers(self.kind);
        let lines = offers.len().max(1);
        let pressed = |keys: [KeyCode; 2]| keys.into_iter().any(is_key_pressed);

        self.selected = self.selected.min(lines - 1);

        if pressed([KeyCode::Down, KeyCode::S]) {
            self.selected = (self.selected + 1) % lines;
        }

        if pressed([KeyCode::Up, KeyCode::W]) {
            self.selected = (self.selected + lines - 1) % lines;
        }

        if pressed([KeyCode::Right, KeyCode::D]) {
            self.amount = (self.amount + 1).min(MAX_AMOUNT);
        }

        if pressed([KeyCode::Left, KeyCode::A]) {
            self.amount = self.amount.saturating_sub(1).max(1);
        }

        let mouse = Vec2::from(mouse_position());
        let mut confirmed = pressed([KeyCode::Enter, KeyCode::Space]);

        for index in 0..offers.len() {
            if self.row(index, offers.len()).contains(mouse) {
                if mouse_delta_position() != Vec2::ZERO {
                    self.selected = index;
                }

                if is_mouse_button_pressed(MouseButton::Left) {
                    self.selected = index;
                    confirmed = true;
                }
            }
        }

        let offer = offers.get(self.selected)?;

        (confirmed && !offer.locked).then_some(Order {
            station: self.station,
            item: offer.recipe.item,
            amount: self.amount_of(offer),
        })
    }

    const fn amount_of(&self, offer: &Offer) -> u32 {
        if offer.gear { 1 } else { self.amount }
    }

    fn area(lines: usize) -> Rect {
        let height = (lines as f32 + 2.0) * ROW + PADDING * 2.0;

        Rect::new(
            (screen_width() - WIDTH) * 0.5,
            (screen_height() - height) * 0.5,
            WIDTH,
            height,
        )
    }

    fn row(&self, index: usize, lines: usize) -> Rect {
        let area = Self::area(lines);

        Rect::new(
            area.x + PADDING,
            area.y + PADDING + (index as f32 + 1.0) * ROW,
            WIDTH - PADDING * 2.0,
            ROW,
        )
    }

    pub fn draw(&self, world: &World, font: &Font, icons: &mut Icons, assets: &mut Assets) {
        let offers = world.offers(self.kind);
        let area = Self::area(offers.len());
        let title = match self.kind {
            Station::Furnace => "FURNACE",
            Station::Forge => "FORGE",
            Station::Sewing => "SEWING STATION",
            Station::Factory => "FACTORY",
        };

        draw_rectangle(area.x, area.y, area.w, area.h, BACKGROUND);
        font.draw(
            title,
            vec2(area.center().x, area.y + PADDING + ROW * 0.5),
            TITLE_SCALE,
            YELLOW,
        );

        let left = |text: &str, x: f32, y: f32, color: Color| {
            let centre = vec2(x + font.width(text, TEXT_SCALE) * 0.5, y);

            font.draw(text, centre, TEXT_SCALE, color);
        };

        for (index, offer) in offers.iter().enumerate() {
            let recipe = offer.recipe;
            let row = self.row(index, offers.len());
            let y = row.center().y;

            if index == self.selected {
                draw_rectangle(row.x, row.y, row.w, row.h, SELECTED);
            }

            icons.draw(
                assets,
                recipe.item,
                vec2(row.x + ICON_COLUMN, y) / ICON_SCALE,
                ICON_SCALE,
            );

            if offer.locked {
                left(LOCKED_NAME, row.x + ICON_COLUMN * 2.0, y, GRAY);

                continue;
            }

            left(name(recipe.item), row.x + ICON_COLUMN * 2.0, y, WHITE);

            let amount = if index == self.selected {
                self.amount_of(offer)
            } else {
                1
            };

            for (column, (ingredient, each)) in world.cost(recipe).enumerate() {
                let x = row.x + NEEDS_COLUMN + column as f32 * NEED_WIDTH;
                let needed = each.saturating_mul(amount);
                let color = if world.stock(ingredient) >= needed {
                    WHITE
                } else {
                    MISSING
                };

                icons.draw(assets, ingredient, vec2(x, y), 1.0);
                left(&needed.to_string(), x + PADDING, y, color);
            }
        }

        let droid = world
            .map()
            .objects()
            .iter()
            .find(|object| object.id == self.station)
            .and_then(|object| object.upkeep.droid);
        let tending = if droid.is_some() {
            "R take droid out"
        } else {
            "R put droid in"
        };
        let footer = format!(
            "x{}   left/right amount   enter craft   {tending}   E close",
            self.amount
        );

        font.draw(
            &footer,
            vec2(area.center().x, area.bottom() - PADDING - ROW * 0.5),
            TEXT_SCALE,
            LIGHTGRAY,
        );
    }
}

/// `Forager.goldingot` as `goldingot`.
fn name(item: &str) -> &str {
    item.rsplit('.').next().unwrap_or(item)
}
