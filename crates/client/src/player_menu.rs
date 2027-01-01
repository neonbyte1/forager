//! The player menu of Forager 4.1.9 and its tabs: gear, items, build, buying land
//! and the way to the settings.

use forager_protocol::MenuAction;
use forager_sim::{IVec2, World};
use macroquad::prelude::*;

use crate::audio::ui;
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::{CHALK, elastic, wave};
use crate::input::{self, action};
use crate::lui;
use crate::strings::Strings;

pub use self::land::signs;

mod build;
mod gear;
mod items;
mod land;

const WINDOW_SPRITE: &str = "sprMenuTabWindow";
const ICONS_SPRITE: &str = "sprMenuTabIcons";
const ARROW_SPRITE: &str = "sprArrow";
/// `global.Scale`.
const SCALE: f32 = 2.0;
const TAB_STEP: f32 = 46.0 * SCALE;
/// Ticks the tabs take to grow as the menu opens.
const OPENING: f32 = 45.0;
const TICKS_PER_SECOND: f32 = 60.0;
const FADING: f32 = 0.1;
const DIMMING: f32 = 0.05;
const NOT_CHOSEN: Color = Color::from_rgba(128, 128, 128, 128);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Gear,
    Items,
    Build,
    Land,
    Settings,
}

impl Tab {
    /// The picture of the tab and its name's key.
    const fn look(self) -> (usize, &'static str) {
        match self {
            Self::Gear => (0, "uiGear"),
            Self::Items => (1, "uiItems"),
            Self::Build => (2, "uiBuild"),
            Self::Land => (3, "uiBuyLand"),
            Self::Settings => (4, "uiConfig"),
        }
    }
}

/// What a menu asks of the game.
pub enum Order {
    Menu(MenuAction),
    /// Craft at a station.
    Craft {
        station: u32,
        item: &'static str,
        amount: Option<u32>,
    },
    CancelCraft(u32),
    Learn(u8),
    BuyLand {
        column: u8,
        row: u8,
    },
    /// Build a structure of the menu.
    Build {
        structure: u8,
        corner: IVec2,
    },
    /// Start placing; the menu closes.
    Place(crate::placement::Placement),
    SkillGrid,
    Feats,
    Close,
}

/// The tabs there are and where each stands: outdoors five, on a single island
/// four, indoors three.
fn layout(world: &World, indoors: bool) -> Vec<(Tab, f32)> {
    let size = gui::size();
    let first = size.x * 0.5 - TAB_STEP * 2.0;
    let place = |slot: f32| first + TAB_STEP * slot;

    if indoors {
        let tabs = [Tab::Gear, Tab::Items, Tab::Settings];

        (0..)
            .zip(tabs)
            .map(|(slot, tab)| (tab, place(slot as f32) + 95.0))
            .collect()
    } else if world.character().is_single_island() {
        vec![
            (Tab::Gear, place(0.0) + 45.0),
            (Tab::Items, place(1.0) + 45.0),
            (Tab::Build, place(2.0) + 45.0),
            (Tab::Settings, place(4.0) - 50.0),
        ]
    } else {
        [Tab::Gear, Tab::Items, Tab::Build, Tab::Land, Tab::Settings]
            .into_iter()
            .enumerate()
            .map(|(slot, tab)| (tab, place(slot as f32)))
            .collect()
    }
}

pub struct PlayerMenu {
    pub tab: Tab,
    /// Which local player opened it.
    pub player: usize,
    /// The options wait for a key, which may be one that turns the tabs.
    pub rebinding: bool,
    /// Ticks it has been open.
    age: f32,
    alpha: f32,
    dim: f32,
    gear: gear::Gear,
    pub items: items::Items,
    build: build::Build,
}

impl PlayerMenu {
    /// Opens on the items, as the original does.
    pub fn open(player: usize) -> Self {
        Self {
            tab: Tab::Items,
            player,
            rebinding: false,
            age: 0.0,
            alpha: 0.0,
            dim: 0.0,
            gear: gear::Gear::default(),
            items: items::Items::default(),
            build: build::Build::default(),
        }
    }

    /// The energy of the item looked at, which the energy bar previews.
    pub fn energy_preview(&self, world: &World) -> Option<f32> {
        (self.tab == Tab::Items)
            .then(|| self.items.energy(world))
            .flatten()
    }

    /// Esc: closes what is open in front, else the menu. `true` if nothing is left.
    pub fn back(&mut self) -> bool {
        !match self.tab {
            Tab::Gear => self.gear.back(),
            Tab::Items => self.items.back(),
            _ => false,
        }
    }

