//! What the game's frame does for the story: people, fading things and the end of
//! a timed run.

use forager_sim::World;
use macroquad::prelude::*;

use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::CHALK;
use crate::input::{self, action};
use crate::lui;
use crate::strings::Strings;

/// `objLeaderboardDisplay`: the run of a timed mode is over. Without Steam there
/// is no list to show. `true` once left.
pub fn end_screen(gui: &mut Gui<'_>, strings: &Strings, world: &World) -> bool {
    let size = gui::size();
    let seconds = world.clock().run() / 60;

    gui.rect(lui::screen(), faded(BLACK, 0.75));

    for (text, down) in [
        (strings.get("uiFinished").to_owned(), 100.0),
        (
            format!(
                "{:02}:{:02}:{:02}",
                seconds / 3600,
                seconds / 60 % 60,
                seconds % 60
            ),
            180.0,
        ),
        (strings.get("uiExit").to_owned(), size.y - 60.0),
    ] {
        gui.text(
            Face::Menu,
            &text,
            vec2(size.x * 0.5, down),
            2.0,
            Align::Centre,
            CHALK,
        );
    }

    let controls = input::menu();

    controls.pressed(action::MENU) || is_key_pressed(KeyCode::Escape) || gui::clicked()
}
