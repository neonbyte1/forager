//! The hotbar at the bottom of the screen, laid out as Forager 4.1.9's `uiToolbar`.

use forager_sim::{Vec2, World};
use macroquad::prelude::*;

use crate::gui::{self, Align, Face, Gui, faded};
use crate::strings::{Strings, number_of};

/// The node's scale and the side of a place before it.
const SCALE: f32 = 3.0;
const CELL: f32 = 24.0;
const SELECTION_SPRITE: &str = "sprCursor2x2";
const SELECTION_SCALE: f32 = 0.6 * SCALE;
const SELECTION_OFFSET: f32 = 3.0;
const SELECTION_FRAMES_PER_SECOND: f64 = 18.0;
const COUNT_SCALE: f32 = 0.33 * SCALE;
const BACKPLATE_ALPHA: f32 = 0.5;
/// The second local player's cursor, which the original does not have.
const SECOND_TINT: Color = SKYBLUE;

fn centre(place: usize, count: usize) -> Vec2 {
    let size = gui::size();
    let across = (place as f32 - (count as f32 - 1.0) * 0.5) * CELL * SCALE;

    vec2(size.x * 0.5 + across, size.y - CELL * SCALE * 0.5)
}

/// The place under the mouse.
pub fn pointed(world: &World, at: Vec2) -> Option<u8> {
    let count = world.hotbar(at).count();
    let side = CELL * SCALE;

    (0..count)
        .find(|&place| {
            let middle = centre(place, count);

            gui::hovering(Rect::new(
                middle.x - side * 0.5,
                middle.y - side * 0.5,
                side,
                side,
            ))
        })
        .and_then(|place| u8::try_from(place).ok())
}

/// `selected` holds the place in each local player's hand.
pub fn draw(gui: &mut Gui<'_>, strings: &Strings, world: &World, at: Vec2, selected: &[u8]) {
    let items: Vec<&str> = world.hotbar(at).collect();
    let count = items.len();

    if count == 0 {
        return;
    }

    let size = gui::size();
    let width = count as f32 * CELL * SCALE;

    gui.rect(
        Rect::new(
            (size.x - width) * 0.5,
            size.y - CELL * SCALE,
            width,
            CELL * SCALE,
        ),
        faded(BLACK, BACKPLATE_ALPHA),
    );

    let frame = (get_time() * SELECTION_FRAMES_PER_SECOND) as usize;

    for (place, item) in items.iter().enumerate() {
        let middle = centre(place, count);

        gui.item(item, middle, SCALE, WHITE);

        for (index, _) in selected
            .iter()
            .enumerate()
            .filter(|&(_, &held)| usize::from(held).min(count - 1) == place)
        {
            let tint = if index == 0 { WHITE } else { SECOND_TINT };

            gui.sprite(
                SELECTION_SPRITE,
                frame,
                middle + vec2(SELECTION_OFFSET, SELECTION_OFFSET),
                SELECTION_SCALE,
                tint,
            );
        }

        if let Some(amount) = number_of(world, item) {
            let half = gui
                .icon(item)
                .map_or(CELL * 0.5, |name| gui.measure(&name).0.x * 0.5)
                * SCALE;
            let tint = if amount == 0 { RED } else { WHITE };

            gui.text(
                Face::Menu,
                &format!("x{}", strings.number(amount.into())),
                middle + vec2(half, 0.0),
                COUNT_SCALE,
                Align::Right,
                tint,
            );
        }
    }
}
