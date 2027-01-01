//! `objRoadmap` and `objCommunityButtons`: the pages over the main menu.

use macroquad::prelude::*;

use super::{LABEL, ROOM, cursor};
use crate::audio::ui;
use crate::extras::open_page;
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::elastic;
use crate::input::{self, action};
use crate::lui;

const ROADMAP_SPRITE: &str = "sprRoadmap";
const BUTTONS_SPRITE: &str = "sprMainMenuCommunityButtons";
const TICKS_PER_SECOND: f32 = 60.0;
const FADE: f32 = 0.1;
const GROWING_TICKS: f32 = 60.0;
const DIM: f32 = 0.66;
/// Where the first community button stands in the menu's room, and the next below.
const FIRST: Vec2 = Vec2::new(160.0, 30.0);
const BELOW: f32 = 40.0;
/// Half a community button, in the room's pixels.
const HALF: Vec2 = Vec2::new(48.0, 15.0);
/// A button's text, with its shadow and highlight, and where its link leads.
const LINKS: [(&str, &str, [Color; 3]); 4] = [
    (
        "Discord",
        "https://discordapp.com/invite/HopFrog",
        [
            Color::from_rgba(73, 81, 153, 255),
            Color::from_rgba(133, 160, 255, 255),
            Color::from_rgba(80, 96, 153, 255),
        ],
    ),
    (
        "Twitter",
        "https://twitter.com/_HopFrog",
        [
            Color::from_rgba(62, 55, 92, 255),
            Color::from_rgba(178, 215, 255, 255),
            Color::from_rgba(73, 78, 146, 255),
        ],
    ),
    (
        "Instagram",
        "https://www.instagram.com/_hopfrog_/",
        [
            Color::from_rgba(104, 43, 130, 255),
            Color::from_rgba(255, 204, 220, 255),
            Color::from_rgba(191, 63, 179, 255),
        ],
    ),
    ("Email", "https://mailchi.mp/hopfrogsa.com/forager", LABEL),
];

/// How a page comes and goes.
#[derive(Default)]
struct Fade {
    alpha: f32,
    age: f32,
    closing: bool,
}

impl Fade {
    /// A frame of it, which closes on `B` or Esc; `false` once gone.
    fn frame(&mut self, gui: &mut Gui<'_>, elapsed: f32) -> bool {
        let ticks = elapsed * TICKS_PER_SECOND;

        self.age += ticks;

        if !self.closing && (input::menu().pressed(action::MENU) || is_key_pressed(KeyCode::Escape))
        {
            self.closing = true;
            gui.play(ui::CANCEL);
        }

        let way = if self.closing { -FADE } else { FADE };

        self.alpha = (self.alpha + way * ticks).clamp(0.0, 1.0);
        gui.rect(lui::screen(), faded(BLACK, DIM * self.alpha));

        !self.closing || self.alpha > 0.0
    }
}

#[derive(Default)]
pub struct Roadmap {
    fade: Fade,
}

impl Roadmap {
    pub fn frame(&mut self, gui: &mut Gui<'_>, elapsed: f32) -> bool {
        let open = self.fade.frame(gui, elapsed);
        let grown = elastic(0.0, 1.0, self.fade.age, GROWING_TICKS);

        gui.sprite(
            ROADMAP_SPRITE,
            0,
            gui::size() * 0.5,
            0.5 + grown * 0.5,
            faded(WHITE, self.fade.alpha),
        );

        open
    }
}

#[derive(Default)]
pub struct Community {
    fade: Fade,
    marked: usize,
}

impl Community {
    pub fn frame(&mut self, gui: &mut Gui<'_>, elapsed: f32) -> bool {
        let open = self.fade.frame(gui, elapsed);
        let controls = input::menu();
        let before = self.marked;

        if !self.fade.closing {
            if controls.stepped(action::DOWN) {
                self.marked = (self.marked + 1) % LINKS.len();
            }

            if controls.stepped(action::UP) {
                self.marked = (self.marked + LINKS.len() - 1) % LINKS.len();
            }
        }

        let size = gui::size();
        let left = (size.x - 1280.0) * 0.5;
        let grown = elastic(0.75, 1.0, self.fade.age, GROWING_TICKS);
        let tint = faded(WHITE, self.fade.alpha);
        let face = if gui.western() {
            Face::Outlined
        } else {
            Face::Menu
        };
        let mut clicked = None;

        for (number, (name, _, colours)) in LINKS.into_iter().enumerate() {
            let at = vec2(left, 0.0) + (FIRST + vec2(0.0, BELOW * number as f32)) * ROOM;
            let area = Rect::new(
                at.x - HALF.x * ROOM,
                at.y - HALF.y * ROOM,
                HALF.x * 2.0 * ROOM,
                HALF.y * 2.0 * ROOM,
            );

            gui.sprite(BUTTONS_SPRITE, number, at, grown * ROOM, tint);

            for (colour, down) in colours.into_iter().zip([-2.66, -1.33, -2.0]) {
                let text = at + vec2(10.0, down) * ROOM;
                let scale = grown / 1.5 * ROOM;
                let colour = faded(colour, self.fade.alpha);

                gui.text(face, name, text, scale, Align::Centre, colour);
            }

            if gui::hovering(area) && (gui::clicked() || mouse_delta_position() != Vec2::ZERO) {
                self.marked = number;
            }

            if gui::hovering(area) && gui::clicked() {
                clicked = Some(number);
            }

            if self.marked == number {
                cursor(gui, area);
            }
        }

        if self.marked != before {
            gui.play(ui::DIALOGUE);
        }

        let confirmed = (controls.pressed(action::INTERACT) || is_key_pressed(KeyCode::Enter))
            .then_some(self.marked);

        if !self.fade.closing
            && let Some(number) = clicked.or(confirmed)
        {
            gui.play(ui::CONFIRM);
            open_page(LINKS[number].1);
        }

        open
    }
}
