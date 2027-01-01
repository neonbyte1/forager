//! The screens of markets (`objMarketInventory`), vaults (`objStorageInventory`),
//! slot machines (`objSlots`), spirit orbs (`objSpiritOrbAllocation`) and the fuel
//! of nuclear machines that make nothing.

use forager_protocol::MenuAction;
use forager_sim::{Orb, World};
use macroquad::prelude::*;

use crate::audio::ui;
use crate::craft_panel;
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::CHALK;
use crate::lui;
use crate::player_menu::Order;
use crate::strings::Strings;

const SKILL_GLOW: &str = "sprSkillGlow";
const SHADE: f32 = 0.5;
const REEL_SHADE: f32 = 0.8;
const HALF_CELL: f32 = 48.0;
const ORB_STEP: f32 = 200.0;
const ORB_SHIFT: f32 = 175.0;
const ORB_SCALE: f32 = 4.5;
const ORB_PICTURES: [&str; 4] = [
    "sprHeartContainer",
    "sprStaminaVessel",
    "sprSword1",
    "sprXPSpiritOrb",
];

/// A screen over the game.
pub enum Screen {
    /// Forced: an orb that is used has to be spent.
    Orb,
    Fuel(u32),
}

pub struct Panel {
    pub screen: Screen,
    /// Which local player uses it.
    pub player: usize,
}

fn around(centre: Vec2) -> Rect {
    Rect::new(
        centre.x - HALF_CELL,
        centre.y - HALF_CELL,
        HALF_CELL * 2.0,
        HALF_CELL * 2.0,
    )
}

impl Panel {
    /// Draws the screen and takes its input. `false` once it should close.
    pub fn frame(
        &mut self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        orders: &mut Vec<Order>,
    ) -> bool {
        match &mut self.screen {
            Screen::Orb => orb_screen(gui, strings, world, orders),
            Screen::Fuel(station) => {
                let Some(cells) = world
                    .map()
                    .objects()
                    .iter()
                    .find(|object| object.id == *station)
                    .map(|object| object.upkeep.fuel_cells)
                else {
                    return false;
                };

                gui.rect(lui::screen(), faded(BLACK, SHADE));
                craft_panel::fuel(gui, strings, world, *station, cells, orders);

                true
            }
        }
    }
}

fn orb_screen(
    gui: &mut Gui<'_>,
    strings: &Strings,
    world: &World,
    orders: &mut Vec<Order>,
) -> bool {
    let size = gui::size();
    let offers: Vec<(u8, Orb)> = (0_u8..)
        .zip(Orb::ALL)
        .filter(|&(_, orb)| world.orb_offers(orb))
        .collect();

    gui.rect(
        Rect::new(0.0, size.y * 0.5 - 300.0, size.x, 600.0),
        faded(BLACK, REEL_SHADE),
    );
    gui.text(
        Face::Menu,
        strings.get("uiChooseBoon"),
        vec2(size.x * 0.5, 125.0),
        1.0,
        Align::Centre,
        CHALK,
    );

    let mut open = true;

    for (column, &(number, _)) in offers.iter().enumerate() {
        let across = ORB_STEP * column as f32 - offers.len() as f32 / 2.0 * ORB_SHIFT;
        let at = size * 0.5 + vec2(across, -48.0);
        let hover = gui.point_at(around(at), ui::HOVER);
        let scale = if hover { ORB_SCALE * 1.2 } else { ORB_SCALE };
        let turn = (get_time() as f32 * 0.75).to_radians() * 60.0;

        gui.sprite_ext(SKILL_GLOW, 0, at, Vec2::ONE, turn, WHITE);
        gui.sprite(ORB_PICTURES[usize::from(number)], 0, at, scale, WHITE);
        gui.text(
            Face::Menu,
            strings.get(&format!("statDesc{number}")),
            at + vec2(0.0, 120.0),
            1.0,
            Align::Centre,
            CHALK,
        );

        if hover && gui::clicked() {
            orders.push(Order::Menu(MenuAction::SpendOrb(number)));
            open = false;
        }
    }

    open && !offers.is_empty()
}
