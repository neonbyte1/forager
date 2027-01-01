//! A crafting station's menu (`uiCrafting`): its recipes, the chosen one beside
//! them, and the fuel of a nuclear machine.

use forager_protocol::MenuAction;
use forager_sim::registry::ItemType;
use forager_sim::{NOTHING, Offer, Pin, Station, World};
use macroquad::prelude::*;

use crate::audio::ui;
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::CHALK;
use crate::input::{self, action};
use crate::lui::{self, DIM, END, MIDDLE, START};
use crate::player_menu::Order;
use crate::strings::Strings;

const ARROW_SPRITE: &str = "sprArrowSmall";
const HAMMER_SPRITE: &str = "sprCraftHammer";
const FUEL_SPRITE: &str = "sprFuelCell";
const UNKNOWN_SPRITE: &str = "sprUnknownItem";
const UNKNOWN_NAME: &str = "???????";
const SHADE: f32 = 0.2;
const WIDTH: f32 = 350.0;
const TOP: f32 = 80.0;
const ROW_STEP: f32 = 55.0;
const ROW: Vec2 = vec2(WIDTH * 0.9, 50.0);
const ASIDE: f32 = 175.0;
const SLIDE_SECONDS: f32 = 0.2;
const COST_STEP: f32 = 45.0;
const DETAIL_HEIGHT: f32 = 410.0;
const CRAFT: Vec2 = vec2(250.0, 50.0);
const SMALL: Vec2 = vec2(110.0, 50.0);
const FUEL_PANEL: Vec2 = vec2(300.0, 270.0);
const SCROLL_STEP: f32 = 40.0;
const FUEL_CELL: &str = "Forager.nuclearfuelcell";

pub struct Panel {
    pub station: u32,
    /// Which local player uses it.
    pub player: usize,
    kind: Station,
    chosen: Option<usize>,
    /// `None` crafts without end.
    amount: Option<u32>,
    slid: f32,
    scroll: f32,
}

impl Panel {
    pub const fn open(station: u32, kind: Station, player: usize) -> Self {
        Self {
            station,
            player,
            kind,
            chosen: None,
            amount: Some(1),
            slid: 0.0,
            scroll: 0.0,
        }
    }

    /// Draws the menu and takes its input. `false` once it should close.
    pub fn frame(
        &mut self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        elapsed: f32,
        orders: &mut Vec<Order>,
    ) -> bool {
        let Some(station) = world
            .map()
            .objects()
            .iter()
            .find(|object| object.id == self.station)
        else {
            return false;
        };
        let offers = world.offers(self.kind);

        gui.rect(lui::screen(), faded(BLACK, SHADE));

        let step = elapsed / SLIDE_SECONDS;
        let open = f32::from(u8::from(self.chosen.is_some()));

        self.slid += (open - self.slid).clamp(-step, step);

        let list = self.list(gui, strings, world, &offers);
        let working = station
            .job
            .as_ref()
            .is_some_and(|job| job.item != NOTHING && job.remaining > 0);
        let stop = Rect::new(300.0, 80.0, 150.0, 60.0);

        if working {
            let pressed = lui::button(gui, stop, strings.get("uiStopCrafting"), 0, 1.0, true)
                || input::menu().pressed(action::MISC);

            gui.prompt(action::MISC, stop.point() + stop.size(), 0.4, WHITE);

            if pressed {
                gui.play(ui::CANCEL);
                orders.push(Order::CancelCraft(self.station));
            }
        }

        if station.upkeep.nuclear && self.chosen.is_none() {
            fuel(
                gui,
                strings,
                world,
                self.station,
                station.upkeep.fuel_cells,
                orders,
            );
        }

        if list {
            self.amount = Some(1);
        }

        match self.chosen.and_then(|chosen| offers.get(chosen)) {
            Some(offer) => !self.detail(gui, strings, world, offer, orders),
            None => true,
        }
    }

