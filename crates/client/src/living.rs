//! What farms and machines show over the world: fishing lines, catches, banked
//! coins, a falling atomic bomb and where a seed would go.

use forager_sim::{BANK, IVec2, SEED_REACH, TILE, World, cell, plant_of, registry};
use macroquad::prelude::*;

use crate::font::Font;
use crate::icons::Icons;
use crate::scenery::Scenery;

const FISH_TRAP: &str = "objFishTrap";
const LINE: Color = Color::from_rgba(230, 230, 230, 200);
const FLOAT: Color = Color::from_rgba(220, 60, 60, 255);
const FLOAT_SIZE: f32 = 3.0;
const ATOMIC_BOMB: u16 = 316;
const COIN: &str = "Forager.coin";
const TEXT_SCALE: f32 = 2.0;
const GHOST: f32 = 0.5;
const REFUSED: Color = Color::from_rgba(255, 60, 60, 128);

/// Lines, catches, coins and the bomb, drawn over everything that stands.
pub fn draw(
    world: &World,
    icons: &mut Icons,
    assets: &mut forager_assets::Assets,
    font: &Font,
    view: Rect,
    scale: f32,
) {
    for bobber in &world.scene().bobbers {
        let from = (bobber.origin - view.point()) * scale;
        let float = bobber.position() - view.point();
        let to = float * scale;

        draw_line(from.x, from.y, to.x, to.y, scale * 0.5, LINE);
        draw_circle(to.x, to.y, FLOAT_SIZE * scale, FLOAT);

        if let Some(item) = bobber.catch.and_then(registry::item_number) {
            let above = float - vec2(0.0, TILE);

            icons.draw(assets, item.key, above, scale);
        }
    }

    for object in world.map().objects() {
        let above = object.position - vec2(0.0, TILE) - view.point();

        match object.name.as_str() {
            FISH_TRAP => {
                if let Some(item) = object.upkeep.catch.and_then(registry::item_number) {
                    icons.draw(assets, item.key, above, scale);
                }
            }
            BANK if object.upkeep.stored > 0 => {
                icons.draw(assets, COIN, above, scale);
                font.draw(
                    &format!("x{}", object.upkeep.stored),
                    (above + vec2(TILE, 0.0)) * scale,
                    TEXT_SCALE,
                    WHITE,
                );
            }
            _ => {}
        }
    }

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
