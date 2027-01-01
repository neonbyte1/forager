//! The window: the main menu, and the game behind it.

use std::path::PathBuf;
use std::thread;

use anyhow::{Result, anyhow};
use forager_assets::Assets;
use forager_net::Reach;
use forager_server::{SlotInfo, slots};
use macroquad::prelude::*;

pub use crate::launch::{Request, SlotChoice};

use crate::clipboard::Clipboard;
use crate::game::Left;
use crate::launch::launch;
use crate::menu::{Action, Menu, Mode};
use crate::menu_view::MenuView;

mod boon_panel;
mod clipboard;
mod combat;
mod craft_panel;
mod effects;
mod font;
mod game;
mod held;
mod hud;
mod launch;
mod machines;
mod marks;
mod menu;
mod menu_view;
mod scenery;
mod session;
mod sights;
mod socket_panel;
mod sprite;
mod status;

const WINDOW_TITLE: &str = "forager-rs";
const FAILURE_EXIT_CODE: i32 = 1;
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

/// Opens the window and runs until the player quits.
pub fn run(config: Config) {
    // macroquad's entry point cannot return a value, so failures are reported here.
    macroquad::Window::new(WINDOW_TITLE, async move {
        if let Err(error) = app(config).await {
            eprintln!("Error: {error:#}");
            std::process::exit(FAILURE_EXIT_CODE);
        }
    });
}

async fn app(config: Config) -> Result<()> {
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
    let mut menu = Menu::default();
    let mut clipboard = Clipboard::new();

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

                match choose(&view, &mut menu, &mut clipboard, &available).await {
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
            Ok(session) => game::run(&mut assets, &mut clipboard, session).await,
            Err(error) => Err(error),
        };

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
