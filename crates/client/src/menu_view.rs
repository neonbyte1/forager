//! Draws the menu with the original's art and reads mouse and keyboard.

use anyhow::Result;
use forager_assets::Assets;
use forager_server::SlotInfo;
use macroquad::prelude::*;

use crate::font::Font;
use crate::menu::{Action, Choice, Menu, Screen, describe};
use crate::sprite::Animation;

const BACKGROUND_SPRITE: &str = "sprNewMainMenuBackground";
const LOGO_SPRITE: &str = "sprForagerLogo";
/// The buttons' second frame is blank, for a label of our own.
const BLANK_FRAME: usize = 1;
const GREEN_BUTTON: &str = "sprMainMenuPlay";
const YELLOW_BUTTON: &str = "sprMainMenuExtras";
const RED_BUTTON: &str = "sprMainMenuExit";
/// Share of the window's width the logo takes.
const LOGO_WIDTH: f32 = 0.45;
/// Share of the window's height down to the middle of the logo.
const LOGO_MIDDLE: f32 = 0.18;
/// Share of the window's height down to the first button.
const FIRST_BUTTON: f32 = 0.42;
const BUTTON_SIZE: Vec2 = vec2(400.0, 66.0);
const BUTTON_GAP: f32 = 10.0;
/// Room left of the label for the button's icon.
const ICON_WIDTH: f32 = 28.0;
const LABEL_SCALE: f32 = 3.0;
const DETAIL_SCALE: f32 = 2.0;
/// Characters of a join code shown before it is cut.
const SHOWN_CODE: usize = 34;

pub struct MenuView {
    font: Font,
    background: Animation,
    logo: Animation,
    green: Animation,
    yellow: Animation,
    red: Animation,
}

impl MenuView {
    pub fn load(assets: &mut Assets) -> Result<Self> {
        Ok(Self {
            font: Font::load(assets)?,
            background: Animation::load(assets, BACKGROUND_SPRITE)?,
            logo: Animation::load(assets, LOGO_SPRITE)?,
            green: Animation::load(assets, GREEN_BUTTON)?,
            yellow: Animation::load(assets, YELLOW_BUTTON)?,
            red: Animation::load(assets, RED_BUTTON)?,
        })
    }

    pub fn font(&self) -> &Font {
        &self.font
    }

    /// Fills the window with the background, cropping what does not fit.
    pub fn draw_background(&self) {
        let size = self.background.bounds(Vec2::ZERO).size();
        let window = vec2(screen_width(), screen_height());
        let scale = (window / size).max_element();

        self.background
            .draw_frame(0, (window / scale - size) * 0.5, scale);
    }

    /// Draws one frame and says what the player chose in it. `selected` is the
    /// button the keyboard is on.
    pub fn frame(&self, menu: &mut Menu, slots: &[SlotInfo], selected: &mut usize) -> Action {
        let choices = menu.choices(slots.len());
        let window = vec2(screen_width(), screen_height());

        self.draw_background();
        self.draw_logo(window);
        step(selected, choices.len());

        let mouse = Vec2::from(mouse_position());
        let clicked = is_mouse_button_pressed(MouseButton::Left);
        let mut chosen = is_key_pressed(KeyCode::Enter)
            .then(|| choices.get(*selected).copied())
            .flatten();

        for (index, &choice) in choices.iter().enumerate() {
            let top = window.y * FIRST_BUTTON + index as f32 * (BUTTON_SIZE.y + BUTTON_GAP);
            let area = Rect::new(
                (window.x - BUTTON_SIZE.x) * 0.5,
                top,
                BUTTON_SIZE.x,
                BUTTON_SIZE.y,
            );

            // Only a moved mouse takes over from the keyboard.
            if area.contains(mouse) && (clicked || mouse_delta_position() != Vec2::ZERO) {
                *selected = index;
            }

            if area.contains(mouse) && clicked {
                chosen = Some(choice);
            }

            self.draw_button(choice, slots, area, index == *selected);
        }

        self.draw_notes(menu, slots, window);

        if is_key_pressed(KeyCode::Escape) {
            return menu.back();
        }

        if menu.screen == Screen::Join && pasted_by_keys() {
            return Action::Paste;
        }

        match chosen {
            Some(choice) => {
                *selected = 0;

                menu.choose(choice)
            }
            None => Action::Stay,
        }
    }