    /// Draws the menu and takes its input.
    pub fn frame(
        &mut self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        indoors: bool,
        elapsed: f32,
        orders: &mut Vec<Order>,
    ) {
        let ticks = elapsed * TICKS_PER_SECOND;
        let dimmed = !matches!(self.tab, Tab::Build | Tab::Land | Tab::Items);

        self.age += ticks;
        self.alpha = (self.alpha + FADING * ticks).min(1.0);
        self.dim = if dimmed {
            (self.dim + DIMMING * ticks).min(self.alpha / 1.5)
        } else {
            (self.dim - DIMMING * ticks).max(0.0)
        };

        gui.rect(lui::screen(), faded(BLACK, self.dim));

        let tabs = layout(world, indoors);

        if !tabs.iter().any(|&(tab, _)| tab == self.tab) {
            self.tab = Tab::Items;
        }

        // The original draws what a tab holds over the tabs.
        self.tabs(gui, strings, &tabs);

        match self.tab {
            Tab::Gear => self.gear.frame(gui, strings, world, self.alpha, orders),
            Tab::Items => self.items.frame(gui, strings, world, elapsed, orders),
            Tab::Build => self.build.frame(gui, strings, world, elapsed, orders),
            // The signs are drawn into the world; see `signs`.
            Tab::Land => {}
            // `objConfigMenu`, which the game draws over the tabs.
            Tab::Settings => {}
        }
    }

    fn tabs(&mut self, gui: &mut Gui<'_>, strings: &Strings, tabs: &[(Tab, f32)]) {
        let size = gui::size();
        let now = get_time();
        let grown = elastic(SCALE * 0.5, SCALE, self.age, OPENING);
        let tint = faded(WHITE, self.alpha);
        let y = 30.0 * SCALE * self.alpha;
        let frame = match tabs.len() {
            5 => 0,
            4 => 1,
            _ => 2,
        };

        gui.sprite(WINDOW_SPRITE, frame, vec2(size.x * 0.5, y), grown, tint);

        let swing = wave(0.0, SCALE * 4.0, 1.0, now);
        let narrowed = if tabs.len() == 3 { 100.0 } else { 0.0 };

        for (side, turns) in [(1.0, action::AFTER), (-1.0, action::BEFORE)] {
            let across = |reach: f32| size.x * 0.5 + side * (SCALE * reach - narrowed + swing);

            gui.prompt(turns, vec2(across(140.0), y), SCALE / 4.0, tint);
            gui.sprite_ext(
                ARROW_SPRITE,
                0,
                vec2(across(150.0), 40.0 * SCALE * self.alpha),
                vec2(side, 1.0) * SCALE * 0.5,
                0.0,
                tint,
            );
        }

        for &(tab, x) in tabs {
            let (picture, key) = tab.look();
            let chosen = tab == self.tab;
            let area = Rect::new(x - 32.0, y - 32.0, 64.0, 64.0);
            let hover = gui.point_at(area, ui::HOVER);
            let scale =
                grown + if hover { 0.4 } else { 0.0 } - if chosen { 0.0 } else { SCALE / 4.0 };
            let tint = if chosen {
                tint
            } else {
                faded(NOT_CHOSEN, self.alpha)
            };

            gui.sprite(ICONS_SPRITE, picture, vec2(x, y), scale, tint);

            if chosen || hover {
                let alpha = if chosen { 1.0 } else { 0.75 };
                let size = grown * 0.65 + if hover { 0.2 } else { 0.0 };

                gui.text(
                    Face::Plain,
                    &strings.get(key).replace('\n', " "),
                    vec2(x + SCALE * 6.0, y + 24.0 * SCALE),
                    size,
                    Align::Centre,
                    faded(CHALK, self.alpha * alpha),
                );
            }

            // The options lie over the tabs, and their arrows reach them.
            if hover && gui::clicked() && self.tab != Tab::Settings {
                gui.select();
                self.choose(tab);
            }
        }

        let controls = input::menu();
        let turn =
            i8::from(controls.pressed(action::AFTER)) - i8::from(controls.pressed(action::BEFORE));

        if turn != 0
            && !self.rebinding
            && let Some(at) = tabs.iter().position(|&(tab, _)| tab == self.tab)
        {
            let next = (at + tabs.len()).saturating_add_signed(turn.into()) % tabs.len();

            gui.select();
            self.choose(tabs[next].0);
        }
    }

    fn choose(&mut self, tab: Tab) {
        if tab != self.tab {
            self.tab = tab;
            self.items = items::Items::default();
            self.build = build::Build::default();
            self.gear = gear::Gear::default();
        }
    }
}
