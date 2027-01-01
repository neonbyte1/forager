//! The window: the main menu, and the game behind it.

use std::path::PathBuf;
use std::thread;

use anyhow::{Result, anyhow};
use forager_assets::Assets;
use forager_net::Reach;
use forager_save::config::{Secret, option};
use forager_server::{SlotInfo, slots};
use macroquad::prelude::*;

pub use crate::launch::{Request, SlotChoice};

use crate::clipboard::Clipboard;
use crate::game::Left;
use crate::gui::Gui;
use crate::input::Input;
use crate::launch::launch;
use crate::menu::{Action, Menu, Mode};
use crate::menu_view::MenuView;
use crate::settings::Settings;
use crate::strings::Strings;
use forager_sim::Leniency;

mod boon_panel;
mod camera;
mod clipboard;
mod combat;
mod craft_panel;
mod effects;
mod font;
mod game;
mod ground;
mod gui;
mod held;
mod hotbar;
mod hud;
mod icons;
mod input;
mod interact;
mod launch;
mod living;
mod lui;
mod machines;
mod marks;
mod menu;
mod menu_view;
mod player_menu;
mod scenery;
mod session;
mod settings;
mod sights;
mod socket_panel;
mod sprite;
mod status;
mod strings;

const WINDOW_TITLE: &str = "forager-rs";
const FAILURE_EXIT_CODE: i32 = 1;
const WINDOW_SIZE: (i32, i32) = (1280, 720);
const WAITING_SCALE: f32 = 3.0;

pub struct Config {
    pub assets: Assets,
    /// The `data.win` behind `assets`, which players compare.
    pub data: PathBuf,
    /// The original game's save folder, if there is one.
    pub saves: Option<PathBuf>,
    /// Where progress is kept.
    pub progress: PathBuf,
    pub reach: Reach,
    /// Starts this right away, without the menu, and ends with it.
    pub request: Option<Request>,
}

/// What lasts from screen to screen: the options, and what follows from them.
struct Shell {
    settings: Settings,
    strings: Strings,
    input: Input,
    clipboard: Clipboard,
    /// The language the texts are in, and whether the window fills the screen.
    language: String,
    fullscreen: bool,
}

impl Shell {
    /// The start of a frame: reads the devices and puts the options into effect.
    /// `owner` is the local player whose screen is open, and `pointer` whether
    /// that screen is one a pad moves a cursor over.
    fn frame(&mut self, players: usize, owner: usize, pointer: bool) {
        let plugged = self
            .input
            .poll(&self.settings, players, owner, pointer, get_frame_time());

        // `WorldControl`'s system event: a pad that turns up is taken, and the
        // keyboard once the last is gone.
        if plugged.found && !self.settings.controller() {
            self.settings.config.set_number(option::INPUT, 1.0);
        } else if plugged.lost && self.input.pads() == 0 {
            self.settings.config.set_number(option::INPUT, 0.0);
        }

        let fullscreen = self.settings.flag(option::FULLSCREEN);

        if fullscreen != self.fullscreen {
            self.fullscreen = fullscreen;
            set_fullscreen(fullscreen);
        }

        hud::set_bouncing(self.settings.flag(option::BOUNCE));
        self.strings.abbreviates = self.settings.secrets.on(Secret::NumberAbbreviations);
    }

    /// Puts the texts and the font into the language of the options.
    fn speak(&mut self, gui: &mut Gui<'_>) -> Result<()> {
        if self.language != self.settings.language() {
            self.language = self.settings.language().to_owned();
            self.strings = Strings::load(gui.assets, &self.language)?;
        }

        gui.speak(&self.language)
    }
}

