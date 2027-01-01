//! `objRebindMenu`: the keys or buttons of nine actions, two of each.

use forager_save::config::{Device, UNBOUND};
use macroquad::prelude::*;

use crate::Shell;
use crate::audio::{sound, ui};
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::{CHALK, wave};
use crate::input::{self, action, codes, pad_glyphs};
use crate::lui;

/// The actions of the rows with their texts.
const ROWS: [(usize, &str); 9] = [
    (action::UP, "configUp"),
    (action::RIGHT, "configRight"),
    (action::DOWN, "configDown"),
    (action::LEFT, "configLeft"),
    (action::DODGE, "configDodge"),
    (action::INTERACT, "configInteract"),
    (action::ATTACK, "configAttack"),
    (action::MENU, "configToggleMenu"),
    (action::MISC, "configMisc"),
];
const ROW_HEIGHT: f32 = 58.0;
const COLUMN: f32 = 250.0;
const TOP: f32 = 130.0;
const HEADER_Y: f32 = 125.0;
/// Bitmap fonts stand this much higher.
const OTHER_RISE: f32 = 10.0;
const GLYPH_SCALE: f32 = 0.5;
const RESET_AT: f32 = 40.0;
const RESET_RATE: f32 = 0.0085;
const RESET_FULL: f32 = 1.5;
/// The frames of `Backspace` and `Start`, which put the defaults back when held.
const BACKSPACE_FRAME: usize = 21;
const START_FRAME: usize = 16;
const BACKSPACE: i32 = 8;
const START: i32 = 32778;
/// A pad's dodge is the right stick, which cannot be changed.
const RIGHT_STICK_FRAME: usize = 6;
const NOTHING_FRAME: usize = 17;
const KEYBOARD_SPRITE: &str = "sprKeyboard";
const CONTROLLER_SPRITE: &str = "sprController";
const KEYBOARD_GLYPHS: &str = "sprGlyphsKeyboardNew";
const ARROW_SPRITE: &str = "sprArrow";
const DIVIDER_SPRITE: &str = "sprPixel";
const HIGHLIGHT: Color = Color::from_rgba(128, 128, 128, 255);
const UNUSED: f32 = 0.25;
const COOLDOWN: f32 = 8.0;
const OPENING_COOLDOWN: f32 = 5.0;
const TICKS_PER_SECOND: f32 = 60.0;
const FADE: f32 = 0.08;

/// Waiting for the key or button of a place.
struct Listening {
    row: usize,
    secondary: bool,
    /// Only once the pad has been let go of is a press a new one.
    armed: bool,
}

pub struct RebindMenu {
    device: Option<Device>,
    row: usize,
    secondary: bool,
    listening: Option<Listening>,
    cooldown: f32,
    alpha: f32,
    closing: bool,
    /// How far holding the reset button has come, up to [`RESET_FULL`].
    resetting: f32,
    /// Rows that hold nothing, drawn large until something is given to them.
    missing: u16,
}

impl Default for RebindMenu {
    fn default() -> Self {
        Self {
            device: None,
            row: 0,
            secondary: false,
            listening: None,
            cooldown: OPENING_COOLDOWN,
            alpha: 0.0,
            closing: false,
            resetting: 0.0,
            missing: 0,
        }
    }
}

impl RebindMenu {
    /// A frame of it; `false` once it has closed.
    pub fn frame(&mut self, gui: &mut Gui<'_>, shell: &mut Shell, elapsed: f32) -> bool {
        let ticks = elapsed * TICKS_PER_SECOND;
        let device = *self.device.get_or_insert(shell.settings.device());
        let way = if self.closing { -1.0 } else { 1.0 };

        self.alpha = (self.alpha + way * FADE * ticks).clamp(0.0, 1.0);

        if self.closing && self.alpha <= 0.0 {
            return false;
        }

        self.listen(gui, shell, device);
        self.draw(gui, shell, device);

        if self.listening.is_some() || self.closing {
            return true;
        }

        self.cooldown = (self.cooldown - ticks).max(0.0);

        let controls = input::menu();

        if controls.pressed(action::MENU) {
            self.close(gui, shell);
        }

        if controls.pressed(action::BEFORE) || controls.pressed(action::AFTER) {
            self.switch(device);
        }

        self.hold_to_reset(gui, shell, device, ticks);

        if controls.pad && self.cooldown <= 0.0 {
            self.steer(gui, device);
        }

        true
    }