    /// The recipes; `true` once one was clicked.
    fn list(
        &mut self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        offers: &[Offer],
    ) -> bool {
        let height = offers.len() as f32 * ROW_STEP + 5.0 * 2.0 + 50.0;
        let room = (TOP + height + 20.0 - gui::size().y).max(0.0);

        self.scroll = (self.scroll
            - mouse_wheel().1.signum() * SCROLL_STEP * f32::from(u8::from(mouse_wheel().1 != 0.0)))
        .clamp(0.0, room);

        // A controller's cursor is kept on the screen.
        if let Some(below) = gui::pointer().and_then(|held| held.focus).map(|focus| {
            let over = focus.bottom() - gui::size().y;

            if over > 0.0 { over } else { focus.y.min(0.0) }
        }) {
            let scroll = (self.scroll + below).clamp(0.0, room);

            gui::scrolled(scroll - self.scroll);
            self.scroll = scroll;
        }

        let area = lui::place(
            lui::screen(),
            vec2(MIDDLE, START),
            vec2(-ASIDE * self.slid, TOP - self.scroll),
            vec2(WIDTH, height),
        );
        let title = lui::place(
            area,
            vec2(MIDDLE, START),
            vec2(0.0, -40.0),
            vec2(300.0, 80.0),
        );

        gui.nine(lui::BOX_SPRITE, 0, area, WHITE);
        gui.nine(lui::BOX_SPRITE, 0, title, WHITE);

        let structure = self.kind.structure();

        if let Some(sprite) = crate::placement::sprite_of(gui, structure.object) {
            let (size, origin) = gui.measure(&sprite);
            let mut scale: f32 = 1.0;

            for side in [size.y, size.x] {
                if side * scale < 64.0 {
                    scale = 64.0 / side;
                }
            }

            for side in [size.y, size.x] {
                if side * scale > 84.0 {
                    scale = 84.0 / side;
                }
            }

            let centre = title.center() + vec2(-100.0, -5.0);

            gui.sprite(
                &sprite,
                0,
                centre + (origin - size * 0.5) * scale,
                scale,
                WHITE,
            );
        }

        gui.fitted(
            Face::Menu,
            &strings.structure(structure.number),
            title.center() + vec2(25.0, 5.0),
            1.5,
            title.w - 150.0,
            CHALK,
        );

        let mut picked = false;

        for (place, offer) in offers.iter().enumerate() {
            let row = lui::place(
                area,
                vec2(MIDDLE, START),
                vec2(0.0, 5.0 + ROW_STEP * place as f32 + 45.0),
                ROW,
            );
            let clicked = lui::button(gui, row, "", 0, 1.0, !offer.locked);
            let affordable = !offer.locked && world.max_craftable(offer.item) > 0;
            let tint = if affordable { CHALK } else { DIM };
            let icon = if offer.locked {
                Some(UNKNOWN_SPRITE.to_owned())
            } else {
                gui.icon(offer.item.key)
            };

            if let Some(icon) = icon {
                let (size, origin) = gui.measure(&icon);
                let at = vec2(row.x + 15.0, row.center().y - size.y);

                gui.sprite(
                    &icon,
                    0,
                    at + origin * 2.0,
                    2.0,
                    if affordable { WHITE } else { DIM },
                );
            }

            let name = if offer.locked {
                UNKNOWN_NAME.to_owned()
            } else {
                strings.item(offer.item.key)
            };

            gui.text(
                Face::Menu,
                &name,
                vec2(row.x + 60.0, row.center().y),
                1.2,
                Align::Left,
                tint,
            );

            if clicked {
                self.chosen = Some(place);
                picked = true;
            }
        }

        picked
    }

    /// The chosen recipe. `true` once it was ordered.
    fn detail(
        &mut self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        offer: &Offer,
        orders: &mut Vec<Order>,
    ) -> bool {
        let item = offer.item;
        let costs: Vec<(&str, u32)> = world.cost(item).collect();
        let area = lui::place(
            lui::screen(),
            vec2(MIDDLE, MIDDLE),
            vec2(ASIDE * self.slid, 0.0),
            vec2(WIDTH, DETAIL_HEIGHT + costs.len() as f32 * COST_STEP),
        );
        let middle = area.center().x;
        let centred = |gui: &mut Gui<'_>, text: &str, y: f32, scale: f32| {
            gui.fitted(
                Face::Menu,
                text,
                vec2(middle, area.y + y),
                scale,
                area.w * 0.9,
                CHALK,
            );
        };

        gui.nine(lui::BOX_SPRITE, 0, area, WHITE);
        centred(gui, &strings.item(item.key), 10.0 + 18.0, 1.5);
        centred(
            gui,
            &format!(
                "{} {}",
                strings.get("uiOwned"),
                strings.number(world.stock(item.key).into())
            ),
            45.0 + 12.0,
            1.0,
        );

