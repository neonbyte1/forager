//! `rmHumbleLogo` and `rmHopFrogLogo`, the screens the game starts with.

use anyhow::{Context, Result};
use macroquad::prelude::*;

use crate::audio::{Cue, Mode, Pitch};
use crate::gui::{self, Face, Gui};
use crate::hud::elastic;
use crate::sprite::texture;
use crate::{Shell, hear};

const TICKS_PER_SECOND: f32 = 60.0;
const HUMBLE_SPRITE: &str = "sprHumbleLogo";
const HUMBLE_FRAMES_PER_TICK: f32 = 0.5;
const FROG_SPRITE: &str = "sprHopfrogLogo";
/// `alarm[0]` and `alarm[1]`: the slow rise of the picture, and when it all fades.
const RISE: f32 = 90.0;
const LEAVES: f32 = 120.0;
const SLOW_ALPHA: f32 = 0.01;
const ALPHA: f32 = 0.1;
/// The black over the screen: it starts whole, thins by this a tick and comes back
/// by the other, faster once skipped, until it is past whole.
const THINS: f32 = 0.05;
const THICKENS: f32 = 0.02;
const SKIPPED: f32 = 0.125;
const GONE: f32 = 1.5;
const FROG_SCALE: (f32, f32) = (3.0, 3.5);
const FROG_TURN: f32 = 15.0;
const ELASTIC_TICKS: f32 = 60.0;
const MOST_ELASTIC: f32 = 100.0;
/// Where the frog, its maker's name and the greeting stand from the middle.
const FROG_ASIDE: f32 = 150.0;
const NAME_BELOW: f32 = 100.0;
const GREETING_ABOVE: f32 = 40.0;
const MAKER: &str = "HopFrog";
/// The colour of the background layer of `rmHopFrogLogo`; `rmHumbleLogo`'s is white.
const FROG_SKY: Color = Color::from_rgba(143, 192, 255, 255);
const HUMBLE_SOUND: Cue = Cue {
    sounds: &[197],
    pitch: Pitch::Kept,
    mode: Mode::Play,
};
const FROG_SOUND: Cue = Cue {
    sounds: &[185],
    pitch: Pitch::Kept,
    mode: Mode::Play,
};
const CHOSEN_SOUND: Cue = Cue {
    sounds: &[173],
    pitch: Pitch::Kept,
    mode: Mode::Play,
};

/// What both screens keep: the ticks they are up, and their fades.
struct Screen {
    age: f32,
    alpha: f32,
    black: f32,
    skipped: bool,
}

impl Screen {
    const fn new() -> Self {
        Self {
            age: 0.0,
            alpha: 0.0,
            black: 1.0,
            skipped: false,
        }
    }

    /// `true` once the screen is to be left.
    fn step(&mut self, ticks: f32, skip: bool) -> bool {
        let step = if self.age < RISE { SLOW_ALPHA } else { ALPHA };

        self.age += ticks;
        self.alpha = (self.alpha + step * ticks).min(1.0);

        if self.age < LEAVES && !self.skipped {
            self.black -= THINS * ticks;
        } else {
            let hurry = if self.skipped { SKIPPED } else { 0.0 };

            self.black += (THICKENS + hurry) * ticks;
        }

        self.skipped |= skip;

        self.black >= GONE
    }

    fn cover(&self) {
        let alpha = self.black.clamp(0.0, 1.0);

        draw_rectangle(
            0.0,
            0.0,
            screen_width(),
            screen_height(),
            Color::new(0.0, 0.0, 0.0, alpha),
        );
    }
}

/// Whether the player wants past the screen, which only one who has saved options
/// before may.
fn wants_past(shell: &Shell) -> bool {
    shell.settings.saved_before
        && (is_key_pressed(KeyCode::Escape)
            || is_mouse_button_pressed(MouseButton::Left)
            || is_mouse_button_pressed(MouseButton::Right)
            || shell.input.raw_pad().confirm)
}

/// Shows both logos. `false` if the window was closed meanwhile.
pub async fn show(gui: &mut Gui<'_>, shell: &mut Shell) -> Result<bool> {
    Ok(humble(gui, shell).await? && frog(gui, shell).await)
}

async fn humble(gui: &mut Gui<'_>, shell: &mut Shell) -> Result<bool> {
    let mut screen = Screen::new();
    let mut shown: Option<(usize, Texture2D)> = None;

    gui.play(HUMBLE_SOUND);

    loop {
        if is_quit_requested() {
            return Ok(false);
        }

        shell.frame(1, 0, false);

        if screen.step(get_frame_time() * TICKS_PER_SECOND, wants_past(shell)) {
            shell.audio.stop_sound(HUMBLE_SOUND.sounds[0]);

            return Ok(true);
        }

        let number = (screen.age * HUMBLE_FRAMES_PER_TICK) as usize;

        if shown.as_ref().is_none_or(|&(held, _)| held != number) {
            let image = gui
                .assets
                .frame(HUMBLE_SPRITE, number)
                .context("the opening logo cannot be read")?;

            shown = Some((number, texture(&image)));
        }

        clear_background(WHITE);

        if let Some((_, picture)) = &shown {
            let size = picture.size() * gui::unit();

            draw_texture_ex(
                picture,
                (screen_width() - size.x) * 0.5,
                (screen_height() - size.y) * 0.5,
                Color::new(1.0, 1.0, 1.0, screen.alpha),
                DrawTextureParams {
                    dest_size: Some(size),
                    ..Default::default()
                },
            );
        }

        screen.cover();
        hear(gui, shell);
        next_frame().await;
    }
}

async fn frog(gui: &mut Gui<'_>, shell: &mut Shell) -> bool {
    let greeting = gui.assets.logo_greeting().unwrap_or_default();
    let mut screen = Screen::new();
    let mut sounded = false;
    let mut grown = 0.0;

    loop {
        if is_quit_requested() {
            return false;
        }

        shell.frame(1, 0, false);

        let ticks = get_frame_time() * TICKS_PER_SECOND;

        if screen.step(ticks, wants_past(shell)) {
            return true;
        }

        let (mut scale, mut turn) = (FROG_SCALE.0, 0.0);

        if screen.age >= RISE {
            if !std::mem::replace(&mut sounded, true) && !screen.skipped {
                gui.play(FROG_SOUND);
                gui.play(CHOSEN_SOUND);
            }

            grown = (grown + ticks).min(MOST_ELASTIC);
            scale = elastic(FROG_SCALE.0, FROG_SCALE.1, grown, ELASTIC_TICKS);
            turn = elastic(FROG_TURN, 0.0, grown, ELASTIC_TICKS);
        }

        // GameMaker turns against the clock.
        let turn = -turn.to_radians();
        let middle = gui::size() * 0.5;
        let white = Color::new(1.0, 1.0, 1.0, screen.alpha);
        let frog = middle - vec2(FROG_ASIDE, 0.0);

        clear_background(FROG_SKY);
        gui.sprite_ext(FROG_SPRITE, 0, frog, Vec2::splat(scale), turn, white);
        gui.turned_text(
            Face::Outlined,
            MAKER,
            frog + vec2(0.0, NAME_BELOW),
            scale,
            turn,
            white,
        );
        gui.turned_text(
            Face::Outlined,
            &greeting,
            middle + vec2(FROG_ASIDE, -GREETING_ABOVE),
            scale / 2.0,
            0.0,
            white,
        );
        screen.cover();
        hear(gui, shell);
        next_frame().await;
    }
}
