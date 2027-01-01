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
use crate::input::{self, action};
use crate::lui;
use crate::player_menu::Order;
use crate::story::{FeatList, SignBox, Wardrobe, museum, trader};
use crate::strings::Strings;

const SLOT_SPRITE: &str = "sprInventorySlot";
const SELECTION_SPRITE: &str = "sprInventorySlotSelection";
const MARKET_SPRITE: &str = "sprMarket";
const VAULT_SPRITE: &str = "sprVault";
const COIN_SPRITE: &str = "sprCoin";
const CURSOR_SPRITE: &str = "sprCursor";
const SKILL_GLOW: &str = "sprSkillGlow";
const LOCK_SKILL: u16 = 22;
/// The original's codes of `Q` and the third mouse button, whose pictures hint at
/// what locks and what moves all.
const LOCK_KEY: u8 = 81;
const MIDDLE_BUTTON: u8 = 3;
const SHADE: f32 = 0.5;
const REEL_SHADE: f32 = 0.8;
const SCALE: f32 = 4.0;
const HALF_CELL: f32 = 48.0;
/// The grid of carried items, from the middle of the screen.
const GRID: Vec2 = vec2(-550.0, -150.0);
const GRID_STEP: f32 = 100.0;
const GRID_COLUMNS: usize = 8;
const STOCK_STEP: f32 = 120.0;
const STOCK_COLUMNS: usize = 3;
/// Where the columns of a market or vault stand, right of the middle.
const STOCK_LEFT: f32 = 290.0;
const MARKET_ROWS: [f32; 2] = [-125.0, -5.0];
const VAULT_ROWS: [f32; 3] = [-180.0, -80.0, 20.0];
/// Rows of a vault without the architecture skill sit this much lower.
const FEW_ROWS_DROP: f32 = 20.0;
const FEW_SLOTS: usize = 6;
const REEL_STEP: f32 = 200.0;
const REEL_SCALE: f32 = 5.0;
const ORB_STEP: f32 = 200.0;
const ORB_SHIFT: f32 = 175.0;
const ORB_SCALE: f32 = 4.5;
const ORB_PICTURES: [&str; 4] = [
    "sprHeartContainer",
    "sprStaminaVessel",
    "sprSword1",
    "sprXPSpiritOrb",
];
/// Seconds a slot machine may take to answer before its screen closes.
const REEL_PATIENCE: f32 = 2.0;

/// A screen over the game.
pub enum Screen {
    Market(u32),
    Vault(u32),
    /// With whether its game has been seen, and how long it was waited for.
    Slots {
        machine: u32,
        seen: bool,
        waited: f32,
    },
    /// Forced: an orb that is used has to be spent.
    Orb,
    Fuel(u32),
    /// A museum bundle's, with the seconds it has been open.
    Donate {
        bundle: u8,
        age: f32,
    },
    Trader {
        trader: u32,
        age: f32,
    },
    Wardrobe(Box<Wardrobe>),
    Feats(FeatList),
    Sign(SignBox),
}

pub struct Panel {
    pub screen: Screen,
    /// Which local player uses it.
    pub player: usize,
}

/// A press on a place: one with the left button, everything with the right.
pub fn pressed(area: Rect) -> Option<bool> {
    if !gui::hovering(area) {
        return None;
    }

    if gui::clicked() {
        Some(false)
    } else if gui::right_clicked() {
        Some(true)
    } else {
        None
    }
}

fn around(centre: Vec2) -> Rect {
    Rect::new(
        centre.x - HALF_CELL,
        centre.y - HALF_CELL,
        HALF_CELL * 2.0,
        HALF_CELL * 2.0,
    )
}

/// A place with what lies in it.
pub fn slot(gui: &mut Gui<'_>, strings: &Strings, at: Vec2, held: Option<(&str, u32)>) {
    gui.point_at(around(at), ui::HOVER);

    gui.sprite(SLOT_SPRITE, 0, at, SCALE, WHITE);

    if let Some((item, count)) = held {
        gui.item(item, at + 2.0, SCALE, faded(BLACK, 0.25));
        gui.item(item, at, SCALE, WHITE);
        gui.text(
            Face::Plain,
            &format!("x{}", strings.number(count.into())),
            at + 32.0,
            SCALE / 3.5,
            Align::Centre,
            WHITE,
        );
    }

    if gui::hovering(around(at)) {
        let frame = (get_time() * 30.0) as usize;

        gui.sprite(SELECTION_SPRITE, frame, at, SCALE / 3.0, WHITE);
    }
}

