//! `objText`: the box over whoever talks, and `HopFrog`'s three answers.

use forager_protocol::MenuAction;
use forager_sim::{HOP_FROG, Line, Speech, World};
use macroquad::prelude::*;

use crate::audio::ui;
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::{elastic, wave};
use crate::input::{self, action};
use crate::lui;
use crate::strings::Strings;

const TICKS_PER_SECOND: f32 = 60.0;
const FADE: f32 = 0.1;
/// Characters typed a tick.
const TYPING: f32 = 0.65;
const BLIP_TICKS: f32 = 4.0;
/// Ticks between the press and the next line.
const PAUSE: f32 = 60.0;
const SCALE: f32 = 0.35;
const LINE_HEIGHT: f32 = 24.0;
/// The one line that is no words, and stays its own time.
const SCRIBBLE: &str = "¨_-¨--_-¨-_ ";
const SCRIBBLE_TICKS: f32 = 20.0 * TICKS_PER_SECOND;
const SCRIBBLE_SCALE: f32 = 0.25;
const FLASH_TICKS: f32 = 15.0;
const ANSWERS: usize = 3;
const ANSWER_STEP: f32 = 450.0;
const ANSWER_HALF: Vec2 = vec2(150.0, 56.25);
const GROWTH: f32 = 75.0;

struct Question {
    round: u8,
    chosen: usize,
    /// Ticks since it was confirmed.
    confirmed: Option<f32>,
}

pub struct Bubble {
    speech: Speech,
    line: usize,
    typed: f32,
    alpha: f32,
    /// Ticks on this line.
    age: f32,
    blip: f32,
    /// Ticks left before the next line, once pressed.
    pause: f32,
    closing: bool,
    question: Option<Question>,
}

impl Bubble {
    pub fn new(speech: Speech) -> Self {
        let question = speech.question.map(|round| Question {
            round,
            chosen: 1,
            confirmed: None,
        });

        Self {
            speech,
            line: 0,
            typed: 0.0,
            alpha: 0.0,
            age: 0.0,
            blip: 0.0,
            pause: 0.0,
            closing: false,
            question,
        }
    }

    pub const fn speaker(&self) -> Option<u32> {
        self.speech.speaker
    }

    pub fn holds(&self) -> bool {
        self.speech.is_conversation() || self.question.is_some()
    }

    pub const fn asks(&self) -> bool {
        self.question.is_some()
    }

    pub fn of_frog(&self, world: &World) -> bool {
        self.speech.speaker.is_some_and(|speaker| {
            world
                .map()
                .objects()
                .iter()
                .any(|object| object.id == speaker && object.name == HOP_FROG)
        })
    }

    fn words<'a>(&'a self, strings: &'a Strings) -> &'a str {
        match self.speech.lines.get(self.line) {
            Some(Line::Key(key)) => strings.get(key),
            Some(Line::Text(text)) => text,
            None => "",
        }
    }

    /// Draws it over `over` and takes this frame's presses. Says what the world is
    /// to be told, and whether it is still open.
    pub fn frame(
        &mut self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        player: usize,
        over: Vec2,
        zoom: f32,
        elapsed: f32,
    ) -> (Option<MenuAction>, bool) {
        let ticks = elapsed * TICKS_PER_SECOND;
        let controls = input::player(player);
        let pressed =
            controls.pressed(action::INTERACT) || player == 0 && !controls.pad && gui::clicked();
        let words = self.words(strings).to_owned();
        let length = words.chars().count() as f32;
        let mut told = None;

        self.age += ticks;

        if self.closing {
            self.alpha -= FADE * ticks;

            if self.alpha <= 0.0 {
                let heard = self
                    .speech
                    .speaker
                    .filter(|_| self.question.is_none())
                    .map(MenuAction::Heard);
                let answered = self.question.as_ref().and_then(|question| {
                    Some(MenuAction::Answer {
                        speaker: self.speech.speaker?,
                        choice: question.chosen as u8,
                    })
                });

                return (heard.or(answered), false);
            }
        } else if self.pause > 0.0 {
            self.alpha = (self.alpha - FADE * ticks).max(0.0);
            self.pause -= ticks;

            if self.pause <= 0.0 {
                self.line += 1;
                self.typed = 0.0;
                self.age = 0.0;
            }
        } else {
            self.alpha = (self.alpha + FADE * ticks).min(1.0);

            if self.typed < length {
                self.typed += TYPING * ticks;
                self.blip -= ticks;

                if self.blip <= 0.0 {
                    self.blip = BLIP_TICKS;
                    gui.play(ui::TYPING);
                }
            } else if self.speech.is_conversation() && self.question.is_none() && pressed {
                if self.line + 1 < self.speech.lines.len() {
                    self.pause = PAUSE;
                } else {
                    self.closing = true;
                }
            }

            let stay = if words == SCRIBBLE {
                SCRIBBLE_TICKS
            } else {
                TICKS_PER_SECOND * length / 5.0
            };

            if !self.holds() && self.age >= stay {
                self.closing = true;
            }
        }

        if self.pause <= 0.0 {
            let shown: String = words.chars().take(self.typed as usize).collect();
            let done = self.speech.is_conversation()
                && self.question.is_none()
                && self.typed >= length
                && !self.closing;

            bubble(gui, &words, &shown, over, zoom, self.alpha, done);
        }

        if self.question.is_some() {
            told = self.answers(gui, strings, player, ticks);
        }

        (told, true)
    }

