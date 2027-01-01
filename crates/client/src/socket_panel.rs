//! Which item to put into a socket or statue.

use forager_assets::Assets;
use forager_sim::World;
use macroquad::prelude::*;

use crate::font::Font;
use crate::icons::Icons;
use crate::input::{self, action};

/// Screen pixels per place.
const SLOT: f32 = 52.0;
const COLUMNS: usize = 8;
const ICON_SCALE: f32 = 2.0;
const PADDING: f32 = 12.0;
const TITLE_SCALE: f32 = 2.0;
const TITLE_HEIGHT: f32 = 36.0;
const BACKGROUND: Color = Color::from_rgba(40, 32, 52, 240);
const PLACE: Color = Color::from_rgba(0, 0, 0, 140);
const SELECTED_LINE: f32 = 3.0;

pub struct SocketPanel {
    pub socket: u32,
    selected: usize,
}

/// The items carried, one of each kind.
fn carried(world: &World) -> Vec<&str> {
    world
        .inventory()
        .slots
        .iter()
        .flatten()
        .map(|(item, _)| item.as_str())
        .collect()
}

impl SocketPanel {
    pub const fn new(socket: u32) -> Self {
        Self {
            socket,
            selected: 0,
        }
    }

    /// Which choice the cursor is on.
    pub const fn selected(&self) -> usize {
        self.selected
    }

    /// Takes this frame's keys and mouse, and says what was chosen.
    pub fn input(&mut self, world: &World) -> Option<String> {
        let items = carried(world);
        let last = items.len().checked_sub(1)?;
        let steps = [
            (action::LEFT, -1),
            (action::RIGHT, 1),
            (action::UP, -(COLUMNS as isize)),
            (action::DOWN, COLUMNS as isize),
        ];
        let controls = input::menu();

        for (direction, step) in steps {
            if controls.stepped(direction) {
                self.selected = self.selected.saturating_add_signed(step);
            }
        }

        self.selected = self.selected.min(last);

        let mouse = Vec2::from(mouse_position());
        let mut chosen = is_key_pressed(KeyCode::Enter)
            || is_key_pressed(KeyCode::Space)
            || controls.pad && controls.pressed(action::INTERACT);

        for place in 0..items.len() {
            if !controls.pad && slot(place, items.len()).contains(mouse) {
                self.selected = place;
                chosen |= is_mouse_button_pressed(MouseButton::Left);
            }
        }

        chosen.then(|| items[self.selected].to_owned())
    }

    pub fn draw(&self, world: &World, font: &Font, icons: &mut Icons, assets: &mut Assets) {
        let items = carried(world);
        let first = slot(0, items.len());
        let rows = items.len().div_ceil(COLUMNS).max(1);
        let frame = Rect::new(
            first.x - PADDING,
            first.y - PADDING - TITLE_HEIGHT,
            COLUMNS as f32 * SLOT + PADDING * 2.0,
            rows as f32 * SLOT + PADDING * 2.0 + TITLE_HEIGHT,
        );
        let title = if items.is_empty() {
            "NOTHING TO OFFER"
        } else {
            "OFFER AN ITEM"
        };

        draw_rectangle(frame.x, frame.y, frame.w, frame.h, BACKGROUND);
        font.draw(
            title,
            vec2(screen_width() * 0.5, first.y - TITLE_HEIGHT),
            TITLE_SCALE,
            YELLOW,
        );

        for (place, item) in items.iter().enumerate() {
            let at = slot(place, items.len());

            draw_rectangle(at.x, at.y, at.w, at.h, PLACE);
            icons.draw(assets, item, at.center() / ICON_SCALE, ICON_SCALE);

            if place == self.selected {
                draw_rectangle_lines(at.x, at.y, at.w, at.h, SELECTED_LINE, YELLOW);
            }
        }
    }
}

fn slot(place: usize, count: usize) -> Rect {
    let rows = count.div_ceil(COLUMNS).max(1);
    let left = (screen_width() - COLUMNS as f32 * SLOT) * 0.5;
    let top = (screen_height() - rows as f32 * SLOT) * 0.5;

    Rect::new(
        left + (place % COLUMNS) as f32 * SLOT,
        top + (place / COLUMNS) as f32 * SLOT,
        SLOT,
        SLOT,
    )
}
