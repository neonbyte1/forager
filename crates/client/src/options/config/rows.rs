//! The rows of the options and what their arrows do (`HandleArrow`).

use forager_save::config::{Config, option};

use crate::strings::LANGUAGES;

/// The rows after the options: rebinding, and leaving the game.
pub const REMAP_ROW: usize = option::COUNT;
pub const EXIT_ROW: usize = option::COUNT + 1;

const TOAST_ORDER: [&str; 3] = ["yes", "new only", "no"];
const RANGE_ORDER: [&str; 3] = ["yes", "build only", "no"];
const GLYPH_ORDER: [&str; 3] = ["xbox", "switch", "ps4"];
const VOLUME_STEP: f64 = 0.1;
const ZOOM_STEP: f64 = 25.0;
const ZOOM_MOST: f64 = 100.0;
/// The input option goes through these; all but the first are a controller.
const INPUTS: f64 = 5.0;

/// `from` moved by one place in `order`, going round.
fn turned<'a>(order: &[&'a str], from: &str, on: bool) -> &'a str {
    let count = order.len();
    let place = order.iter().position(|&held| held == from).unwrap_or(0);

    order[(place + if on { 1 } else { count - 1 }) % count]
}

/// Presses the right arrow of a row, or the left.
pub fn press(config: &mut Config, row: usize, right: bool) {
    let way = if right { 1.0 } else { -1.0 };

    match row {
        option::LANGUAGE => {
            let next = turned(&LANGUAGES, config.text(row), right);

            config.set_text(row, next);
        }
        option::SOUND | option::MUSIC => {
            // Tenths are kept whole, so that ten presses end where they started.
            let volume = ((config.number(row) + way * VOLUME_STEP) * 100.0).round() / 100.0;

            config.set_number(row, volume.clamp(0.0, 1.0));
        }
        option::ZOOM => {
            let zoom = config.number(row) + way * ZOOM_STEP;

            config.set_number(row, zoom.clamp(0.0, ZOOM_MOST));
        }
        option::INPUT => {
            config.set_number(row, (config.number(row) + way).rem_euclid(INPUTS));
        }
        option::TOAST => {
            // The original's right arrow goes the other way round this list.
            let next = turned(&TOAST_ORDER, config.text(row), !right);

            config.set_text(row, next);
        }
        option::RANGES => {
            let next = turned(&RANGE_ORDER, config.text(row), !right);

            config.set_text(row, next);
        }
        option::GLYPHS => {
            let next = turned(&GLYPH_ORDER, config.text(row), right);

            config.set_text(row, next);
        }
        _ if row < option::COUNT => {
            config.set_number(row, if config.flag(row) { 0.0 } else { 1.0 });
        }
        _ => {}
    }
}

/// Which rows there are: the input needs a controller to choose, vibration one in
/// use, and only a running game can be left.
pub fn shown(row: usize, pads: usize, controller: bool, in_game: bool) -> bool {
    match row {
        option::INPUT => pads > 0,
        option::VIBRATION => controller,
        EXIT_ROW => in_game,
        _ => true,
    }
}

/// The row a step up or down leads to from `row`. The language cannot be changed
/// in a game.
pub fn step(row: usize, down: bool, pads: usize, controller: bool, in_game: bool) -> usize {
    let first = usize::from(in_game);
    let last = if in_game { EXIT_ROW } else { REMAP_ROW };
    let mut next = row;

    loop {
        next = if down {
            if next >= last { first } else { next + 1 }
        } else if next <= first {
            last
        } else {
            next - 1
        };

        if shown(next, pads, controller, in_game) {
            return next;
        }
    }
}

#[cfg(test)]
mod tests;
