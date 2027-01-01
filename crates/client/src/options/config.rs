//! `objConfigMenu`: the options in two columns, over the main menu or as the last
//! tab of the player's menu.

use forager_save::config::option;
use macroquad::prelude::*;

use self::rows::{EXIT_ROW, REMAP_ROW};
use super::rebind::RebindMenu;
use crate::Shell;
use crate::audio::ui;
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::{CHALK, elastic, wave};
use crate::input::{self, action};
use crate::lui;
use crate::strings::language_name;

mod rows;

const BOX_WIDTH: f32 = 1100.0;
/// `_uninit_static_27e` of the draw event.
const BOX_HEIGHT: f32 = 638.0;
const ROWS_PER_COLUMN: usize = 10;
const COLUMN_STEP: f32 = 550.0;
const ROW_STEP: f32 = 62.0;
const ROW_HALF: Vec2 = vec2(200.0, 25.0);
const HIGHLIGHT: Vec2 = vec2(215.0, 25.0);
const HIGHLIGHT_COLOR: Color = Color::from_rgba(128, 128, 128, 255);
/// How far left and right of the column's middle the name and value stand.
const NAME_AT: f32 = -130.0;
const VALUE_AT: f32 = 100.0;
/// The sprite fonts are drawn this much below the bitmap ones.
const WESTERN_DROP: f32 = 9.0;
const EXIT_SHIFT: f32 = 75.0;
const EXIT_COLOR: Color = Color::from_rgba(252, 160, 64, 255);
const ARROW_AT: f32 = 90.0;
const ARROW_REACH: f32 = 90.0;
const ARROW_SWING: f32 = 5.0;
const ARROW_HALF: f32 = 25.0;
const BAR: Rect = Rect::new(40.0, -10.0, 100.0, 20.0);
const BAR_LOW: Color = Color::from_rgba(192, 192, 192, 255);
const ARROW_SPRITE: &str = "sprArrowSmall";
const CONTROLLER_SPRITE: &str = "sprController";
const FADE_IN: f32 = 0.08;
const TICKS_PER_SECOND: f32 = 60.0;
const GROWING_TICKS: f32 = 60.0;
const COOLDOWN: f32 = 10.0;

/// What came of a frame of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Open,
    Closed,
    /// Leave the game for the main menu.
    Exit,
}

pub struct ConfigMenu {
    in_game: bool,
    /// The row a controller is on.
    row: usize,
    /// Ticks since each row was last touched, which its growing is reckoned from.
    ages: [f32; EXIT_ROW + 1],
    alpha: f32,
    cooldown: f32,
    rebind: Option<RebindMenu>,
}

impl ConfigMenu {
    pub fn new(in_game: bool) -> Self {
        Self {
            in_game,
            row: usize::from(in_game),
            ages: [0.0; EXIT_ROW + 1],
            alpha: 0.0,
            cooldown: COOLDOWN,
            rebind: None,
        }
    }

    /// Whether the keys belong to the rebinding.
    pub const fn rebinding(&self) -> bool {
        self.rebind.is_some()
    }

    /// Draws a frame and takes its input.
    pub fn frame(&mut self, gui: &mut Gui<'_>, shell: &mut Shell, elapsed: f32) -> Outcome {
        let ticks = elapsed * TICKS_PER_SECOND;

        self.alpha = (self.alpha + FADE_IN * ticks).min(1.0);

        for age in &mut self.ages {
            *age += ticks;
        }

        if let Some(mut rebind) = self.rebind.take() {
            // Drawn behind, and deaf to the mouse.
            self.draw(gui, shell, false);

            if rebind.frame(gui, shell, elapsed) {
                self.rebind = Some(rebind);
            } else {
                self.cooldown = COOLDOWN;
                shell.settings.keep();
            }

            return Outcome::Open;
        }

        let mut outcome = self.draw(gui, shell, true);

        self.cooldown = (self.cooldown - ticks).max(0.0);

        if !self.in_game && input::menu().pressed(action::MENU) {
            gui.play(ui::CANCEL);
            outcome = Outcome::Closed;
        }

        if self.cooldown <= 0.0 && outcome == Outcome::Open {
            outcome = self.controller(gui, shell);
        }

        if outcome != Outcome::Open {
            shell.settings.keep();
        }

        outcome
    }

