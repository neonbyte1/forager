//! The items tab (`uiInventory`): the grid of places, and what can be done with the
//! item chosen in it.

use forager_protocol::MenuAction;
use forager_sim::World;
use forager_sim::registry::{self, Item, ItemType};
use macroquad::prelude::*;

use super::Order;
use crate::audio::ui;
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::CHALK;
use crate::input::{self, action};
use crate::lui::{self, MIDDLE};
use crate::placement::Placement;
use crate::strings::Strings;

const SLOT_SPRITE: &str = "sprInventorySlot";
const SELECTION_SPRITE: &str = "sprInventorySlotSelection";
const ENERGY_SPRITE: &str = "sprStaminaVessel";
const HEART_SPRITE: &str = "sprHeartContainer";
const COLUMNS: usize = 8;
const CELL: f32 = 96.0;
const SCALE: f32 = 4.0;
const SHADE: f32 = 0.4;
/// Where the grid slides while the details are open, and how big they are.
const ASIDE: f32 = -250.0;
const DETAIL_AT: Vec2 = vec2(380.0, 50.0);
const DETAIL_SIZE: Vec2 = vec2(440.0, 560.0);
const BUTTON: Vec2 = vec2(160.0, 80.0);
const BUTTON_COLOUR: usize = 2;
const SLIDE_SECONDS: f32 = 0.2;
const ENERGY_SKILL: u16 = 45;
/// Items that never take a place of the hotbar by this button.
const NO_TOOLBAR: [u16; 4] = [53, 63, 109, 112];
/// Items whose use closes the menu, for what happens in the world.
const CLOSING: [u16; 17] = [
    63, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100, 101, 102, 192, 245,
];
const LANDFILL: u16 = 186;
const SWELL: f32 = 0.25;
const SWELL_PER_SECOND: f32 = 6.0;

#[derive(Default)]
pub struct Items {
    /// The item whose details are open.
    chosen: Option<String>,
    /// How far the grid has slid aside, from 0 to 1.
    slid: f32,
    /// The place an item is being dragged from, and where the press was.
    dragged: Option<(usize, Vec2)>,
    /// How much each place has swelled under the pointer, beyond its size.
    swell: Vec<f32>,
}

/// What putting the item down would build.
fn placeable(item: &Item) -> Option<u8> {
    item.structure
        .filter(|_| item.tile.is_none() && item.number != LANDFILL)
}

impl Items {
    /// Closes the details; `true` if they were open.
    pub fn back(&mut self) -> bool {
        self.chosen.take().is_some()
    }

    /// What eating the chosen item would give.
    pub fn energy(&self, world: &World) -> Option<f32> {
        let item = registry::item_of(self.chosen.as_deref()?)?;
        let mut energy = f32::from(item.energy);

        if energy <= 0.0 {
            return None;
        }

        if world.character().skills.contains(&ENERGY_SKILL) {
            energy += energy * 0.2;
        }

        Some(energy)
    }

    pub fn frame(
        &mut self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        elapsed: f32,
        orders: &mut Vec<Order>,
    ) {
        let screen = lui::screen();

        gui.rect(screen, faded(BLACK, SHADE));

        let slots = &world.inventory().slots;

        if let Some(chosen) = &self.chosen
            && !slots.iter().flatten().any(|(item, _)| item == chosen)
        {
            self.chosen = None;
        }

        let step = elapsed / SLIDE_SECONDS;
        let open = f32::from(u8::from(self.chosen.is_some()));

        self.slid += (open - self.slid).clamp(-step, step);
        self.grid(gui, strings, world, orders);

        if let Some(chosen) = self.chosen.clone() {
            self.details(gui, strings, world, &chosen, orders);
        }

        let sort = screen.center() + vec2(25.0, 260.0);

        // Left of the text, however long the language makes it.
        let half = gui.width(Face::Menu, strings.get("uiSort"), 1.2) * 0.5;

        gui.prompt(action::MISC, sort - vec2(half + 24.0, -2.0), 0.4, WHITE);
        gui.text(
            Face::Menu,
            strings.get("uiSort"),
            sort,
            1.2,
            Align::Centre,
            CHALK,
        );

        if input::menu().pressed(action::MISC) {
            orders.push(Order::Menu(MenuAction::Sort));
        }
    }

