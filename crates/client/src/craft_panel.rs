//! The recipe list of a furnace or forge.

use forager_assets::Assets;
use forager_sim::{Station, World};
use macroquad::prelude::*;

use crate::font::Font;
use crate::hud::Icons;

const WIDTH: f32 = 560.0;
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
    pub fn open(station: u32, kind: Station, last: &str) -> Self {
        let selected = kind
            .recipes()
            .iter()
            .position(|recipe| recipe.item == last)
            .unwrap_or(0);

        Self {
            station,
            kind,
            selected,
            amount: 1,
        }
    }

    /// Takes this frame's keys and mouse, and says what was ordered.
    pub fn input(&mut self) -> Option<Order> {
        let recipes = self.kind.recipes().len();
        let pressed = |keys: [KeyCode; 2]| keys.into_iter().any(is_key_pressed);

        if pressed([KeyCode::Down, KeyCode::S]) {
            self.selected = (self.selected + 1) % recipes;
        }

        if pressed([KeyCode::Up, KeyCode::W]) {
            self.selected = (self.selected + recipes - 1) % recipes;
        }

        if pressed([KeyCode::Right, KeyCode::D]) {
            self.amount = (self.amount + 1).min(MAX_AMOUNT);
        }

        if pressed([KeyCode::Left, KeyCode::A]) {
            self.amount = self.amount.saturating_sub(1).max(1);
        }

        let mouse = Vec2::from(mouse_position());
        let mut confirmed = pressed([KeyCode::Enter, KeyCode::Space]);

        for index in 0..recipes {
            if self.row(index).contains(mouse) {
                if mouse_delta_position() != Vec2::ZERO {
                    self.selected = index;
                }

                if is_mouse_button_pressed(MouseButton::Left) {
                    self.selected = index;
                    confirmed = true;
                }
            }
        }

        let recipe = self.kind.recipes().get(self.selected)?;

        confirmed.then_some(Order {
            station: self.station,
            item: recipe.item,
            amount: self.amount,
        })
    }

    fn area(&self) -> Rect {
        let height = (self.kind.recipes().len() as f32 + 2.0) * ROW + PADDING * 2.0;

        Rect::new(
            (screen_width() - WIDTH) * 0.5,
            (screen_height() - height) * 0.5,
            WIDTH,
            height,
        )
    }

    fn row(&self, index: usize) -> Rect {
        let area = self.area();

        Rect::new(
            area.x + PADDING,
            area.y + PADDING + (index as f32 + 1.0) * ROW,
            WIDTH - PADDING * 2.0,
            ROW,
        )
    }

    pub fn draw(&self, world: &World, font: &Font, icons: &mut Icons, assets: &mut Assets) {
        let area = self.area();
        let title = match self.kind {
            Station::Furnace => "FURNACE",
            Station::Forge => "FORGE",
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

        for (index, recipe) in self.kind.recipes().iter().enumerate() {
            let row = self.row(index);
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
            left(name(recipe.item), row.x + ICON_COLUMN * 2.0, y, WHITE);

            let amount = if index == self.selected {
                self.amount
            } else {
                1
            };

            for (column, &(ingredient, each)) in recipe.ingredients.iter().enumerate() {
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

        let footer = format!(
            "x{}   left/right amount   enter craft   E close",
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
