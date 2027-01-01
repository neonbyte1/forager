//! `objCredits`: who made Forager, scrolling by.

use macroquad::prelude::*;

use crate::Shell;
use crate::audio::{music::track, ui};
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::{CHALK, elastic};
use crate::input::{self, action};
use crate::lui;

/// Screen units per pixel of the room, seen at a zoom of 1.5.
const VIEW: f32 = 1280.0 / (365.714_3 * 1.5);
const SPEED: f32 = 0.35;
const HURRY: f32 = 3.0;
const TICKS_PER_SECOND: f32 = 60.0;
const HALF_COLUMN: f32 = 225.0;
const LEFT: f32 = -80.0;
const RIGHT: f32 = 80.0;
const NAME_LINE: f32 = 25.0;
const GOLD_TEXT: Color = Color::from_rgba(0, 165, 255, 255);
const LOGO_SPRITE: &str = "sprForagerLogo";
const DANCE_SPRITE: &str = "sprHopFrogDance";
const GLOW_SPRITE: &str = "sprGlow";

/// The portraits: the author, the artists, audio, programming and community.
const HOPFROG: &str = "sprCreditsHopFrog";
const ARTISTS: [&str; 4] = [
    "sprCreditsRottana",
    "sprCreditsGaziter",
    "sprCreditsJonNielsen",
    "sprCredits7soul",
];
const AUDIO: [&str; 2] = ["sprCreditsHernan", "sprCreditsTopher"];
const CODERS: [&str; 2] = ["sprCreditsLazyEye", "sprCreditsNomm"];
const COMMUNITY: &str = "sprCreditsRyan";
/// Where the parts of the program's run of texts lie: a caption and a link for
/// each portrait, pairs of job and holder, the thanks, the moderators and the
/// members.
const PORTRAITS: usize = 10;
const JOBS: usize = 2 * PORTRAITS;
const HUMBLE: usize = JOBS + 2 * 22;
const LOCALIZATION: usize = HUMBLE + 2 * 4;
const THANKS: usize = LOCALIZATION + 19;
const MODERATORS: usize = THANKS + 13;
const MEMBERS: usize = MODERATORS + 21;

/// The texts of the credits, out of the player's program; without it only the
/// pictures show.
#[derive(Default)]
struct Texts {
    names: Vec<String>,
    headings: Vec<String>,
}

impl Texts {
    fn name(&self, place: usize) -> &str {
        self.names.get(place).map_or("", String::as_str)
    }

    fn heading(&self, place: usize) -> &str {
        self.headings.get(place).map_or("", String::as_str)
    }

    fn part(&self, from: usize, to: usize) -> impl Iterator<Item = &str> {
        (from..to).map(|place| self.name(place))
    }
}

#[derive(Default)]
pub struct Credits {
    /// Pixels of the room scrolled by.
    scrolled: f32,
    age: f32,
    dance: f32,
    started: bool,
    /// `global.v6dd`, read from the player's program; without it the thanks for
    /// their support are left out.
    supporters: Vec<String>,
    texts: Texts,
}

/// Draws what stands `down` pixels below the room's middle.
struct Page<'a, 'b> {
    gui: &'a mut Gui<'b>,
    scrolled: f32,
    down: f32,
}

impl Page<'_, '_> {
    fn at(&self, across: f32) -> Vec2 {
        let world = vec2(across, self.down - self.scrolled);

        world * VIEW + gui::size() * 0.5
    }

    /// Whether the line is anywhere near the screen.
    fn seen(&self) -> bool {
        let y = self.at(0.0).y;

        y > -200.0 && y < gui::size().y + 200.0
    }

    fn words(&mut self, across: f32, text: &str, scale: f32) {
        let at = self.at(across);

        if self.seen() {
            self.gui
                .text(Face::Plain, text, at, scale * VIEW, Align::Centre, CHALK);
        }
    }

    fn small(&mut self, across: f32, text: &str, scale: f32, color: Color) {
        let at = self.at(across);

        if self.seen() {
            self.gui
                .text(Face::Outlined, text, at, scale * VIEW, Align::Centre, color);
        }
    }

    fn face(&mut self, across: f32, (sprite, name): (&str, &str)) {
        let at = self.at(across);

        if !self.seen() {
            return;
        }

        self.gui.sprite(sprite, 0, at, VIEW, WHITE);
        self.gui.sprite_ext(
            GLOW_SPRITE,
            0,
            at + vec2(0.0, 35.0 * VIEW),
            vec2(0.5, 0.15) * VIEW,
            0.0,
            faded(BLACK, 0.35),
        );
        self.gui.text(
            Face::Plain,
            name,
            at + vec2(0.0, -30.0) * VIEW,
            0.5 * VIEW,
            Align::Centre,
            CHALK,
        );
    }

    fn pair(&mut self, faces: &[(&str, &str)]) {
        for (place, &who) in faces.iter().enumerate() {
            if place == 2 {
                self.down += 120.0;
            }

            self.face(if place % 2 == 0 { LEFT } else { RIGHT }, who);
        }
    }