    fn switch(&mut self, device: Device) {
        self.device = Some(match device {
            Device::Keyboard => Device::Gamepad,
            Device::Gamepad => Device::Keyboard,
        });
    }

    /// Whether the row cannot be changed on this device.
    fn fixed(row: usize, device: Device) -> bool {
        device == Device::Gamepad && ROWS[row].0 == action::DODGE
    }

    /// Esc or `B`: stays open while an action has nothing.
    fn close(&mut self, gui: &mut Gui<'_>, shell: &Shell) {
        self.missing = 0;

        for (row, &(action, _)) in ROWS.iter().enumerate() {
            let empty = [Device::Keyboard, Device::Gamepad]
                .into_iter()
                .filter(|&device| !Self::fixed(row, device))
                .any(|device| shell.settings.config.bindings(device)[action] == [UNBOUND; 2]);

            if empty {
                self.missing |= 1 << row;
            }
        }

        if self.missing == 0 {
            self.closing = true;
        }

        gui.play(ui::CANCEL);
    }

    /// Takes the key or button waited for.
    fn listen(&mut self, gui: &mut Gui<'_>, shell: &mut Shell, device: Device) {
        let Some(waiting) = &mut self.listening else {
            return;
        };

        if !waiting.armed {
            waiting.armed = device == Device::Keyboard || shell.input.pad_at_rest();

            return;
        }

        let Some(code) = shell.input.detect(device) else {
            return;
        };
        let known = match device {
            Device::Keyboard => codes::BINDABLE_KEYS.contains(&code),
            Device::Gamepad => {
                codes::BINDABLE_PAD.contains(&code.abs()) || codes::stick(code).is_some()
            }
        };

        if known {
            shell
                .settings
                .config
                .reassign(device, ROWS[waiting.row].0, waiting.secondary, code);
            gui.play(ui::CONFIRM);
        }

        self.missing = 0;
        self.listening = None;
        self.cooldown = COOLDOWN;
    }

    fn start(&mut self, row: usize, secondary: bool) {
        self.row = row;
        self.secondary = secondary;
        self.listening = Some(Listening {
            row,
            secondary,
            armed: false,
        });
    }

    fn steer(&mut self, gui: &mut Gui<'_>, device: Device) {
        let controls = input::menu();
        let step = if controls.down(action::DOWN) {
            1
        } else if controls.down(action::UP) {
            ROWS.len() - 1
        } else if controls.down(action::LEFT) || controls.down(action::RIGHT) {
            self.secondary = !self.secondary;
            self.cooldown = COOLDOWN;
            gui.play(ui::SCROLL);

            return;
        } else {
            if controls.pressed(action::INTERACT) && !Self::fixed(self.row, device) {
                self.start(self.row, self.secondary);
            }

            return;
        };

        self.row = (self.row + step) % ROWS.len();

        if Self::fixed(self.row, device) {
            self.row = (self.row + step) % ROWS.len();
        }

        self.cooldown = COOLDOWN;
        gui.play(ui::SCROLL);
    }

    fn hold_to_reset(&mut self, gui: &mut Gui<'_>, shell: &mut Shell, device: Device, ticks: f32) {
        let held = is_key_down_code(BACKSPACE) || shell.input.holding_button(START);

        if !held {
            if self.resetting > 0.0 {
                shell.audio.stop_sound(sound::DELETE_LOOP);
                gui.play(ui::CANCEL);
                self.resetting = 0.0;
            }

            return;
        }

        if self.resetting <= 0.0 {
            shell.audio.start_loop(sound::DELETE_LOOP, 1.0, 1.0);
        }

        self.resetting = (self.resetting + RESET_RATE * ticks).min(RESET_FULL);
        shell
            .audio
            .set_pitch(sound::DELETE_LOOP, self.resetting / 2.0 + 0.75);

        if self.resetting >= RESET_FULL {
            shell.settings.config.reset(device);
            shell.audio.stop_sound(sound::DELETE_LOOP);
            gui.play(ui::CONFIRM);
            self.resetting = 0.0;
            self.cooldown = COOLDOWN;
        }
    }

