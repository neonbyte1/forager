//! The signs on the lands that can be bought (`objPurchaseLand`), drawn into the
//! world while the land tab is open.

use forager_sim::{Area, LAND_TILES, LandOffer, TILE, World};
use macroquad::prelude::*;

use super::Order;
use crate::audio::ui;
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::{CHALK, wave};
use crate::placement::Lens;
use crate::strings::{Strings, thousands};

const SIGN_SPRITE: &str = "sprPurchaseLand";
const HALF: f32 = 80.0;
const ALPHA: f32 = 0.5;
const GOOD: [Color; 2] = [
    Color::from_rgba(131, 224, 76, 255),
    Color::from_rgba(220, 255, 112, 255),
];
const BAD: Color = Color::from_rgba(255, 0, 0, 255);

/// Draws the signs and buys the clicked one. `standing` is where everybody is,
/// whom no land may be laid out over. Returns the sign pointed at, in world pixels.
pub fn signs(
    gui: &mut Gui<'_>,
    strings: &Strings,
    world: &World,
    standing: &[Vec2],
    lens: Lens,
    orders: &mut Vec<Order>,
) -> Option<Vec2> {
    let side = LAND_TILES as f32 * TILE;
    let now = get_time();
    let pointer = lens.in_world(gui::mouse());
    let mut pointed = None;

    for offer in world.land_offers() {
        let LandOffer {
            column,
            row,
            price,
            affordable,
            ..
        } = offer;
        let middle = (vec2(column as f32, row as f32) + 0.5) * side;
        let land = Area {
            min: middle - side * 0.5,
            max: middle + side * 0.5,
        };
        let free = !standing.iter().any(|&player| land.contains(player));
        let colour = if free && affordable {
            let mix = wave(0.0, 1.0, 1.1, now);
            let [from, to] = GOOD;

            Color::new(
                from.r + (to.r - from.r) * mix,
                from.g + (to.g - from.g) * mix,
                from.b + (to.b - from.b) * mix,
                1.0,
            )
        } else {
            BAD
        };
        let zoom = lens.zoom();
        let corner = lens.on_screen(middle - HALF);

        gui.round_rect(
            Rect::new(corner.x, corner.y, HALF * 2.0 * zoom, HALF * 2.0 * zoom),
            faded(colour, ALPHA),
        );

        // Where a controller can go.
        let on_screen = Rect::new(corner.x, corner.y, HALF * 2.0 * zoom, HALF * 2.0 * zoom);
        let reached = gui::hovering(on_screen) && gui::pointer().is_some();

        if !reached
            && !Rect::new(middle.x - HALF, middle.y - HALF, HALF * 2.0, HALF * 2.0)
                .contains(pointer)
        {
            continue;
        }

        pointed = Some(middle);

        let pulse = 1.5 * wave(1.0, 1.1, 1.0, now);

        gui.sprite(
            SIGN_SPRITE,
            0,
            lens.on_screen(middle + vec2(4.0, -36.0)),
            pulse * zoom,
            faded(BLACK, 0.25),
        );
        gui.sprite(
            SIGN_SPRITE,
            0,
            lens.on_screen(middle - vec2(0.0, 40.0)),
            pulse * zoom,
            colour,
        );
        gui.text(
            Face::Plain,
            &format!(
                "{} {}C",
                strings.get("uiBuyLandFor"),
                thousands(price.into())
            ),
            lens.on_screen(middle + vec2(16.0, 32.0)),
            zoom,
            Align::Centre,
            CHALK,
        );

        let chosen = gui::clicked() || is_key_pressed(KeyCode::E) && gui::pointer().is_none();

        if chosen && free && !affordable {
            gui.play(ui::CANCEL);
        }

        if chosen
            && free
            && affordable
            && let (Ok(column), Ok(row)) = (u8::try_from(column), u8::try_from(row))
        {
            orders.push(Order::BuyLand { column, row });
        }
    }

    pointed
}
