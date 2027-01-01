//! `uiPinnedRecipe`: what a pinned recipe or building takes, kept on the screen.

use forager_sim::registry;
use forager_sim::{Pin, World};
use macroquad::prelude::*;

use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::CHALK;
use crate::lui::DIM;
use crate::strings::Strings;

const SIZE: f32 = 350.0;
const TOP: f32 = 40.0;
const SHADE: f32 = 0.3;
const COST_TOP: f32 = 100.0;
const COST_STEP: f32 = 45.0;

pub fn draw(gui: &mut Gui<'_>, strings: &Strings, world: &World) {
    let Some(pin) = world.pin() else {
        return;
    };
    let (name, costs, most): (String, Vec<(&str, u32)>, u32) = match pin {
        Pin::Item(number) => {
            let Some(item) = registry::item_number(number) else {
                return;
            };

            (
                strings.item(item.key),
                world.cost(item).collect(),
                world.max_craftable(item),
            )
        }
        Pin::Structure(number) => {
            let costs: Vec<(&str, u32)> = world
                .structure_cost(number)
                .into_iter()
                .filter_map(|(item, count)| Some((registry::item_number(item)?.key, count)))
                .collect();
            let most = costs
                .iter()
                .map(|&(item, count)| world.stock(item) / count.max(1))
                .min()
                .unwrap_or(0);

            (strings.structure(number), costs, most)
        }
    };
    let height = COST_TOP + COST_STEP * costs.len() as f32 + 50.0;
    let area = Rect::new(gui::size().x - SIZE, TOP, SIZE, height);
    let middle = area.center().x;

    gui.rect(area, faded(BLACK, SHADE));
    gui.fitted(
        Face::Menu,
        &name,
        vec2(middle, area.y + 22.0),
        1.5,
        SIZE * 0.9,
        CHALK,
    );

    if let Pin::Item(number) = pin
        && let Some(item) = registry::item_number(number)
    {
        gui.item(item.key, vec2(middle, area.y + 70.0), 3.0, WHITE);
    }

    for (row, &(material, needed)) in costs.iter().enumerate() {
        let y = area.y + COST_TOP + 20.0 + COST_STEP * row as f32;
        let held = world.stock(material);
        let tint = if needed > held { DIM } else { CHALK };

        gui.item(material, vec2(area.x + 34.0, y), 2.0, WHITE);
        gui.text(
            Face::Menu,
            &strings.item(material),
            vec2(area.x + 80.0, y),
            1.0,
            Align::Left,
            CHALK,
        );
        gui.text(
            Face::Menu,
            &format!(
                "{}/{}",
                strings.number(held.into()),
                strings.number(needed.into())
            ),
            vec2(area.right() - 20.0, y),
            1.0,
            Align::Right,
            tint,
        );
    }

    gui.text(
        Face::Menu,
        &format!(
            "{}: {}",
            strings.get("uiCanCraft"),
            strings.number(most.into())
        ),
        vec2(middle, area.bottom() - 22.0),
        1.0,
        Align::Centre,
        CHALK,
    );
}
