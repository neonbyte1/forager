//! The build tab (`uiBuild`): four kinds of structure at the right edge, each
//! unfolding into its buildings, with what the one pointed at costs.

use forager_protocol::MenuAction;
use forager_sim::{BUILD_MENU, BuildOffer, Pin, World};
use macroquad::prelude::*;

use super::Order;
use crate::audio::ui;
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::CHALK;
use crate::input::{self, action};
use crate::lui::{self, DIM, END, START};
use crate::placement::{Placement, sprite_of};
use crate::strings::Strings;

const ICONS_SPRITE: &str = "sprBuildCategoryIcons";
const UNKNOWN_SPRITE: &str = "sprUnknownItem";
const UNKNOWN_NAME: &str = "???????";
/// The names of the four tabs.
const NAMES: [u8; 4] = [0, 10, 19, 25];
const CATEGORY: Vec2 = vec2(250.0, 80.0);
const CATEGORY_STEP: f32 = 90.0;
const ITEM: Vec2 = vec2(220.0, 50.0);
const ITEM_STEP: f32 = 55.0;
const DESCRIPTION_WIDTH: f32 = 350.0;
const COST_STEP: f32 = 45.0;
const UNFOLD_SECONDS: f32 = 10.0 / 60.0;

#[derive(Default)]
pub struct Build {
    open: Option<usize>,
    /// From folded to unfolded, 0 to 1.
    unfolded: f32,
}

impl Build {
    pub fn frame(
        &mut self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        elapsed: f32,
        orders: &mut Vec<Order>,
    ) {
        self.unfolded = (self.unfolded + elapsed / UNFOLD_SECONDS).min(1.0);

        let offers = world.build_menu();
        let screen = lui::screen();
        let mut top = 20.0;
        let mut pointed: Option<(&BuildOffer, Rect, usize)> = None;

        for (tab, numbers) in BUILD_MENU.iter().enumerate() {
            let area = lui::place(screen, vec2(END, START), vec2(-20.0, top), CATEGORY);
            let clicked =
                lui::button_with(gui, area, "", tab, 1.0, true, (ui::CATEGORY_HOVER, None));

            gui.sprite(
                ICONS_SPRITE,
                tab,
                vec2(area.x - 10.0 + 48.0, area.center().y - 3.0),
                2.0,
                WHITE,
            );

            let (x, align) = if tab == 0 {
                (area.right() - 30.0, Align::Right)
            } else {
                (area.center().x + 30.0, Align::Centre)
            };

            gui.text(
                Face::Menu,
                &strings.structure(NAMES[tab]),
                vec2(x, area.center().y),
                1.2,
                align,
                CHALK,
            );

            if clicked {
                if self.open.is_some() {
                    gui.play(ui::BUILD_CLOSE);
                }

                if self.open != Some(tab) {
                    gui.play(ui::BUILD_OPEN);
                }

                self.open = (self.open != Some(tab)).then_some(tab);
                self.unfolded = 0.0;
            }

            top += CATEGORY_STEP;

            if self.open != Some(tab) {
                continue;
            }

            let height = numbers.len() as f32 * ITEM_STEP + 5.0;

            for (place, &number) in numbers.iter().enumerate() {
                let Some(offer) = offers.iter().find(|offer| offer.structure.number == number)
                else {
                    continue;
                };
                let item = Rect::new(
                    area.center().x - ITEM.x * 0.5,
                    area.bottom() + 5.0 + place as f32 * ITEM_STEP,
                    ITEM.x,
                    ITEM.y,
                );

                if self.item(gui, strings, offer, item, tab) {
                    if offer.affordable {
                        gui.play(ui::CONFIRM);
                        orders.push(Order::Place(Placement::of_menu(number)));
                    } else {
                        gui.play(ui::CANCEL);
                    }
                }

                if gui::hovering(item) && !offer.locked {
                    pointed = Some((offer, item, tab));
                }
            }

            top += height * self.unfolded;
        }

        if let Some((offer, item, tab)) = pointed {
            let pin = Pin::Structure(offer.structure.number);
            let shown = world.pin() == Some(pin);

            describe(gui, strings, world, offer, item, tab);

            if input::menu().pressed(action::MISC) {
                gui.play(ui::CONFIRM);
                orders.push(Order::Menu(MenuAction::Pin((!shown).then(|| pin.into()))));
            }
        }
    }