/// The name of the item pointed at and what it is worth.
pub fn tooltip(gui: &mut Gui<'_>, strings: &Strings, at: Vec2, item: &str, value: u64) {
    gui.nine(
        lui::BOX_SPRITE,
        2,
        Rect::new(at.x - 100.0, at.y - 150.0, 200.0, 100.0),
        WHITE,
    );
    gui.fitted(
        Face::Menu,
        &strings.item(item),
        at - vec2(0.0, 120.0),
        1.0,
        190.0,
        CHALK,
    );

    let worth = format!("{}: {}", strings.get("uiItemValue"), strings.number(value));
    let width = gui.width(Face::Menu, &worth, 1.0);

    gui.text(
        Face::Menu,
        &worth,
        at - vec2(0.0, 75.0),
        1.0,
        Align::Centre,
        CHALK,
    );
    gui.sprite(
        COIN_SPRITE,
        0,
        at + vec2(width / 2.0 + 16.0, -76.0),
        2.0,
        WHITE,
    );
}

/// The carried items beside a market or vault; says which place was pressed.
pub fn carried(
    gui: &mut Gui<'_>,
    strings: &Strings,
    world: &World,
    stock: &[Rect],
) -> Option<(u8, bool)> {
    let slots = &world.inventory().slots;
    let origin = gui::size() * 0.5 + GRID - vec2(0.0, slots.len() as f32);
    let mut hit = None;
    let mut pointed = None;

    for (place, held) in slots.iter().enumerate() {
        let cell = vec2((place % GRID_COLUMNS) as f32, (place / GRID_COLUMNS) as f32);
        let at = origin + cell * GRID_STEP;

        slot(
            gui,
            strings,
            at,
            held.as_ref().map(|(item, count)| (item.as_str(), *count)),
        );

        // Empty places are stepped onto too.
        let over = gui::hovering(around(at));

        let Some((item, _)) = held else {
            continue;
        };

        if over {
            pointed = Some((at, item));
        }

        hit = hit.or_else(|| {
            let all = pressed(around(at))?;

            u8::try_from(place).ok().map(|place| (place, all))
        });
    }

    if let Some((at, item)) = pointed {
        let value = forager_sim::registry::item_of(item).map_or(0, |item| item.value.into());

        tooltip(gui, strings, at, item, value);
    }

    link(origin, slots.len(), stock);

    hit
}

/// A pad's steps between what is carried and what stands beside it: off either
/// end of a row of the one onto the top of the far column of the other.
fn link(origin: Vec2, slots: usize, stock: &[Rect]) {
    let cell = |place: usize| {
        let column = (place % GRID_COLUMNS) as f32;
        let row = (place / GRID_COLUMNS) as f32;

        around(origin + vec2(column, row) * GRID_STEP)
    };

    for (place, &area) in stock.iter().enumerate() {
        gui::hovering(area);

        match place % STOCK_COLUMNS {
            0 => gui::route(
                area,
                -Vec2::X,
                cell((GRID_COLUMNS - 1).min(slots.saturating_sub(1))),
            ),
            column if column == STOCK_COLUMNS - 1 => gui::route(area, Vec2::X, cell(0)),
            _ => {}
        }
    }

    let (Some(&first), Some(&far)) = (stock.first(), stock.get(STOCK_COLUMNS - 1)) else {
        return;
    };

    for place in 0..slots {
        if place % GRID_COLUMNS == 0 {
            gui::route(cell(place), -Vec2::X, far);
        }

        if place % GRID_COLUMNS == GRID_COLUMNS - 1 || place + 1 == slots {
            gui::route(cell(place), Vec2::X, first);
        }
    }
}

/// Where the places beside what is carried are.
pub fn stock_areas(rows: &[f32], count: usize, drop: f32) -> Vec<Rect> {
    let middle = gui::size() * 0.5;

    rows.iter()
        .flat_map(|&down| {
            (0..STOCK_COLUMNS).map(move |column| {
                around(middle + vec2(STOCK_LEFT + column as f32 * STOCK_STEP, down + drop))
            })
        })
        .take(count)
        .collect()
}

