//! What pops up over the game: new gear (`objItemGet`) and the experience a deed
//! taught (`objXpPopUp`).

use std::collections::VecDeque;

use forager_sim::{World, registry};
use macroquad::prelude::*;
use macroquad::rand::gen_range;

use crate::audio::ui;
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::{CHALK, elastic};
use crate::input::{self, action};
use crate::lui;
use crate::strings::Strings;

const TICKS_PER_SECOND: f32 = 60.0;
/// Where the picture comes to rest, in the original's 1280 by 720.
const RESTS: Vec2 = vec2(640.0, 360.0);
const SIZE: f32 = 6.0;
const FLIGHT_TICKS: f32 = 90.0;
const GROWTH_TICKS: f32 = 120.0;
const PULSE_TICKS: f32 = 60.0;
const TEXT_AFTER: f32 = 90.0;
/// Before it can be dismissed.
const HOLD_TICKS: f32 = 60.0;
const FLASH_TICKS: f32 = 10.0;
const FADE: f32 = 0.08;
const TEXT_FADE: f32 = 0.1;
const GLOW_SPRITE: &str = "sprGlow";
const SKILL_GLOW_SPRITE: &str = "sprSkillGlow";
/// An experience number grows to this and stays this long before it rises away.
const XP_SIZE: f32 = 0.35;
const XP_TILT: f32 = 30.0;
const XP_STAY: f32 = 1.4 * TICKS_PER_SECOND;
const XP_FADE: f32 = 0.05;
const XP_GROWTH_TICKS: f32 = 60.0;
const XP_ABOVE: f32 = 8.0;

/// `Easing` 17, which the picture flies in by.
fn ease_out(share: f32) -> f32 {
    if share >= 1.0 {
        1.0
    } else {
        1.0 - 2.0_f32.powf(-10.0 * share.max(0.0))
    }
}

struct Got {
    item: &'static str,
    damage: f32,
    from: Vec2,
    age: f32,
    /// It has landed and `age` counts from there.
    landed: bool,
    flash: f32,
    alpha: f32,
    text_alpha: f32,
    leaving: bool,
}

struct Experience {
    /// In the world.
    at: Vec2,
    text: String,
    tilt: f32,
    age: f32,
    alpha: f32,
}

#[derive(Default)]
pub struct Popups {
    /// What was worn in each gear category.
    worn: Option<Vec<Option<String>>>,
    waiting: VecDeque<Got>,
    experience: Vec<Experience>,
    /// The level, the experience in it and what the next takes.
    total: Option<(u32, f32, f32)>,
}