    /// A building's button; says whether it was clicked.
    fn item(
        &self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        offer: &BuildOffer,
        area: Rect,
        colour: usize,
    ) -> bool {
        let clicked = lui::button_with(
            gui,
            area,
            "",
            colour,
            1.0,
            !offer.locked,
            (ui::BUILD_HOVER, None),
        );
        let tint = faded(if offer.locked { DIM } else { WHITE }, self.unfolded);
        let icon = if offer.locked {
            Some(UNKNOWN_SPRITE.to_owned())
        } else {
            sprite_of(gui, offer.structure.object)
        };
        let mut reach = 0.0;

        if let Some(icon) = icon {
            let size = gui.measure(&icon).0;
            let mut scale: f32 = 1.0;

            // Fitted between 42 and 56 units, the way the original steps it.
            for side in [size.y, size.x] {
                if side * scale < 42.0 {
                    scale = 42.0 / side;
                }
            }

            for side in [size.y, size.x] {
                if side * scale > 56.0 {
                    scale = 56.0 / side;
                }
            }

            let centre = vec2(area.center().x - 80.0, area.center().y);
            let origin = gui.measure(&icon).1;

            gui.sprite(
                &icon,
                0,
                centre + (origin - size * 0.5) * scale,
                scale,
                tint,
            );
            reach = size.x * scale * 0.5;
        }

        let name = if offer.locked {
            UNKNOWN_NAME.to_owned()
        } else {
            strings.structure(offer.structure.number)
        };
        let width = gui.width(Face::Menu, &name, 1.0).min(ITEM.x - 80.0);
        // Moved right where it would cover the picture.
        let x = (area.center().x + 10.0).max(area.center().x - 80.0 + reach + width * 0.5);

        gui.fitted(
            Face::Menu,
            &name,
            vec2(x, area.center().y),
            1.0,
            ITEM.x - 80.0,
            faded(CHALK, self.unfolded),
        );

        clicked
    }
}

/// The box with a building's cost and what it does, in its button's colour.
fn describe(
    gui: &mut Gui<'_>,
    strings: &Strings,
    world: &World,
    offer: &BuildOffer,
    item: Rect,
    colour: usize,
) {
    let description = gui.wrap(
        Face::Menu,
        strings.get(&format!("structureDesc{}", offer.structure.number)),
        1.0,
        DESCRIPTION_WIDTH * 0.9,
    );
    let lines = description.lines().count() as f32;
    let costs = offer.cost.len() as f32;
    let height = 90.0 + COST_STEP * costs + lines * 24.0;
    let size = gui::size();
    // 350 units above the button, from where the layout would centre the box.
    let top = item.y + 10.0 - height * 0.5;
    let area = Rect::new(
        size.x * 0.5 + 200.0 - DESCRIPTION_WIDTH * 0.5,
        top,
        DESCRIPTION_WIDTH,
        height,
    );

    gui.nine(lui::BOX_SPRITE, colour, area, WHITE);

    // The key that pins what is pointed at.
    let label = if world.pin() == Some(Pin::Structure(offer.structure.number)) {
        "uiUnpin"
    } else {
        "uiPin"
    };
    let below = vec2(area.center().x, area.bottom() + 28.0);

    gui.prompt(action::MISC, below - vec2(48.0, 0.0), 0.4, WHITE);
    gui.text(
        Face::Menu,
        strings.get(label),
        below,
        1.2,
        Align::Left,
        CHALK,
    );

    for (row, &(material, needed)) in offer.cost.iter().enumerate() {
        let y = area.y + row as f32 * COST_STEP;
        let held = world.stock(material);
        let tint = if needed > held { DIM } else { CHALK };

        // Icons hang from their corner here, as in the original's layout.
        if let Some(icon) = gui.icon(material) {
            let origin = gui.measure(&icon).1;

            gui.sprite(
                &icon,
                0,
                vec2(area.x + 10.0, y + 5.0) + origin * 3.0,
                3.0,
                WHITE,
            );
        }

        gui.text(
            Face::Menu,
            &strings.item(material),
            vec2(area.x + 80.0, y + 32.0),
            1.0,
            Align::Left,
            CHALK,
        );
        gui.text(
            Face::Menu,
            &format!("{held}/{needed}"),
            vec2(area.right() - 20.0, y + 32.0),
            1.0,
            Align::Right,
            tint,
        );
    }

    gui.text(
        Face::Menu,
        &description,
        vec2(area.center().x, area.bottom() - 65.0 - lines * 12.0),
        1.0,
        Align::Centre,
        CHALK,
    );
}
