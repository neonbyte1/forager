//! `uiModeSelect`: the kinds of game a new one can be.

use macroquad::prelude::*;

use super::{Button, ENGLISH_FRAME, GREEN_BUTTON, KINDS, MenuView};
use crate::gui::{Align, Face, Gui, faded};
use crate::hud::CHALK;
use crate::lui::{self, END, MIDDLE};
use crate::menu::{Choice, Menu};
use crate::strings::Strings;

const CHOSEN_RISE: f32 = 250.0;
/// A kind's name wraps at nine tenths of its picture, before its scale of two.
const TITLE_WIDTH: f32 = KIND_SIDE * 0.9 / 2.0;
const DESCRIPTION_WIDTH: f32 = 350.0;
const DESCRIPTION_SCALE: f32 = 1.25;
const DESCRIPTION_LINE: f32 = 30.0 * DESCRIPTION_SCALE;
const MODES_SPRITE: &str = "sprGameModeIcons";
const LOCK_SPRITE: &str = "sprGameModeLock";
const KIND_SCALE: f32 = 5.0;
const KIND_SIDE: f32 = 64.0 * KIND_SCALE;

impl MenuView {
    /// `uiModeSelect`.
    pub(super) fn kinds(
        &self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        menu: &Menu,
        picked: Option<u8>,
        cheats: bool,
    ) -> Vec<Button> {
        let screen = lui::screen();
        let middle = screen.center();
        let mut buttons = Vec::new();

        gui.rect(screen, faded(BLACK, 0.8));

        for (kind, across, frame, name, description) in KINDS {
            let at = match picked {
                None => middle + vec2(across, 0.0),
                Some(chosen) if chosen == kind => middle - vec2(0.0, CHOSEN_RISE),
                Some(_) => continue,
            };
            let open = menu.open(kind);
            let tint = if open { WHITE } else { GRAY };
            let area = Rect::new(
                at.x - KIND_SIDE * 0.5,
                at.y - KIND_SIDE * 0.5,
                KIND_SIDE,
                KIND_SIDE,
            );

            gui.sprite(MODES_SPRITE, frame, at, KIND_SCALE, tint);

            let title = gui.wrap(Face::Menu, strings.get(name), 1.0, TITLE_WIDTH);
            let lines = title.lines().count() as f32;

            gui.text(
                Face::Menu,
                &title,
                at + vec2(0.0, KIND_SIDE * 0.5 - 60.0 + lines * 24.0),
                2.0,
                Align::Centre,
                faded(CHALK, if open { 1.0 } else { 0.5 }),
            );

            if !open {
                gui.sprite(LOCK_SPRITE, 0, at, 3.0, faded(WHITE, 0.8));
            }

            if picked.is_none() {
                // A locked kind is passed over.
                if open {
                    buttons.push(Button {
                        choice: Choice::Kind(kind),
                        area,
                    });
                }

                continue;
            }

            let with_cheats = menu.offers_cheats();
            let (play_y, text_y) = if with_cheats {
                (220.0, 285.0)
            } else {
                (270.0, 330.0)
            };
            let text = gui.wrap(Face::Menu, strings.get(description), 1.0, DESCRIPTION_WIDTH);
            let lines = text.lines().count() as f32;

            // Lines 30 units apart, the whole centred.
            for (number, line) in (0..).zip(text.lines()) {
                let down = (number as f32 - (lines - 1.0) * 0.5) * DESCRIPTION_LINE;

                gui.text(
                    Face::Menu,
                    line,
                    middle + vec2(0.0, text_y + down),
                    DESCRIPTION_SCALE,
                    Align::Centre,
                    CHALK,
                );
            }

            let (picture, origin) = gui.measure(GREEN_BUTTON);
            let play_at = middle + vec2(0.0, play_y);

            gui.sprite(GREEN_BUTTON, ENGLISH_FRAME, play_at, 4.0, WHITE);
            buttons.push(Button {
                choice: Choice::Begin,
                area: Rect::new(
                    play_at.x - origin.x * 4.0,
                    play_at.y - origin.y * 4.0,
                    picture.x * 4.0,
                    picture.y * 4.0,
                ),
            });

            if with_cheats {
                let button = lui::place(
                    screen,
                    vec2(MIDDLE, END),
                    vec2(0.0, -6.0),
                    vec2(picture.x * 2.0, picture.y * 0.95 * 2.0),
                );
                let label = if cheats {
                    "uiCheatsDisable"
                } else {
                    "uiCheatsEnable"
                };

                lui::button(gui, button, strings.get(label), 0, 2.0, true);
                buttons.push(Button {
                    choice: Choice::Cheats,
                    area: button,
                });
            }

            if cheats {
                warning(gui, strings);
            }
        }

        buttons
    }
}

/// What enabling cheats gives up.
fn warning(gui: &mut Gui<'_>, strings: &Strings) {
    let whole = strings.get("uiCheatsDescription");
    let (title, rest) = whole.split_once(':').unwrap_or(("", whole));
    let area = Rect::new(12.0, 12.0, 434.0, 142.0);

    gui.rect(area, faded(BLACK, 0.5));
    gui.text(
        Face::Menu,
        &format!("{title}:"),
        area.point() + vec2(8.0, 20.0),
        1.3,
        Align::Left,
        RED,
    );

    let rest = gui.wrap(Face::Menu, rest.trim_start(), 0.95, 416.0);
    let lines = rest.lines().count() as f32;

    gui.text(
        Face::Menu,
        &rest,
        area.point() + vec2(8.0, 40.0 + lines * 11.4),
        0.95,
        Align::Left,
        CHALK,
    );
}