    fn draw_logo(&self, window: Vec2) {
        let size = self.logo.bounds(Vec2::ZERO).size();
        let scale = window.x * LOGO_WIDTH / size.x;
        let middle = vec2(window.x * 0.5, window.y * LOGO_MIDDLE);

        self.logo.draw_frame(0, middle / scale - size * 0.5, scale);
    }

    fn draw_button(&self, choice: Choice, slots: &[SlotInfo], area: Rect, selected: bool) {
        let (button, label) = match choice {
            Choice::Play => (&self.green, "PLAY".to_owned()),
            Choice::Coop => (&self.yellow, "COOP".to_owned()),
            Choice::Exit => (&self.red, "EXIT".to_owned()),
            Choice::Host => (&self.green, "HOST".to_owned()),
            Choice::Join => (&self.green, "JOIN".to_owned()),
            Choice::SameScreen => (&self.yellow, "SAME SCREEN".to_owned()),
            Choice::Paste => (&self.yellow, "PASTE".to_owned()),
            Choice::Connect => (&self.green, "CONNECT".to_owned()),
            Choice::Back => (&self.red, "BACK".to_owned()),
            Choice::Slot(index) => (
                &self.green,
                slots
                    .get(index)
                    .map_or_else(String::new, |slot| format!("SLOT {}", slot.number + 1)),
            ),
        };
        let tint = if selected { WHITE } else { LIGHTGRAY };

        button.draw_stretched(BLANK_FRAME, area, tint);

        let detail = match choice {
            Choice::Slot(index) => slots.get(index).map(describe),
            _ => None,
        };
        let middle = area.center() + vec2(ICON_WIDTH * 0.5, 0.0);
        let color = if selected { YELLOW } else { WHITE };

        match detail {
            Some(detail) => {
                let quarter = vec2(0.0, area.h * 0.22);

                self.font
                    .draw(&label, middle - quarter, DETAIL_SCALE, color);
                self.font.draw(&detail, middle + quarter, 1.0, WHITE);
            }
            None => self.font.draw(&label, middle, LABEL_SCALE, color),
        }
    }

    fn draw_notes(&self, menu: &Menu, slots: &[SlotInfo], window: Vec2) {
        let line = |share: f32, text: &str, color: Color| {
            let at = vec2(window.x * 0.5, window.y * share);

            self.font.draw(text, at, DETAIL_SCALE, color);
        };

        if let Screen::Slots(_) = menu.screen
            && slots.is_empty()
        {
            line(0.34, "No saves found. See --saves", WHITE);
        }

        if menu.screen == Screen::Join {
            let code = match menu.code.get(..SHOWN_CODE) {
                Some(start) => format!("{start}..."),
                None if menu.code.is_empty() => "Copy the code, then paste".to_owned(),
                None => menu.code.clone(),
            };

            line(0.35, &code, WHITE);
        }

        if let Some(message) = &menu.message {
            line(0.95, message, YELLOW);
        }
    }
}

/// Moves the keyboard selection with the arrow keys or W and S.
fn step(selected: &mut usize, count: usize) {
    if count == 0 {
        return;
    }

    if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S) {
        *selected += 1;
    }

    if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) {
        *selected += count - 1;
    }

    *selected %= count;
}

/// Command+V or Control+V.
fn pasted_by_keys() -> bool {
    let modifier = [
        KeyCode::LeftSuper,
        KeyCode::RightSuper,
        KeyCode::LeftControl,
        KeyCode::RightControl,
    ]
    .into_iter()
    .any(is_key_down);

    modifier && is_key_pressed(KeyCode::V)
}