    /// The directions and the button of a controller.
    fn controller(&mut self, gui: &mut Gui<'_>, shell: &mut Shell) -> Outcome {
        let controls = input::menu();

        if !controls.pad {
            return Outcome::Open;
        }

        let pads = shell.input.pads();
        let controller = shell.settings.controller();

        for (action, down) in [(action::DOWN, true), (action::UP, false)] {
            if controls.down(action) {
                self.row = rows::step(self.row, down, pads, controller, self.in_game);
                self.touch(self.row);
                self.cooldown = COOLDOWN;
                gui.play(ui::DIALOGUE);

                return Outcome::Open;
            }
        }

        for (action, right) in [(action::LEFT, false), (action::RIGHT, true)] {
            if controls.down(action) && self.row < REMAP_ROW {
                self.press(gui, shell, self.row, right);
                self.cooldown = COOLDOWN;

                return Outcome::Open;
            }
        }

        if controls.pressed(action::INTERACT) {
            return self.choose(gui, self.row);
        }

        Outcome::Open
    }

    fn touch(&mut self, row: usize) {
        self.ages[row] = 0.0;
    }

    fn press(&mut self, gui: &mut Gui<'_>, shell: &mut Shell, row: usize, right: bool) {
        // The language is chosen in the main menu.
        if row == option::LANGUAGE && self.in_game {
            return;
        }

        rows::press(&mut shell.settings.config, row, right);

        // A controller cannot be chosen where none is.
        if shell.settings.controller() && shell.input.pads() == 0 {
            shell.settings.config.set_number(option::INPUT, 0.0);
        }

        self.touch(row);
        gui.play(ui::SCROLL);
    }

    /// The rows that are buttons.
    fn choose(&mut self, gui: &mut Gui<'_>, row: usize) -> Outcome {
        match row {
            REMAP_ROW => {
                self.rebind = Some(RebindMenu::default());
                self.touch(row);
                gui.play(ui::SCROLL);

                Outcome::Open
            }
            EXIT_ROW if self.in_game => {
                gui.play(ui::SCROLL);

                Outcome::Exit
            }
            _ => Outcome::Open,
        }
    }

    /// Draws the box and its rows, and takes the mouse.
    fn draw(&mut self, gui: &mut Gui<'_>, shell: &mut Shell, listening: bool) -> Outcome {
        let size = gui::size();
        let middle = size.x * 0.5;
        let alpha = self.alpha;
        let top = size.y / 19.0 + 1.0 - 10.0;
        let mut outcome = Outcome::Open;

        gui.rect(lui::screen(), faded(BLACK, alpha / 1.5));
        gui.nine(
            lui::BOX_SPRITE,
            4,
            Rect::new(
                middle - BOX_WIDTH * 0.5 * alpha,
                top,
                BOX_WIDTH * alpha,
                BOX_HEIGHT * alpha,
            ),
            faded(WHITE, alpha),
        );

        let pads = shell.input.pads();
        let controller = shell.settings.controller();
        let mouse = listening && !input::menu().pad;
        let mut x = middle - BOX_WIDTH / 4.0;
        let mut place = 0;

        for row in 0..=EXIT_ROW {
            if !rows::shown(row, pads, controller, self.in_game) {
                continue;
            }

            if place == ROWS_PER_COLUMN {
                place = 0;
                x += COLUMN_STEP;
            }

            let y = size.y / 19.0 + 35.0 + place as f32 * ROW_STEP;

            place += 1;

            let area = Rect::new(
                x - ROW_HALF.x,
                y - ROW_HALF.y,
                ROW_HALF.x * 2.0,
                ROW_HALF.y * 2.0,
            );

            // A controller's cursor is the row itself, not the pointer.
            if mouse && gui::hovering(area) && self.row != row {
                self.row = row;
                self.touch(row);
                gui.play(ui::DIALOGUE);
            }

            if self.row == row {
                gui.round_rect(
                    Rect::new(
                        x - HIGHLIGHT.x,
                        y - HIGHLIGHT.y,
                        HIGHLIGHT.x * 2.0,
                        HIGHLIGHT.y * 2.0,
                    ),
                    faded(HIGHLIGHT_COLOR, alpha / 2.0),
                );
            }

            let grown = elastic(0.5, 1.0, self.ages[row], GROWING_TICKS);

            self.row_text(gui, shell, row, vec2(x, y), grown);

            if row == REMAP_ROW {
                gui.sprite(
                    CONTROLLER_SPRITE,
                    0,
                    vec2(x - 120.0, y - 4.0),
                    grown / 2.0,
                    faded(WHITE, alpha),
                );

                if mouse && gui::hovering(area) && gui::clicked() {
                    outcome = self.choose(gui, row);
                }

                continue;
            }

            if row == EXIT_ROW {
                if mouse && gui::hovering(area) && gui::clicked() {
                    outcome = self.choose(gui, row);
                }

                continue;
            }

            if row == option::LANGUAGE && self.in_game {
                continue;
            }

            let swing = wave(0.0, 1.0, 2.0, get_time()) * ARROW_SWING;

            for right in [true, false] {
                let way = if right { 1.0 } else { -1.0 };
                let at = vec2(x + ARROW_AT + way * (ARROW_REACH + swing), y);

                gui.sprite_ext(
                    ARROW_SPRITE,
                    0,
                    at,
                    vec2(way * grown, grown),
                    0.0,
                    faded(WHITE, alpha),
                );

                let over = Rect::new(
                    at.x - ARROW_HALF,
                    at.y - ARROW_HALF,
                    ARROW_HALF * 2.0,
                    ARROW_HALF * 2.0,
                );

                if mouse && gui::clicked() && gui::hovering(over) {
                    self.press(gui, shell, row, right);
                }
            }
        }

        outcome
    }

