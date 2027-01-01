//! `objInputSelect`: keyboard or controller, asked at the start when a pad is
//! there.

use forager_save::config::option;
use macroquad::prelude::*;

use crate::Shell;
use crate::audio::ui;
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::{CHALK, elastic, wave};
use crate::input::{self, action};
use crate::lui;

const APART: f32 = 250.0;
const HALF: f32 = 100.0;
const FADE_IN: f32 = 0.02;
const FADE_OUT: f32 = 0.05;
const GONE: f32 = 1.5;
const COOLDOWN: f32 = 15.0;
const TICKS_PER_SECOND: f32 = 60.0;
/// The option's value for a controller chosen here.
const CONTROLLER: f64 = 2.0;
const CHOICES: [(&str, &str, f32); 2] = [
    ("sprKeyboard", "configKeyboard", -APART),
    ("sprController", "configController", APART),
];
const CURSOR_SPRITE: &str = "sprCursor";

pub struct InputSelect {
    picked: usize,
    ages: [f32; 2],
    /// Of the black over the screen.
    shade: f32,
    leaving: bool,
    cooldown: f32,
}

impl Default for InputSelect {
    fn default() -> Self {
        Self {
            picked: 0,
            ages: [0.0; 2],
            shade: 1.0,
            leaving: false,
            cooldown: 0.0,
        }
    }
}

impl InputSelect {
    /// A frame of it; `false` once chosen and faded out.
    pub fn frame(&mut self, gui: &mut Gui<'_>, shell: &mut Shell, elapsed: f32) -> bool {
        let ticks = elapsed * TICKS_PER_SECOND;

        if self.leaving {
            self.shade += FADE_OUT * ticks;
        } else {
            self.shade = (self.shade - FADE_IN * ticks).max(0.0);
        }

        for age in &mut self.ages {
            *age += ticks;
        }

        self.cooldown -= ticks;

        let size = gui::size();
        let middle = size * 0.5;
        let now = get_time();

        gui.rect(lui::screen(), BLACK);
        gui.text(
            Face::Plain,
            shell.strings.get("configInput"),
            middle - vec2(0.0, 200.0),
            2.0,
            Align::Centre,
            CHALK,
        );

        for (place, (sprite, text, across)) in CHOICES.into_iter().enumerate() {
            let at = middle + vec2(across, 50.0);
            let grown = elastic(0.75, 1.0, self.ages[place], 60.0);
            let area = Rect::new(at.x - HALF, at.y - HALF, HALF * 2.0, HALF * 2.0);

            gui.nine(
                lui::BOX_SPRITE,
                4,
                Rect::new(
                    at.x - HALF * grown,
                    at.y - HALF * grown,
                    HALF * 2.0 * grown,
                    HALF * 2.0 * grown,
                ),
                WHITE,
            );
            gui.sprite(sprite, 0, at - vec2(0.0, 50.0), grown * 1.5, WHITE);
            gui.text(
                Face::Plain,
                shell.strings.get(text),
                at + vec2(0.0, 50.0),
                grown,
                Align::Centre,
                CHALK,
            );

            if self.picked == place {
                let pulse = HALF * wave(1.1, 1.2, 1.5, now);

                gui.nine(
                    CURSOR_SPRITE,
                    0,
                    Rect::new(at.x - pulse, at.y - pulse, pulse * 2.0, pulse * 2.0),
                    WHITE,
                );
            }

            if gui::hovering(area) && self.picked != place && mouse_delta_position() != Vec2::ZERO {
                self.pick(gui, place);
            }
        }

        if !self.leaving {
            self.input(gui, shell);
        }

        gui.rect(lui::screen(), faded(BLACK, self.shade.min(1.0)));

        !self.leaving || self.shade < GONE
    }

    fn pick(&mut self, gui: &mut Gui<'_>, place: usize) {
        self.picked = place;
        self.ages[place] = 0.0;
        gui.play(ui::DIALOGUE);
    }

    /// Both devices are listened to, whichever is set.
    fn input(&mut self, gui: &mut Gui<'_>, shell: &mut Shell) {
        let pad = shell.input.raw_pad();

        if self.cooldown <= 0.0
            && (pad.sideways || is_key_pressed(KeyCode::A) || is_key_pressed(KeyCode::D))
        {
            self.cooldown = COOLDOWN;
            self.pick(gui, 1 - self.picked);
        }

        let chosen = is_mouse_button_pressed(MouseButton::Left)
            || is_key_pressed(KeyCode::Enter)
            || pad.confirm
            || input::menu().pressed(action::INTERACT);

        if chosen {
            self.leaving = true;
            self.ages[self.picked] = 0.0;
            shell.settings.config.set_number(
                option::INPUT,
                if self.picked == 0 { 0.0 } else { CONTROLLER },
            );
            shell.settings.keep();
            gui.play(ui::CONFIRM);
        }
    }
}
