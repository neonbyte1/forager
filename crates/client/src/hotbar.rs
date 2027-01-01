//! The hotbar at the bottom of the screen, laid out as Forager 4.1.9's `uiToolbar`.

use forager_protocol::MenuAction;
use forager_sim::registry;
use forager_sim::{Vec2, World};
use macroquad::prelude::*;

use crate::audio::ui;
use crate::gui::{self, Align, Face, Gui, faded};
use crate::player_menu::Order;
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

const MENU_SPRITE: &str = "sprHamburgerMenu";
const MENU_SIZE: Vec2 = Vec2::new(14.0, 15.0);
const MENU_MARGIN: f32 = 5.0;
const CHECKBOX_SPRITE: &str = "sprCheckbox";
const CHECKBOX_SIDE: f32 = 30.0;
const ROW: f32 = 33.0;
const PANEL_WIDTH: f32 = 220.0;
const PANEL_PADDING: f32 = 8.0;

/// The button at the hotbar's corner and what it opens: the lock, and which gear
/// has a place.
pub struct BarMenu {
    open: bool,
    /// The original's words for the lock; its program holds no key for them.
    lock: Option<String>,
    /// Where the button and the open panel were last drawn.
    covered: [Rect; 2],
}

impl BarMenu {
    pub const fn new(lock: Option<String>) -> Self {
        Self {
            open: false,
            lock,
            covered: [Rect::new(0.0, 0.0, 0.0, 0.0); 2],
        }
    }

    /// Whether the mouse is on the button or the panel, so that a click there
    /// swings nothing.
    pub fn covers(&self) -> bool {
        self.covered.iter().any(|&area| gui::hovering(area))
    }

    pub fn draw(&mut self, gui: &mut Gui<'_>, world: &World, orders: &mut Vec<Order>) {
        let size = gui::size();
        let side = MENU_SIZE * SCALE;
        let button = Rect::new(
            size.x - MENU_MARGIN - side.x,
            size.y - MENU_MARGIN - side.y,
            side.x,
            side.y,
        );
        let hovered = gui.point_at(button, ui::HOVER);

        gui.sprite(MENU_SPRITE, 0, button.center(), SCALE, WHITE);

        if hovered && gui::clicked() {
            self.open = !self.open;
        }

        self.covered = [button, Rect::new(0.0, 0.0, 0.0, 0.0)];

        if !self.open {
            return;
        }

        let shown = &world.toolbar().gear;
        let categories = (0..=u8::MAX)
            .map_while(registry::category_number)
            .filter(|category| category.hotbar && world.owns(category.key));
        let lock = (
            self.lock.clone().unwrap_or_default(),
            world.toolbar_locked(),
            MenuAction::LockToolbar(!world.toolbar_locked()),
        );
        let rows: Vec<(String, bool, MenuAction)> = std::iter::once(lock)
            .chain(categories.map(|category| {
                let name = category.key.rsplit('.').next().unwrap_or(category.key);

                (
                    name.to_lowercase(),
                    shown.iter().any(|held| held == category.key),
                    MenuAction::ToggleGear(category.key.to_owned()),
                )
            }))
            .collect();
        let height = rows.len() as f32 * ROW + 2.0 * PANEL_PADDING;
        let panel = Rect::new(
            size.x - MENU_MARGIN - PANEL_WIDTH,
            button.y - height,
            PANEL_WIDTH,
            height,
        );

        self.covered[1] = panel;
        gui.rect(panel, faded(BLACK, BACKPLATE_ALPHA));

        for (row, (label, checked, action)) in rows.into_iter().enumerate() {
            let top = panel.y + PANEL_PADDING + row as f32 * ROW;
            let area = Rect::new(panel.x, top, panel.w, ROW);
            let pointed = gui.point_at(area, ui::HOVER);
            let centre = vec2(
                panel.x + PANEL_PADDING + CHECKBOX_SIDE * 0.5,
                top + ROW * 0.5,
            );

            gui.sprite(CHECKBOX_SPRITE, usize::from(checked), centre, 1.0, WHITE);
            gui.text(
                Face::Menu,
                &label,
                centre + vec2(CHECKBOX_SIDE, 0.0),
                1.0,
                Align::Left,
                WHITE,
            );

            if pointed && gui::clicked() {
                gui.play(ui::CONFIRM);
                orders.push(Order::Menu(action));
            }
        }
    }
}