    /// The name and value of a row, and its bar.
    fn row_text(&self, gui: &mut Gui<'_>, shell: &Shell, row: usize, at: Vec2, grown: f32) {
        let strings = &shell.strings;
        let config = &shell.settings.config;
        let text = |key: &str| strings.get(key).to_owned();
        let yes_no = |on: bool| text(if on { "configYes" } else { "configNo" });
        let choice = |held: &str, other: &str, key: &str| match held {
            "yes" => text("configYes"),
            "no" => text("configNo"),
            _ if held == other => text(key),
            _ => held.to_owned(),
        };
        let (name, value) = match row {
            option::LANGUAGE => (
                text("configLanguage"),
                language_name(config.text(row)).to_owned(),
            ),
            option::FULLSCREEN => (text("configFullscreen"), yes_no(config.flag(row))),
            option::VSYNC => (text("configVsync"), yes_no(config.flag(row))),
            option::SOUND => (text("configSound"), String::new()),
            option::MUSIC => (text("configMusic"), String::new()),
            option::INPUT => (
                text("configInput"),
                text(if config.flag(row) {
                    "configController"
                } else {
                    "configKeyboard"
                }),
            ),
            option::VIBRATION => (text("configVibration"), yes_no(config.flag(row))),
            option::FPS => (text("configFPS"), yes_no(config.flag(row))),
            option::TOAST => (
                text("configToast"),
                choice(config.text(row), "new only", "configNewOnly"),
            ),
            option::GLYPHS => (text("configGlyph"), config.text(row).to_owned()),
            option::RANGES => (
                text("configAOE"),
                choice(config.text(row), "build only", "configOnlyBuilding"),
            ),
            option::ZOOM => (text("configZoom"), String::new()),
            option::FLASH => (text("configScreenFlash"), yes_no(config.flag(row))),
            option::SHAKE => (text("configScreenShake"), yes_no(config.flag(row))),
            option::EXPERIENCE => (text("configXP"), yes_no(config.flag(row))),
            option::FLOATING => (text("configFloat"), yes_no(config.flag(row))),
            option::BOUNCE => (text("configBounce"), yes_no(config.flag(row))),
            option::PAN => (text("configCameraPan"), yes_no(config.flag(row))),
            option::WEATHER => (text("configWeather"), yes_no(config.flag(row))),
            REMAP_ROW => (String::new(), text("configRemap")),
            _ => (String::new(), text("configExit")),
        };
        let (color, shift) = match row {
            option::LANGUAGE if self.in_game => (HIGHLIGHT_COLOR, 0.0),
            EXIT_ROW => (EXIT_COLOR, EXIT_SHIFT),
            _ => (CHALK, 0.0),
        };
        let drop = if gui.western() { WESTERN_DROP } else { 0.0 };

        for (text, across) in [(name, NAME_AT), (value, VALUE_AT)] {
            if !text.is_empty() {
                gui.text(
                    Face::Plain,
                    &text,
                    at + vec2(across - shift, drop),
                    grown,
                    Align::Centre,
                    faded(color, self.alpha),
                );
            }
        }

        let share = match row {
            option::SOUND | option::MUSIC => config.number(row) as f32,
            option::ZOOM => config.number(row) as f32 / 100.0,
            _ => return,
        };
        let bar = BAR.offset(at);

        gui.rect(bar, faded(BLACK, self.alpha));
        gui.rect(
            Rect::new(bar.x, bar.y, bar.w * share, bar.h),
            faded(
                Color::new(
                    BAR_LOW.r + (1.0 - BAR_LOW.r) * share,
                    BAR_LOW.g + (1.0 - BAR_LOW.g) * share,
                    BAR_LOW.b + (1.0 - BAR_LOW.b) * share,
                    1.0,
                ),
                self.alpha,
            ),
        );
    }
}