    /// The three buttons of a trivia question.
    fn answers(
        &mut self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        player: usize,
        ticks: f32,
    ) -> Option<MenuAction> {
        let size = gui::size();
        let age = self.age;
        let (closing, alpha) = (self.closing, self.alpha);
        let question = self.question.as_mut()?;
        let controls = input::player(player);
        let pop = elastic(0.5, 1.0, age, TICKS_PER_SECOND);
        let mut confirm = controls.pressed(action::INTERACT);
        let mut moved = false;

        if question.confirmed.is_none() && !closing {
            for (direction, step) in [(action::LEFT, ANSWERS - 1), (action::RIGHT, 1)] {
                if controls.stepped(direction) {
                    question.chosen = (question.chosen + step) % ANSWERS;
                    moved = true;
                }
            }
        }

        for choice in 0..ANSWERS {
            let centre = vec2(
                size.x * 0.5 + ANSWER_STEP * (choice as f32 - 1.0),
                size.y - 180.0 * pop,
            );
            let chosen = question.chosen == choice;
            let grown = if chosen {
                0.25 * wave(0.0, 1.0, 1.0, get_time())
            } else {
                0.0
            };
            let half = ANSWER_HALF + Vec2::splat(grown * GROWTH * 0.5);
            let area = Rect::new(
                centre.x - half.x,
                centre.y - half.y,
                half.x * 2.0,
                half.y * 2.0,
            );

            gui.nine(lui::BOX_SPRITE, 4, area, faded(WHITE, alpha));

            if chosen && let Some(since) = question.confirmed {
                gui.rect(area, faded(RED, (1.0 - since / FLASH_TICKS).max(0.0)));
            }

            let key = format!(
                "triviaAnswer{}",
                usize::from(question.round) * ANSWERS + choice
            );

            gui.fitted(
                Face::Plain,
                strings.get(&key),
                centre,
                pop + grown,
                area.w * 0.9,
                faded(WHITE, alpha),
            );

            if question.confirmed.is_none() && !controls.pad && gui::hovering(area) {
                if !chosen {
                    question.chosen = choice;
                    moved = true;
                } else if gui::clicked() {
                    confirm = true;
                }
            }
        }

        if moved {
            gui.play(ui::DIALOGUE);
        }

        match &mut question.confirmed {
            Some(since) => {
                *since += ticks;

                if *since >= FLASH_TICKS {
                    self.closing = true;
                }
            }
            None if confirm && !closing && alpha >= 1.0 => {
                question.confirmed = Some(0.0);
                gui.play(ui::TRIVIA_ANSWER);
            }
            None => {}
        }

        None
    }
}

/// The black box with its pointer, and the words typed so far.
fn bubble(
    gui: &mut Gui<'_>,
    words: &str,
    shown: &str,
    over: Vec2,
    zoom: f32,
    alpha: f32,
    prompt: bool,
) {
    let widest = gui.width(Face::Plain, words, 1.0);
    let lines = words.lines().count().max(1) as f32;
    let (half_width, half_height) = (widest / 5.0, lines * LINE_HEIGHT / 3.0);
    let bob = wave(0.0, 1.0, 1.0, get_time());
    // The box hangs higher the more it says.
    let centre = over - vec2(0.0, (lines * LINE_HEIGHT / 1.5).clamp(0.0, 32.0) - bob) * zoom;
    let area = Rect::new(
        centre.x - (half_width + 4.0) * zoom,
        centre.y - half_height * zoom,
        (half_width * 2.0 + 4.0) * zoom,
        half_height * 2.0 * zoom,
    );
    let shade = faded(BLACK, alpha / 1.75);

    gui.round_rect(area, shade);

    let unit = gui::unit();
    let tip = vec2(centre.x, area.bottom());

    draw_triangle(
        (tip - vec2(4.0 * zoom, 0.0)) * unit,
        (tip + vec2(4.0 * zoom, 0.0)) * unit,
        (tip + vec2(0.0, 4.0 * zoom)) * unit,
        shade,
    );

    let scale = if words == SCRIBBLE {
        SCRIBBLE_SCALE
    } else {
        SCALE
    } * zoom;
    let step = LINE_HEIGHT * scale;
    let top = centre.y - (lines - 1.0) * step * 0.5;

    for (row, line) in shown.lines().enumerate() {
        gui.text(
            Face::Plain,
            line,
            vec2(centre.x, top + row as f32 * step),
            scale,
            Align::Centre,
            faded(WHITE, alpha),
        );
    }

    if prompt {
        let (sprite, frame) = input::prompt(action::INTERACT);

        gui.sprite(
            sprite,
            frame,
            vec2(area.right(), area.bottom()),
            0.15 * zoom,
            faded(WHITE, alpha),
        );
    }
}