    fn draw(&mut self, gui: &mut Gui<'_>, shell: &Shell, device: Device) {
        let size = gui::size();
        let middle = size.x * 0.5;
        let alpha = self.alpha;
        let tint = faded(WHITE, alpha);
        let row_height = ROW_HEIGHT * alpha;
        let column = COLUMN * alpha;
        let height = (ROWS.len() as f32 * row_height + 5.0) * alpha;
        let top = TOP * alpha;
        let names = middle - column * 1.5;
        let primary = middle - column * 0.5;
        let secondary = middle + column * 0.5;
        let strings = &shell.strings;
        let rise = if gui.western() { 0.0 } else { OTHER_RISE };
        let glyphs = match device {
            Device::Keyboard => KEYBOARD_GLYPHS,
            Device::Gamepad => pad_glyphs(
                shell
                    .settings
                    .config
                    .text(forager_save::config::option::GLYPHS),
            ),
        };

        gui.rect(lui::screen(), faded(BLACK, alpha / 1.5));
        self.header(gui, device, middle);

        for (text, at) in [
            ("configActions", names),
            ("configPrimary", primary),
            ("configSecondary", secondary),
        ] {
            gui.text(
                Face::Plain,
                strings.get(text),
                vec2(at + column * 0.5, HEADER_Y - rise),
                1.0,
                Align::Centre,
                faded(CHALK, alpha),
            );
        }

        gui.nine(
            lui::BOX_SPRITE,
            4,
            Rect::new(names, top, column, height),
            tint,
        );
        gui.nine(
            lui::BOX_SPRITE,
            4,
            Rect::new(primary, top, column * 2.0, height),
            tint,
        );
        gui.sprite_ext(
            DIVIDER_SPRITE,
            0,
            vec2(secondary, top + 2.0),
            vec2(2.0, height - 7.0),
            0.0,
            tint,
        );

        let bindings = shell.settings.config.bindings(device);
        let mouse = !input::menu().pad && self.listening.is_none() && !self.closing;

        for (row, &(action, text)) in ROWS.iter().enumerate() {
            let y = top + row as f32 * row_height;
            let fixed = Self::fixed(row, device);
            let places = [primary, secondary].map(|x| Rect::new(x, y, column, row_height));

            for (side, area) in places.into_iter().enumerate() {
                if mouse && !fixed && gui::hovering(area) {
                    let second = side == 1;

                    if (self.row, self.secondary) != (row, second) {
                        (self.row, self.secondary) = (row, second);
                        gui.play(ui::SCROLL);
                    }

                    if gui::clicked() {
                        self.start(row, second);
                    }
                }
            }

            if self.row == row && !fixed {
                let area = places[usize::from(self.secondary)];

                gui.round_rect(
                    Rect::new(area.x + 2.0, area.y + 1.0, area.w - 4.0, area.h - 2.0),
                    faded(HIGHLIGHT, alpha / 2.0),
                );
            }

            let grown = if self.missing & (1 << row) == 0 {
                1.0
            } else {
                1.4
            };

            gui.text(
                Face::Plain,
                strings.get(text),
                vec2(names + column * 0.5, y - rise + row_height * 0.5),
                grown,
                Align::Centre,
                faded(CHALK, if fixed { 0.5 * alpha } else { alpha }),
            );

            let frames = if fixed {
                [RIGHT_STICK_FRAME, NOTHING_FRAME]
            } else {
                bindings[action].map(|code| match device {
                    Device::Keyboard => codes::key_frame(code),
                    Device::Gamepad => codes::pad_frame(code),
                })
            };

            for (area, frame) in places.into_iter().zip(frames) {
                gui.sprite(
                    glyphs,
                    frame,
                    area.center(),
                    grown * GLYPH_SCALE * alpha,
                    faded(WHITE, if fixed { 0.5 } else { 1.0 }),
                );
            }

            for (x, width) in [(names, column), (primary, column * 2.0)] {
                gui.rect(
                    Rect::new(x + 2.0, y, width - 4.0, 2.0),
                    faded(WHITE, 0.25 * alpha),
                );
            }
        }

        if let Some(waiting) = &self.listening {
            // The whole screen darkens but the row waiting.
            let area = Rect::new(
                names,
                top + waiting.row as f32 * row_height,
                column * 3.0,
                row_height,
            );
            let shade = faded(BLACK, 0.8);

            gui.rect(Rect::new(0.0, 0.0, size.x, area.y), shade);
            gui.rect(
                Rect::new(0.0, area.bottom(), size.x, size.y - area.bottom()),
                shade,
            );
            gui.rect(Rect::new(0.0, area.y, area.x, area.h), shade);
            gui.rect(
                Rect::new(area.right(), area.y, size.x - area.right(), area.h),
                shade,
            );

            let x = if waiting.secondary {
                secondary
            } else {
                primary
            };

            gui.round_rect(Rect::new(x, area.y, column, row_height), faded(WHITE, 0.5));
        }

        let shake = wave(-10.0, 10.0, 0.25, get_time()) * self.resetting;
        let reset = match device {
            Device::Keyboard => BACKSPACE_FRAME,
            Device::Gamepad => START_FRAME,
        };

        gui.sprite_ext(
            glyphs,
            reset,
            vec2(50.0, size.y - RESET_AT),
            Vec2::splat(0.75),
            shake.to_radians(),
            WHITE,
        );
        gui.text(
            Face::Plain,
            strings.get("configDefault"),
            vec2(100.0, size.y - RESET_AT - rise),
            1.3,
            Align::Left,
            WHITE,
        );
    }

