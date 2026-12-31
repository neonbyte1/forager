//! The window: reads input, hands it to the server and draws what the server says.

use forager_assets::Assets;

mod sandbox;

const WINDOW_TITLE: &str = "forager-rs";
const FAILURE_EXIT_CODE: i32 = 1;

/// Opens the window and runs until the player quits.
pub fn play(assets: Assets) {
    // macroquad's entry point cannot return a value, so failures are reported here.
    macroquad::Window::new(WINDOW_TITLE, async move {
        if let Err(error) = sandbox::run(assets).await {
            eprintln!("Error: {error:#}");
            std::process::exit(FAILURE_EXIT_CODE);
        }
    });
}
