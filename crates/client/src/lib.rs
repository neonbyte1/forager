//! The window: reads input, hands it to the session and draws what it says.

use anyhow::Result;
use forager_assets::Assets;

pub use crate::session::Game;

use crate::session::Session;

mod hud;
mod sandbox;
mod scenery;
mod session;
mod sprite;

const WINDOW_TITLE: &str = "forager-rs";
const FAILURE_EXIT_CODE: i32 = 1;

/// Starts the session, opens the window and runs until the player quits.
pub fn play(assets: Assets, game: Game) -> Result<()> {
    let session = Session::start(game, &assets)?;

    // macroquad's entry point cannot return a value, so failures are reported here.
    macroquad::Window::new(WINDOW_TITLE, async move {
        if let Err(error) = sandbox::run(assets, session).await {
            eprintln!("Error: {error:#}");
            std::process::exit(FAILURE_EXIT_CODE);
        }
    });

    Ok(())
}