    fn list<'n>(&mut self, names: impl IntoIterator<Item = &'n str>, line: f32, scale: f32) {
        for name in names {
            self.small(0.0, name, scale, CHALK);
            self.down += line;
        }
    }

    fn jobs<'n>(&mut self, jobs: impl IntoIterator<Item = (&'n str, &'n str)>) {
        for (job, who) in jobs {
            self.small(-100.0, job, 0.75, GOLD_TEXT);
            self.small(100.0, who, 0.75, CHALK);
            self.down += NAME_LINE;
        }
    }

    fn roll(&mut self, dance: usize, supporters: &[String], texts: &Texts) {
        let at = self.at(0.0);
        let face = |sprite: &'static str, place: usize| (sprite, texts.name(2 * place));
        let jobs = |from: usize, to: usize| {
            (from..to)
                .step_by(2)
                .map(|place| (texts.name(place), texts.name(place + 1)))
        };

        self.gui.sprite(LOGO_SPRITE, 0, at, 0.25 * VIEW, WHITE);
        self.down += 200.0;
        self.words(0.0, texts.heading(0), 1.0);
        self.down += 60.0;
        self.face(0.0, face(HOPFROG, 0));
        self.down += 100.0;
        self.words(0.0, texts.heading(1), 1.0);
        self.down += 60.0;
        self.pair(&std::array::from_fn::<_, 4, _>(|i| face(ARTISTS[i], 1 + i)));
        self.down += 150.0;
        self.words(0.0, texts.heading(2), 1.0);
        self.down += 60.0;
        self.pair(&std::array::from_fn::<_, 2, _>(|i| face(AUDIO[i], 5 + i)));
        self.down += 150.0;
        self.words(0.0, texts.heading(3), 1.0);
        self.down += 70.0;
        self.pair(&std::array::from_fn::<_, 2, _>(|i| face(CODERS[i], 7 + i)));
        self.down += 100.0;
        self.words(0.0, texts.heading(4), 1.0);
        self.down += 60.0;
        self.face(0.0, face(COMMUNITY, 9));
        self.down += 150.0;
        self.words(0.0, texts.heading(5), 1.0);
        self.down += 60.0;
        self.jobs(jobs(JOBS, HUMBLE));
        self.down += 150.0;
        self.words(0.0, texts.heading(6), 1.0);
        self.down += 60.0;
        self.jobs(jobs(HUMBLE, LOCALIZATION));
        self.down += 150.0;
        self.words(0.0, texts.heading(7), 1.0);
        self.down += 60.0;
        self.list(texts.part(LOCALIZATION, THANKS), 120.0, 0.75);
        self.down += 100.0;
        self.words(0.0, texts.heading(8), 1.0);
        self.down += 40.0;
        self.list(texts.part(THANKS, MODERATORS), NAME_LINE, 0.8);
        self.down += 100.0;
        self.words(0.0, texts.heading(9), 1.0);
        self.down += 40.0;
        self.list(texts.part(MODERATORS, MEMBERS), NAME_LINE, 0.8);
        self.down += 200.0;

        if !supporters.is_empty() {
            self.words(0.0, texts.heading(10), 1.0);
            self.down += 100.0;
            self.list(supporters.iter().map(String::as_str), NAME_LINE, 1.0);
            self.down += 200.0;
        }

        self.words(0.0, texts.heading(11), 1.0);
        self.down += 100.0;

        let at = self.at(0.0);

        self.gui.sprite(DANCE_SPRITE, dance, at, 2.0 * VIEW, WHITE);
    }
}

impl Credits {
    /// A frame of them; `false` once left.
    pub fn frame(&mut self, gui: &mut Gui<'_>, shell: &mut Shell, elapsed: f32) -> bool {
        let ticks = elapsed * TICKS_PER_SECOND;

        if !self.started {
            self.started = true;
            shell.audio.music(track::CREDITS);
            self.supporters = gui.assets.supporters().unwrap_or_default();
            self.texts = gui
                .assets
                .credit_texts()
                .map(|(names, headings)| Texts { names, headings })
                .unwrap_or_default();
        }

        let controls = input::menu();
        let hurried = if controls.pad {
            [action::ATTACK, action::INTERACT, action::MISC]
                .into_iter()
                .any(|action| controls.down(action))
        } else {
            is_mouse_button_down(MouseButton::Left) || is_mouse_button_down(MouseButton::Right)
        };

        self.scrolled += (SPEED + if hurried { HURRY } else { 0.0 }) * ticks;
        self.age += ticks;
        self.dance = (self.dance + 0.25 * ticks) % 10.0;

        let size = gui::size();
        let grown = elastic(0.0, 1.0, self.age, 120.0);

        gui.rect(lui::screen(), BLACK);
        gui.rect(
            Rect::new(
                size.x * 0.5 - HALF_COLUMN * grown * VIEW,
                0.0,
                HALF_COLUMN * 2.0 * grown * VIEW,
                size.y,
            ),
            faded(BLACK, 1.0 / 3.0),
        );

        let mut page = Page {
            gui,
            scrolled: self.scrolled,
            down: 0.0,
        };

        page.roll(self.dance as usize, &self.supporters, &self.texts);

        gui.rect(
            Rect::new(0.0, size.y - 48.0, size.x, 48.0),
            faded(BLACK, 0.5),
        );

        gui.prompt(
            action::MENU,
            vec2(size.x * 0.5 - 50.0, size.y - 22.0),
            0.5,
            WHITE,
        );
        gui.text(
            Face::Plain,
            shell.strings.get("uiExit"),
            vec2(size.x * 0.5 - 16.0, size.y - 16.0),
            1.0,
            Align::Left,
            CHALK,
        );

        if controls.pressed(action::MENU) {
            gui.play(ui::SELECT);

            return false;
        }

        true
    }
}
