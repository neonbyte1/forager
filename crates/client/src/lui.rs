//! The window as the original's menus measure it.

use macroquad::prelude::*;

use crate::gui;

/// The whole window.
pub fn screen() -> Rect {
    let size = gui::size();

    Rect::new(0.0, 0.0, size.x, size.y)
}