/// Opens the window and runs until the player quits.
pub fn run(config: Config) {
    // Read before the window, which the vertical sync is chosen for.
    let settings = Settings::load(&config.progress, config.saves.as_deref());
    // macroquad's entry point cannot return a value, so failures are reported here.
    let window = Conf {
        window_title: WINDOW_TITLE.to_owned(),
        window_width: WINDOW_SIZE.0,
        window_height: WINDOW_SIZE.1,
        fullscreen: settings.flag(option::FULLSCREEN),
        platform: macroquad::miniquad::conf::Platform {
            swap_interval: Some(i32::from(settings.flag(option::VSYNC))),
            ..Default::default()
        },
        ..Conf::default()
    };

    macroquad::Window::from_config(window, async move {
        if let Err(error) = app(config, settings).await {
            eprintln!("Error: {error:#}");
            std::process::exit(FAILURE_EXIT_CODE);
        }
    });
}

async fn app(config: Config, settings: Settings) -> Result<()> {
    let Config {
        mut assets,
        data,
        saves,
        progress,
        reach,
        mut request,
    } = config;
    let direct = request.is_some();
    let view = MenuView::load(&mut assets)?;
    let language = settings.language().to_owned();
    let mut shell = Shell {
        strings: Strings::load(&assets, &language)?,
        input: Input::new(),
        clipboard: Clipboard::new(),
        language,
        fullscreen: settings.flag(option::FULLSCREEN),
        settings,
    };
    let mut menu = Menu::default();

    // Closing the window must not skip saving.
    prevent_quit();

    loop {
        let wanted = match request.take() {
            Some(wanted) => wanted,
            None if direct => return Ok(()),
            None => {
                let available = saves
                    .as_deref()
                    .map_or_else(Vec::new, |saves| slots(Some(saves), &progress));

                match choose(&view, &mut menu, &mut shell.clipboard, &available).await {
                    Some(wanted) => wanted,
                    None => return Ok(()),
                }
            }
        };
        let again = wanted.clone();
        let path = data.clone();
        let loading = thread::spawn(move || {
            let session = launch(wanted, &path, reach, &assets);

            (session, assets)
        });

        while !loading.is_finished() {
            view.draw_background();
            view.font().draw(
                "Loading...",
                vec2(screen_width(), screen_height()) * 0.5,
                WAITING_SCALE,
                WHITE,
            );
            next_frame().await;
        }

        let (session, returned) = loading.join().map_err(|_| anyhow!("loading crashed"))?;

        assets = returned;

        let outcome = match session {
            Ok(mut session) => {
                session.set_leniency(Leniency {
                    animals: shell.settings.secrets.on(Secret::InvulnerableAnimals),
                    bridges: shell.settings.secrets.on(Secret::InvulnerableBridges),
                });

                game::run(&mut assets, &mut shell, session).await
            }
            Err(error) => Err(error),
        };

        shell.settings.keep();

        match outcome {
            Ok(Left::Quit) => return Ok(()),
            Ok(Left::ToMenu) => {}
            Ok(Left::Reload) => request = Some(again),
            Err(error) if direct => return Err(error),
            Err(error) => {
                eprintln!("Error: {error:#}");
                menu.message = Some(format!("{error:#}"));
            }
        }
    }
}

/// Shows the menu until something is to be played, or `None` to quit.
async fn choose(
    view: &MenuView,
    menu: &mut Menu,
    clipboard: &mut Clipboard,
    available: &[SlotInfo],
) -> Option<Request> {
    let mut selected = 0;

    loop {
        if is_quit_requested() {
            return None;
        }

        let action = view.frame(menu, available, &mut selected);

        next_frame().await;

        match action {
            Action::Stay => {}
            Action::Quit => return None,
            Action::Paste => menu.paste(&clipboard.text()),
            Action::Connect(code) => return Some(Request::Join(code)),
            Action::Start { mode, slot } => {
                if let Some(slot) = available.get(slot) {
                    let choice = SlotChoice {
                        source: slot.source.clone(),
                        save_to: Some(slot.progress.clone()),
                    };

                    return Some(match mode {
                        Mode::Solo => Request::Solo(choice),
                        Mode::Host => Request::Host(choice),
                        Mode::SameScreen => Request::SameScreen(choice),
                    });
                }
            }
        }
    }
}
