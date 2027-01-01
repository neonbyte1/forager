//! `uiSignpostPrompt`: the words for a signpost somebody put down.

use forager_protocol::MenuAction;
use forager_sim::SIGNPOST_LETTERS;
use macroquad::prelude::*;

use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::{CHALK, wave};
use crate::input::{self, action};
use crate::lui;
use crate::player_menu::Order;
use crate::strings::Strings;

const BOX_SIZE: Vec2 = vec2(750.0, 80.0);
const SHADE: f32 = 0.5;

pub struct SignBox {
    sign: u32,
    words: String,
}

impl SignBox {
    pub fn new(sign: u32) -> Self {
        // What was typed before the box opened is not part of the message.
        while get_char_pressed().is_some() {}

        Self {
            sign,
            words: String::new(),
        }
    }

    /// `false` once the words are sent off.
    pub fn screen(
        &mut self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        orders: &mut Vec<Order>,
    ) -> bool {
        while let Some(letter) = get_char_pressed() {
            if !letter.is_control() && self.words.chars().count() < SIGNPOST_LETTERS {
                self.words.extend(letter.to_lowercase());
            }
        }

        if is_key_pressed(KeyCode::Backspace) {
            self.words.pop();
        }

        let size = gui::size();
        let area = Rect::new(
            (size.x - BOX_SIZE.x) * 0.5,
            (size.y - BOX_SIZE.y) * 0.5,
            BOX_SIZE.x,
            BOX_SIZE.y,
        );

        gui.rect(lui::screen(), faded(BLACK, SHADE));
        gui.nine(lui::BOX_SPRITE, 2, area, WHITE);
        gui.text(
            Face::Menu,
            strings.get("uiSignpostPrompt"),
            vec2(size.x * 0.5, area.y - 30.0),
            1.5,
            Align::Centre,
            CHALK,
        );

        let cursor = if wave(0.0, 1.0, 1.0, get_time()) > 0.5 {
            "_"
        } else {
            " "
        };

        gui.fitted(
            Face::Menu,
            &format!("{}{cursor}", self.words),
            area.center(),
            1.5,
            BOX_SIZE.x - 40.0,
            WHITE,
        );

        let controls = input::menu();
        let done = is_key_pressed(KeyCode::Enter)
            || is_key_pressed(KeyCode::Escape)
            || controls.pad && controls.pressed(action::MENU);

        if done {
            orders.push(Order::Menu(MenuAction::Write {
                sign: self.sign,
                words: std::mem::take(&mut self.words),
            }));
        }

        !done
    }
}
