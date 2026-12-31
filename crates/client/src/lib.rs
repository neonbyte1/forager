//! The window: reads input, hands it to the server and draws what the server says.

use forager_assets::Assets;
use forager_server::Slot;

mod sandbox;
mod scenery;
mod sprite;

const WINDOW_TITLE: &str = "forager-rs";
const FAILURE_EXIT_CODE: i32 = 1;

/// Opens the window and runs until the player quits. Without a slot the players
/// walk on open ground.
pub fn play(assets: Assets, slot: Option<Slot>) {
    // macroquad's entry point cannot return a value, so failures are reported here.
    macroquad::Window::new(WINDOW_TITLE, async move {
        if let Err(error) = sandbox::run(assets, slot).await {
            eprintln!("Error: {error:#}");
            std::process::exit(FAILURE_EXIT_CODE);
        }
    });
}