    /// Which of the two is shown, and what turns to the other.
    fn header(&mut self, gui: &mut Gui<'_>, device: Device, middle: f32) {
        let alpha = self.alpha;
        let swing = wave(0.0, 5.0, 1.0, get_time());
        let controls = input::menu();

        gui.nine(
            lui::BOX_SPRITE,
            4,
            Rect::new(
                middle - 120.0 * alpha,
                15.0,
                240.0 * alpha,
                100.0 * alpha - 15.0,
            ),
            faded(WHITE, alpha),
        );

        for (sprite, x, shown) in [
            (KEYBOARD_SPRITE, -60.0, Device::Keyboard),
            (CONTROLLER_SPRITE, 60.0, Device::Gamepad),
        ] {
            let lit = if device == shown { 1.0 } else { UNUSED };

            gui.sprite(
                sprite,
                0,
                vec2(middle + x, 46.0 * alpha),
                alpha,
                faded(WHITE, lit),
            );
        }

        let column = COLUMN * alpha;

        for (action, side) in [(action::BEFORE, -1.0), (action::AFTER, 1.0)] {
            let edge = middle + side * column * 0.5;
            let y = 50.0 * alpha;

            gui.prompt(
                action,
                vec2(edge + side * (50.0 - swing), y),
                GLYPH_SCALE,
                faded(WHITE, alpha),
            );

            let arrow = vec2(edge + side * (100.0 - swing), y);

            gui.sprite_ext(
                ARROW_SPRITE,
                0,
                arrow,
                Vec2::splat(side),
                0.0,
                faded(WHITE, alpha),
            );

            let over = Rect::new(arrow.x - 25.0, arrow.y - 25.0, 50.0, 50.0);

            if !controls.pad && gui::hovering(over) && gui::clicked() {
                self.switch(device);
            }
        }
    }
}

fn is_key_down_code(code: i32) -> bool {
    codes::keys(code).any(is_key_down)
}