impl Popups {
    /// Whether one is up, which keeps everybody from acting.
    pub fn showing(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// Notices what is new. `from` is where the first player stands on screen.
    pub fn watch(&mut self, world: &World, at: Option<Vec2>, from: Vec2, deeds: bool) {
        let now: Vec<Option<&str>> = registry::categories()
            .iter()
            .map(|category| world.worn(category.key))
            .collect();

        if let Some(before) = &self.worn {
            let changed = now
                .iter()
                .zip(before)
                .filter(|(now, before)| **now != before.as_deref())
                .filter_map(|(now, _)| registry::item_of((*now)?));

            for item in changed {
                self.waiting.push_back(Got {
                    item: item.key,
                    damage: item.damage,
                    from,
                    age: 0.0,
                    landed: false,
                    flash: 0.0,
                    alpha: 0.0,
                    text_alpha: 0.0,
                    leaving: false,
                });
            }
        }

        if self.worn.as_ref().is_none_or(|before| {
            now.iter()
                .zip(before)
                .any(|(now, before)| *now != before.as_deref())
        }) {
            self.worn = Some(
                now.into_iter()
                    .map(|item| item.map(str::to_owned))
                    .collect(),
            );
        }

        let vitals = world.vitals();
        let now = (vitals.level, vitals.experience, vitals.next_level);

        if let Some((level, experience, next)) = self.total.replace(now) {
            let gained = if level == now.0 {
                now.1 - experience
            } else {
                next - experience + now.1
            };

            if let Some(at) = at.filter(|_| deeds && gained >= 0.5) {
                self.experience.push(Experience {
                    at: at - vec2(0.0, XP_ABOVE),
                    text: format!("+{}xp", gained.round()),
                    tilt: if gen_range(0, 2) == 0 {
                        -XP_TILT
                    } else {
                        XP_TILT
                    },
                    age: 0.0,
                    alpha: 1.0,
                });
            }
        }
    }

    /// The experience numbers, which `on_screen` places.
    pub fn draw_experience(
        &mut self,
        gui: &mut Gui<'_>,
        on_screen: impl Fn(Vec2) -> Vec2,
        zoom: f32,
        elapsed: f32,
    ) {
        let ticks = elapsed * TICKS_PER_SECOND;

        for number in &mut self.experience {
            number.age += ticks;

            if number.age > XP_STAY {
                number.at.y -= ticks;
                number.alpha -= XP_FADE * ticks;
            }

            let grown = elastic(0.0, XP_SIZE, number.age, XP_GROWTH_TICKS) * zoom;
            let turn = elastic(number.tilt, 0.0, number.age, XP_GROWTH_TICKS);

            gui.turned_text(
                Face::Experience,
                &number.text,
                on_screen(number.at),
                grown,
                // The original turns counterclockwise.
                -turn.to_radians(),
                faded(WHITE, number.alpha),
            );
        }

        self.experience.retain(|number| number.alpha > 0.0);
    }

    /// The front one of what was got. `hurried` is the secret that skips it.
    pub fn draw(&mut self, gui: &mut Gui<'_>, strings: &Strings, elapsed: f32, hurried: bool) {
        // A hurried screen is gone at once, but was made, which is heard.
        if hurried {
            for _ in self.waiting.drain(..).filter(|got| got.age <= 0.0) {
                gui.play(ui::CHEST_JINGLE);
            }
        }

        let ticks = elapsed * TICKS_PER_SECOND;
        let Some(got) = self.waiting.front_mut() else {
            return;
        };

        if got.age <= 0.0 && !got.landed {
            gui.play(ui::CHEST_JINGLE);
        }

        got.age += ticks;
        got.flash = (got.flash - ticks).max(0.0);

        let rests = gui::size() * 0.5 - vec2(1280.0, 720.0) * 0.5 + RESTS;
        let (scale, turn, at) = if got.landed {
            let scale = elastic(SIZE / 2.0, SIZE * 1.5, got.age, PULSE_TICKS);

            (scale, 0.0, rests)
        } else {
            let scale = elastic(0.0, SIZE, got.age, GROWTH_TICKS);
            let turn = elastic(720.0, 0.0, got.age, GROWTH_TICKS);
            let at = got.from.lerp(rests, ease_out(got.age / FLIGHT_TICKS));

            (scale, turn, at)
        };

        if !got.landed && got.age >= GROWTH_TICKS {
            got.landed = true;
            got.flash = FLASH_TICKS;
            got.age = 0.0;
            gui.play(ui::ITEM_GET);
            gui.play(ui::ITEM_GET_ECHO);
        }

        if got.leaving {
            got.alpha -= FADE * ticks;
            got.text_alpha = (got.text_alpha - TEXT_FADE * ticks).max(0.0);
        } else {
            got.alpha = (got.alpha + FADE * ticks).min(1.0);

            if got.age >= TEXT_AFTER {
                got.text_alpha = (got.text_alpha + TEXT_FADE * ticks).min(1.0);
            }
        }

        let controls = input::menu();

        if got.landed
            && !got.leaving
            && got.age >= HOLD_TICKS
            && (controls.pressed(action::INTERACT)
                || controls.pressed(action::MENU)
                || is_mouse_button_pressed(MouseButton::Left))
        {
            got.leaving = true;
        }

        let alpha = got.alpha.max(0.0);

        gui.rect(lui::screen(), faded(BLACK, alpha / 2.0));

        if got.landed {
            let spin = (get_time() as f32 * TICKS_PER_SECOND).to_radians();

            gui.sprite_ext(
                SKILL_GLOW_SPRITE,
                0,
                at - vec2(4.0, 34.0),
                Vec2::splat(scale / 2.0),
                spin,
                faded(WHITE, alpha / 1.25),
            );
            gui.sprite(GLOW_SPRITE, 0, at, scale / 2.0, faded(WHITE, alpha / 2.0));
        }

        if let Some(sprite) = gui.icon(got.item) {
            gui.sprite_ext(
                &sprite,
                0,
                at - vec2(0.0, 16.0 + got.text_alpha * 32.0),
                Vec2::splat(scale),
                -turn.to_radians(),
                faded(WHITE, alpha),
            );
        }

        let mut text = strings.item(got.item);

        if got.damage > 1.0 {
            text.push_str(&format!(
                "\n\n{} {}",
                got.damage,
                strings.get("uiAttackDamage")
            ));
        }

        text.push('\n');
        text.push('\n');
        text.push_str(strings.item_description(got.item).trim_start_matches('\n'));

        let lines = text.lines().count() as f32;

        // The original's text hangs below the picture, from its first line.
        gui.text(
            Face::Plain,
            &text,
            at + vec2(
                0.0,
                72.0 + got.text_alpha * 72.0 + lines * 12.0 * scale / 6.0,
            ),
            scale / 6.0,
            Align::Centre,
            faded(CHALK, got.text_alpha),
        );

        if got.flash > 0.0 {
            gui.rect(lui::screen(), faded(WHITE, 0.9 * got.flash / FLASH_TICKS));
        }

        if got.alpha <= 0.0 {
            self.waiting.pop_front();
        }
    }
}