    fn grid(
        &mut self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        orders: &mut Vec<Order>,
    ) {
        let slots = &world.inventory().slots;
        let size = vec2(COLUMNS as f32, slots.len().div_ceil(COLUMNS) as f32) * CELL;
        let grid = lui::place(
            lui::screen(),
            vec2(MIDDLE, MIDDLE),
            vec2(ASIDE * self.slid, 0.0),
            size,
        );
        let frame = (get_time() * 30.0) as usize;
        // Half a size a step at sixty of them a second, as `luiNode` does.
        let step = get_frame_time() * SWELL_PER_SECOND;

        self.swell.resize(slots.len(), 0.0);

        let mouse = gui::mouse();
        let mut pointed = None;
        // With the details open a pad is among their buttons alone.
        let walled = input::menu().pad && self.chosen.is_some();

        for (place, slot) in slots.iter().enumerate() {
            let cell = vec2((place % COLUMNS) as f32, (place / COLUMNS) as f32);
            let corner = grid.point() + cell * CELL;
            let centre = corner + CELL * 0.5;
            let hover =
                !walled && gui.point_at(Rect::new(corner.x, corner.y, CELL, CELL), ui::HOVER);

            let target = if hover { SWELL } else { 0.0 };

            self.swell[place] += (target - self.swell[place]).clamp(-step, step);

            let size = 1.0 + self.swell[place];

            gui.sprite(SLOT_SPRITE, 0, centre, SCALE * size, WHITE);

            if hover {
                pointed = Some(place);
            }

            let dragged = self
                .dragged
                .is_some_and(|(from, at)| from == place && at.distance(mouse) > CELL * 0.25);

            if let Some((item, count)) = slot.as_ref().filter(|_| !dragged) {
                gui.item(item, centre + 2.0, SCALE * size, faded(BLACK, 1.0 / 3.0));
                gui.item(item, centre, SCALE * size, WHITE);

                let count = strings.number((*count).into());
                let width = gui.width(Face::Plain, &count, 1.0);

                gui.text(
                    Face::Plain,
                    &count,
                    centre + vec2(CELL / 3.0 - width / 3.0, CELL / 3.0),
                    size,
                    Align::Centre,
                    WHITE,
                );
            }

            let chosen = slot
                .as_ref()
                .is_some_and(|(item, _)| self.chosen.as_ref() == Some(item));

            if hover || chosen {
                gui.sprite(SELECTION_SPRITE, frame, centre, SCALE / 3.0, WHITE);
            }
        }

        if gui::clicked()
            && let Some(place) = pointed.filter(|&place| slots[place].is_some())
        {
            self.dragged = Some((place, mouse));
        }

        if let Some((from, at)) = self.dragged {
            let moved = at.distance(mouse) > CELL * 0.25;
            let held = slots.get(from).and_then(Option::as_ref);

            if gui::holding() {
                if moved && let Some((item, _)) = held {
                    gui.item(item, mouse, SCALE, faded(WHITE, 0.75));
                }

                return;
            }

            self.dragged = None;

            match pointed {
                Some(to) if to != from => {
                    if let (Ok(from), Ok(to)) = (u8::try_from(from), u8::try_from(to)) {
                        orders.push(Order::Menu(MenuAction::Swap(from, to)));
                    }
                }
                Some(_) => {
                    self.chosen = held.map(|(item, _)| item.clone());
                    gui.select();
                }
                None => {}
            }
        }
    }

