//! The parts the original builds its menus from (`luiNode`): boxes placed by a
//! side of their parent, buttons and text.

use macroquad::prelude::*;

use crate::audio::{Cue, ui};
use crate::gui::{self, Face, Gui};

pub const BOX_SPRITE: &str = "sprTextBox";
const DISABLED_SPRITE: &str = "sprTextBoxDisabled";
/// The grey of what cannot be used.
pub const DIM: Color = Color::from_rgba(170, 170, 171, 255);
/// A button's text takes this share of it at most.
const TEXT_SHARE: f32 = 0.9;
/// Which side of the parent a node hangs from, as a share of the way across it.
pub const START: f32 = 0.0;
pub const MIDDLE: f32 = 0.5;
pub const END: f32 = 1.0;

/// A node of `size`: its own `side` on the parent's same side, moved by `offset`.
pub fn place(parent: Rect, side: Vec2, offset: Vec2, size: Vec2) -> Rect {
    let corner = parent.point() + (parent.size() - size) * side + offset;

    Rect::new(corner.x, corner.y, size.x, size.y)
}

/// The whole window.
pub fn screen() -> Rect {
    let size = gui::size();

    Rect::new(0.0, 0.0, size.x, size.y)
}

/// A button; says whether it was clicked.
pub fn button(
    gui: &mut Gui<'_>,
    area: Rect,
    label: &str,
    colour: usize,
    scale: f32,
    enabled: bool,
) -> bool {
    button_with(
        gui,
        area,
        label,
        colour,
        scale,
        enabled,
        (ui::HOVER, Some(ui::SELECT)),
    )
}

/// As [`button`], with its own sounds for the pointer reaching it and for the click.
pub fn button_with(
    gui: &mut Gui<'_>,
    area: Rect,
    label: &str,
    colour: usize,
    scale: f32,
    enabled: bool,
    (hover, click): (Cue, Option<Cue>),
) -> bool {
    let (sprite, tint) = if enabled {
        (BOX_SPRITE, WHITE)
    } else {
        (DISABLED_SPRITE, DIM)
    };

    gui.nine(sprite, colour, area, tint);
    gui.fitted(
        Face::Menu,
        label,
        area.center(),
        scale,
        area.w * TEXT_SHARE,
        tint,
    );

    let pointed = enabled && gui.point_at(area, hover);
    let clicked = pointed && gui::clicked();

    if let Some(cue) = click.filter(|_| clicked) {
        gui.play(cue);
    }

    clicked
}
