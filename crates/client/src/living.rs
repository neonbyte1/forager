//! What farms and machines show over the world: fishing lines, catches, banked
//! coins, a falling atomic bomb and where a seed would go.

use forager_sim::{IVec2, SEED_REACH, TILE, World, cell, plant_of, registry};
use macroquad::prelude::*;

use crate::icons::Icons;
use crate::scenery::Scenery;

const ATOMIC_BOMB: u16 = 316;
const GHOST: f32 = 0.5;
const REFUSED: Color = Color::from_rgba(255, 60, 60, 128);

/// Lines, catches, coins and the bomb, drawn over everything that stands.
pub fn draw(
    world: &World,
    icons: &mut Icons,
    assets: &mut forager_assets::Assets,
    view: Rect,
    scale: f32,
) {
    if let Some((at, item)) = world.atomic_bomb().zip(registry::item_number(ATOMIC_BOMB)) {
        icons.draw(assets, item.key, at - view.point(), scale);
    }
}

/// The plant a held seed would grow into, on the tile pointed at.
pub fn draw_seed(
    world: &World,
    scenery: &Scenery,
    (from, aim): (Vec2, Vec2),
    held: &str,
    view: Rect,
    scale: f32,
) {
    let Some(plant) = plant_of(held) else {
        return;
    };
    let Some(prototype) = world.prototypes().find(|object| object.name == plant) else {
        return;
    };
    let at: IVec2 = cell(aim);

    if from.distance(aim) > SEED_REACH + TILE {
        return;
    }

    let tint = if world.can_plant(at) {
        Color::new(1.0, 1.0, 1.0, GHOST)
    } else {
        REFUSED
    };

    if let Some(animation) = scenery.animation(prototype) {
        let centre = (at.as_vec2() + 0.5) * TILE;

        animation.draw(2, centre - view.point(), scale, false, tint);
    }
}