        if let Some(icon) = gui.icon(item.key) {
            let (size, origin) = gui.measure(&icon);
            let corner = vec2(middle - size.x * 2.0, area.y + 55.0);

            gui.sprite(&icon, 0, corner + origin * 4.0, 4.0, WHITE);
        }

        let description = gui.wrap(
            Face::Menu,
            strings.item_description(item.key),
            1.0,
            area.w * 0.9,
        );
        let lines = description.lines().count() as f32;

        gui.text(
            Face::Menu,
            &description,
            vec2(middle, area.y + 130.0 + lines * 12.0),
            1.0,
            Align::Centre,
            CHALK,
        );

        let amount = self.amount.unwrap_or(1);

        for (row, &(material, each)) in costs.iter().enumerate() {
            let y = area.y + row as f32 * COST_STEP;
            let needed = each.saturating_mul(amount);
            let held = world.stock(material);

            if let Some(icon) = gui.icon(material) {
                let origin = gui.measure(&icon).1;

                gui.sprite(
                    &icon,
                    0,
                    vec2(area.x + 10.0, y + 210.0) + origin * 3.0,
                    3.0,
                    WHITE,
                );
            }

            gui.text(
                Face::Menu,
                &strings.item(material),
                vec2(area.x + 80.0, y + 225.0 + 12.0),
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
                vec2(area.right() - 20.0, y + 225.0 + 12.0),
                1.0,
                Align::Right,
                if needed > held { DIM } else { CHALK },
            );
        }

        let most = world.max_craftable(item);
        let craft = lui::place(area, vec2(MIDDLE, END), vec2(0.0, -135.0), CRAFT);
        let affordable = amount <= most && !offer.locked;
        let pressed = lui::button(gui, craft, "", 2, 1.0, affordable)
            || affordable && (is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space));
        let tint = if affordable { CHALK } else { DIM };

        gui.text(
            Face::Menu,
            strings.get("uiCraft"),
            craft.center(),
            1.5,
            Align::Centre,
            tint,
        );
        gui.sprite(
            HAMMER_SPRITE,
            0,
            vec2(craft.x + 20.0 + 16.0, craft.center().y),
            1.0,
            WHITE,
        );

        let count = self
            .amount
            .map_or_else(|| "inf".to_owned(), |amount| amount.to_string());

        gui.text(
            Face::Menu,
            &count,
            craft.center() + vec2(90.0, 0.0),
            1.2,
            Align::Centre,
            tint,
        );

        // Gear is made one at a time.
        if item.kind != ItemType::Gear {
            self.amounts(gui, strings, area, most);

            let pinned = Some(Pin::Item(item.number));
            let shown = pinned == world.pin();
            let button = lui::place(area, vec2(END, END), vec2(-55.0, -15.0), SMALL);
            let label = strings.get(if shown { "uiUnpin" } else { "uiPin" });

            if lui::button(gui, button, label, 3, 1.0, true) {
                orders.push(Order::Menu(MenuAction::Pin(
                    pinned.filter(|_| !shown).map(Into::into),
                )));
            }
        } else {
            self.amount = Some(1);
        }

        if pressed {
            orders.push(Order::Craft {
                station: self.station,
                item: item.key,
                amount: self.amount,
            });
        }

        pressed
    }

    /// The arrows, half, all and endless.
    fn amounts(&mut self, gui: &mut Gui<'_>, strings: &Strings, area: Rect, most: u32) {
        let pinnable = lui::place(area, vec2(END, END), vec2(-55.0, -15.0), SMALL);
        let craft = lui::place(area, vec2(MIDDLE, END), vec2(0.0, -135.0), CRAFT);

        route_amounts(area, craft, pinnable);

        // On the craft button a pad's sideways steps count up and down.
        let pad = input::menu();
        let on_craft = pad.pad && craft.contains(gui::mouse());
        let count = self.amount.unwrap_or(1);
        let arrow = |gui: &mut Gui<'_>, side: f32| {
            let centre = vec2(area.center().x + side * 150.0, area.bottom() - 130.0 - 32.0);

            gui.sprite_ext(ARROW_SPRITE, 0, centre, vec2(side * 2.0, 2.0), 0.0, WHITE);

            gui::hovering(Rect::new(centre.x - 32.0, centre.y - 32.0, 64.0, 64.0)) && gui::clicked()
        };

        if arrow(gui, -1.0)
            || is_key_pressed(KeyCode::Left)
            || is_key_pressed(KeyCode::A)
            || on_craft && pad.pressed(action::LEFT)
        {
            self.amount = Some(count.saturating_sub(1).max(1));
        }

        if arrow(gui, 1.0)
            || is_key_pressed(KeyCode::Right)
            || is_key_pressed(KeyCode::D)
            || on_craft && pad.pressed(action::RIGHT)
        {
            self.amount = Some((count + 1).min(most).max(1));
        }

        let small = |side: f32, y: f32| {
            let x = if side == START { 55.0 } else { -55.0 };

            lui::place(area, vec2(side, END), vec2(x, y), SMALL)
        };

        if lui::button(
            gui,
            small(START, -75.0),
            strings.get("uiSelectHalf"),
            3,
            1.0,
            true,
        ) || is_key_pressed(KeyCode::H)
        {
            self.amount = Some((most / 2).max(1));
        }

        if lui::button(
            gui,
            small(END, -75.0),
            strings.get("uiSelectMax"),
            3,
            1.0,
            true,
        ) || is_key_pressed(KeyCode::M)
        {
            self.amount = Some(most.max(1));
        }

        if lui::button(
            gui,
            small(START, -15.0),
            strings.get("uiSelectInfinite"),
            3,
            1.0,
            true,
        ) || is_key_pressed(KeyCode::I)
        {
            self.amount = None;
        }
    }
}