/// The hints for one and all, at the foot of the screen.
fn hints(gui: &mut Gui<'_>, single: f32, one: &str, all: &str) {
    let size = gui::size();

    for (all_of_it, text, across) in [(false, one, single), (true, all, 50.0)] {
        let at = vec2(size.x * 0.5 + across, size.y - 25.0);

        match (all_of_it, input::menu().pad) {
            (false, false) => gui.prompt(action::ATTACK, at, 0.4, WHITE),
            (false, true) => gui.prompt(action::INTERACT, at, 0.4, WHITE),
            (true, false) => gui.key(MIDDLE_BUTTON, at, 0.4, WHITE),
            (true, true) => gui.prompt(action::MISC, at, 0.4, WHITE),
        }

        gui.text(
            Face::Menu,
            text,
            at + vec2(40.0, 0.0),
            1.0,
            Align::Left,
            CHALK,
        );
    }
}

impl Panel {
    /// Draws the screen and takes its input. `false` once it should close.
    pub fn frame(
        &mut self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        elapsed: f32,
        orders: &mut Vec<Order>,
    ) -> bool {
        match &mut self.screen {
            Screen::Market(market) => market_screen(gui, strings, world, *market, orders),
            Screen::Vault(vault) => vault_screen(gui, strings, world, *vault, orders),
            Screen::Slots {
                machine,
                seen,
                waited,
            } => {
                let Some(game) = world
                    .slot_games()
                    .iter()
                    .find(|game| game.machine == *machine)
                else {
                    *waited += elapsed;

                    return !*seen && *waited < REEL_PATIENCE;
                };

                *seen = true;
                reels(gui, strings, game.reels, game.stopped, orders);

                true
            }
            Screen::Orb => orb_screen(gui, strings, world, orders),
            Screen::Donate { bundle, age } => {
                *age += elapsed;

                museum::donate_screen(gui, strings, world, *bundle, *age, orders)
            }
            Screen::Trader { trader: id, age } => {
                *age += elapsed;

                trader::screen(gui, strings, world, *id, *age, orders)
            }
            Screen::Wardrobe(wardrobe) => wardrobe.screen(gui, strings, world, orders),
            Screen::Feats(list) => list.screen(gui, strings, world),
            Screen::Sign(sign) => sign.screen(gui, strings, orders),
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

fn market_screen(
    gui: &mut Gui<'_>,
    strings: &Strings,
    world: &World,
    market: u32,
    orders: &mut Vec<Order>,
) -> bool {
    let Some(building) = world.building(market) else {
        return false;
    };
    let size = gui::size();
    let middle = size * 0.5;

    gui.rect(lui::screen(), faded(BLACK, SHADE));

    for (text, across, down) in [
        (strings.get("uiMarketSell"), -175.0, -250.0),
        (strings.get("uiMarketBuy"), 425.0, -225.0),
    ] {
        gui.text(
            Face::Menu,
            text,
            middle + vec2(across, down),
            2.0,
            Align::Centre,
            YELLOW,
        );
    }

    gui.sprite(MARKET_SPRITE, 0, middle + vec2(410.0, 175.0), SCALE, WHITE);

    // Seconds left, as minutes and seconds.
    let seconds = (world.market_restock() / 60.0).max(0.0) as u32;

    gui.text(
        Face::Menu,
        &format!(
            "{}:\n{:02}:{:02}",
            strings.get("uiMarketRestock"),
            seconds / 60,
            seconds % 60
        ),
        middle + vec2(410.0, 270.0),
        1.0,
        Align::Centre,
        CHALK,
    );

    let stock = stock_areas(&MARKET_ROWS, building.stock.len(), 0.0);

    if let Some((place, all)) = carried(gui, strings, world, &stock) {
        orders.push(Order::Menu(MenuAction::SellAt {
            market,
            slot: place,
            all,
        }));
    }

    let mut pointed = None;

    for (number, &(item, count, price)) in (0_u8..).zip(&building.stock) {
        let place = usize::from(number);
        let Some(&down) = MARKET_ROWS.get(place / STOCK_COLUMNS) else {
            break;
        };
        let at = middle
            + vec2(
                STOCK_LEFT + (place % STOCK_COLUMNS) as f32 * STOCK_STEP,
                down,
            );
        let key = forager_sim::registry::item_number(item)
            .filter(|_| count > 0)
            .map(|item| item.key);

        slot(gui, strings, at, key.map(|key| (key, count)));

        let Some(key) = key else {
            continue;
        };

        if gui::hovering(around(at)) {
            pointed = Some((at, key, price));
        }

        if let Some(all) = pressed(around(at)) {
            orders.push(Order::Menu(MenuAction::Buy {
                market,
                slot: number,
                all,
            }));
        }
    }

    if let Some((at, item, price)) = pointed {
        tooltip(gui, strings, at, item, price.into());
    }

    hints(
        gui,
        -250.0,
        strings.get("uiMarketItemSingle"),
        strings.get("uiMarketItemAll"),
    );

    true
}

fn vault_screen(
    gui: &mut Gui<'_>,
    strings: &Strings,
    world: &World,
    vault: u32,
    orders: &mut Vec<Order>,
) -> bool {
    let Some(object) = world
        .map()
        .objects()
        .iter()
        .find(|object| object.id == vault)
    else {
        return false;
    };
    let middle = gui::size() * 0.5;

    gui.rect(lui::screen(), faded(BLACK, SHADE));
    gui.sprite(VAULT_SPRITE, 0, middle + vec2(410.0, 200.0), 3.0, WHITE);

    let drop = if object.storage.len() <= FEW_SLOTS {
        FEW_ROWS_DROP
    } else {
        0.0
    };
    let stock = stock_areas(&VAULT_ROWS, object.storage.len(), drop);

    if let Some((place, all)) = carried(gui, strings, world, &stock) {
        gui.play(ui::TRANSFER);
        orders.push(Order::Menu(MenuAction::Store {
            vault,
            slot: place,
            all,
        }));
    }

    let lockable = world.character().skills.contains(&LOCK_SKILL);
    let lock_key = is_key_pressed(KeyCode::Q);
    let mut pointed = None;

    for (number, held) in (0_u8..).zip(&object.storage) {
        let place = usize::from(number);
        let Some(&down) = VAULT_ROWS.get(place / STOCK_COLUMNS) else {
            break;
        };
        let at = middle
            + vec2(
                STOCK_LEFT + (place % STOCK_COLUMNS) as f32 * STOCK_STEP,
                down + drop,
            );

        slot(
            gui,
            strings,
            at,
            held.as_ref().map(|(item, count)| (item.as_str(), *count)),
        );

        if let Some(Some(lock)) = object.locks.get(place) {
            gui.item(lock, at + vec2(-32.0, 32.0), SCALE * 0.5, WHITE);
        }

        if lockable && lock_key && gui::hovering(around(at)) {
            orders.push(Order::Menu(MenuAction::LockSlot {
                vault,
                slot: number,
            }));
        }

        let Some((item, _)) = held else {
            continue;
        };

        if gui::hovering(around(at)) {
            pointed = Some((at, item));
        }

        if let Some(all) = pressed(around(at)) {
            gui.play(ui::TRANSFER);
            orders.push(Order::Menu(MenuAction::Withdraw {
                vault,
                slot: number,
                all,
            }));
        }
    }

    if let Some((at, item)) = pointed {
        let value = forager_sim::registry::item_of(item).map_or(0, |item| item.value.into());

        tooltip(gui, strings, at, item, value);
    }

    hints(
        gui,
        -200.0,
        strings.get("uiMoveItemSingle"),
        strings.get("uiMoveItemAll"),
    );

    if lockable {
        let at = vec2(middle.x - 420.0, gui::size().y - 25.0);

        gui.key(LOCK_KEY, at, 0.4, WHITE);
        gui.text(
            Face::Menu,
            strings.get("uiLockItem"),
            at + vec2(40.0, 0.0),
            1.0,
            Align::Left,
            CHALK,
        );
    }

    true
}

fn reels(
    gui: &mut Gui<'_>,
    strings: &Strings,
    shown: [u16; 3],
    stopped: u8,
    orders: &mut Vec<Order>,
) {
    let size = gui::size();

    gui.rect(lui::screen(), faded(BLACK, REEL_SHADE));
    gui.prompt(
        action::INTERACT,
        vec2(size.x * 0.5 - 170.0, 70.0),
        0.5,
        WHITE,
    );
    gui.text(
        Face::Menu,
        strings.get("uiStopSlots"),
        vec2(size.x * 0.5, 70.0),
        2.0,
        Align::Centre,
        CHALK,
    );

    for (reel, item) in (0_u8..).zip(shown) {
        let at = size * 0.5 + vec2(f32::from(reel) * REEL_STEP - REEL_STEP, 0.0);

        if let Some(item) = forager_sim::registry::item_number(item) {
            gui.item(item.key, at, REEL_SCALE, WHITE);
        }

        if reel == stopped {
            gui.nine(CURSOR_SPRITE, 0, around(at), WHITE);
        }
    }

    if gui::clicked() || is_key_pressed(KeyCode::E) {
        orders.push(Order::Menu(MenuAction::StopReel));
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