    fn details(
        &mut self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        chosen: &str,
        orders: &mut Vec<Order>,
    ) {
        let Some(item) = registry::item_of(chosen) else {
            return;
        };
        let alpha = self.slid;
        let tint = faded(WHITE, alpha);
        let text = faded(CHALK, alpha);
        let area = lui::place(lui::screen(), vec2(MIDDLE, MIDDLE), DETAIL_AT, DETAIL_SIZE);
        let middle = area.center();

        gui.nine(lui::BOX_SPRITE, 5, area, tint);
        gui.fitted(
            Face::Menu,
            &strings.item(chosen),
            middle - vec2(0.0, 235.0),
            2.0,
            area.w * 0.9,
            text,
        );
        gui.item(chosen, vec2(middle.x, area.y + 90.0 + 54.0), 6.0, tint);

        let energy = f32::from(item.energy);
        let heal = item.heal;

        if energy > 0.0 || heal > 0 {
            for (sprite, x, offset, value, colour) in [
                (ENERGY_SPRITE, area.x + 115.0, 50.0, item.energy, GREEN),
                (HEART_SPRITE, area.right() - 150.0 - 54.0, 60.0, heal, RED),
            ] {
                let centre = vec2(x + 27.0, area.y + 200.0 + 27.0);

                gui.sprite(sprite, 0, centre, 3.0, tint);
                gui.text(
                    Face::Menu,
                    &value.to_string(),
                    vec2(x + offset, centre.y),
                    1.5,
                    Align::Left,
                    faded(colour, alpha),
                );
            }
        }

        let description = gui.wrap(
            Face::Menu,
            strings.item_description(chosen),
            1.0,
            area.w * 0.9,
        );

        gui.text(
            Face::Menu,
            &description,
            middle + vec2(0.0, 5.0),
            1.0,
            Align::Centre,
            text,
        );

        let button = |x: f32, y: f32| lui::place(area, vec2(MIDDLE, MIDDLE), vec2(x, y), BUTTON);
        let consumable = item.kind == ItemType::Consumable;
        let structure = placeable(item);

        // Use: eaten, drunk or read, or placed.
        if consumable {
            let usable = item.tile.is_none() && item.number != LANDFILL;

            if usable
                && lui::button(
                    gui,
                    button(-90.0, 130.0),
                    strings.get("uiUse"),
                    BUTTON_COLOUR,
                    1.2,
                    true,
                )
            {
                if let Some(number) = structure {
                    orders.push(Order::Place(Placement::of_item(number, chosen)));

                    return;
                }

                orders.push(Order::Menu(MenuAction::Use(chosen.to_owned())));

                if CLOSING.contains(&item.number) {
                    orders.push(Order::Close);
                }
            }

            if !NO_TOOLBAR.contains(&item.number) {
                let flagged = world.toolbar().items.iter().any(|held| held == chosen);
                let label = if flagged {
                    "uiToolbarRemove"
                } else {
                    "uiToolbarAdd"
                };

                if lui::button(
                    gui,
                    button(-90.0, 220.0),
                    strings.get(label),
                    BUTTON_COLOUR,
                    1.2,
                    true,
                ) {
                    orders.push(Order::Menu(MenuAction::Flag(chosen.to_owned(), !flagged)));
                }
            }
        }

        let sells = world.can_sell();
        let label = if sells {
            let value = world.sale_value(chosen).floor();
            let count = world.stock(chosen);
            let coins = (value * f64::from(count)).floor();

            format!("{}\n{coins}C", strings.get("uiSell"))
        } else {
            strings.get("uiDiscard").to_owned()
        };

        if lui::button(gui, button(90.0, 130.0), &label, BUTTON_COLOUR, 1.2, true) {
            let action = if sells {
                MenuAction::Sell(chosen.to_owned())
            } else {
                gui.play(ui::CANCEL);

                MenuAction::Discard(chosen.to_owned())
            };

            orders.push(Order::Menu(action));
        }

        if world.can_send_to_vault()
            && lui::button(
                gui,
                button(90.0, 220.0),
                strings.get("uiSendToVault"),
                BUTTON_COLOUR,
                1.2,
                true,
            )
        {
            orders.push(Order::Menu(MenuAction::SendToVault(chosen.to_owned())));
        }
    }
}