/// Where `uiCrafting` takes a pad's cursor from each of its buttons.
fn route_amounts(area: Rect, craft: Rect, pin: Rect) {
    let small = |side: f32, y: f32| {
        let x = if side == START { 55.0 } else { -55.0 };

        lui::place(area, vec2(side, END), vec2(x, y), SMALL)
    };
    let half = small(START, -75.0);
    let max = small(END, -75.0);
    let endless = small(START, -15.0);

    for (from, up, right, down, left) in [
        (craft, endless, craft, half, craft),
        (half, craft, max, endless, max),
        (max, craft, half, pin, half),
        (endless, half, pin, craft, pin),
        (pin, max, endless, craft, endless),
    ] {
        for (way, to) in [
            (-Vec2::Y, up),
            (Vec2::X, right),
            (Vec2::Y, down),
            (-Vec2::X, left),
        ] {
            gui::route(from, way, to);
        }
    }
}

/// The fuel stored in a nuclear machine, and moving it.
pub fn fuel(
    gui: &mut Gui<'_>,
    strings: &Strings,
    world: &World,
    station: u32,
    cells: u16,
    orders: &mut Vec<Order>,
) {
    let area = lui::place(
        lui::screen(),
        vec2(START, MIDDLE),
        vec2(125.0, 0.0),
        FUEL_PANEL,
    );

    gui.nine(lui::BOX_SPRITE, 0, area, WHITE);
    gui.text(
        Face::Menu,
        &format!("{}{cells}", strings.get("uiFuelStored")),
        vec2(area.center().x, area.y + 22.0),
        1.0,
        Align::Centre,
        CHALK,
    );
    gui.sprite(
        FUEL_SPRITE,
        0,
        vec2(area.center().x, area.y + 40.0 + 36.0),
        4.0,
        WHITE,
    );

    let carried = world.stock(FUEL_CELL);

    for (row, sign, colour) in [(30.0, 1_i16, 2), (90.0, -1, 1)] {
        for (column, amount) in [(-80.0, 1_i16), (0.0, 10), (80.0, 100)] {
            let button = lui::place(
                area,
                vec2(MIDDLE, MIDDLE),
                vec2(column, row),
                vec2(50.0, 50.0),
            );
            let enabled = if sign > 0 {
                carried >= amount.unsigned_abs().into()
            } else {
                cells >= amount.unsigned_abs()
            };
            let label = format!("{}{amount}", if sign > 0 { "+" } else { "-" });

            if lui::button(gui, button, &label, colour, 1.0, enabled) {
                orders.push(Order::Menu(MenuAction::Fuel {
                    station,
                    count: sign * amount,
                }));
            }
        }
    }
}
