//! The gear tab, as `objPlayerMenu` and `DrawGearLine` lay it out.

use forager_sim::FEATS;
use forager_sim::{World, damage, registry};
use macroquad::prelude::*;

use super::Order;
use crate::audio::ui;
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::{CHALK, elastic, wave};
use crate::strings::Strings;

const SLOT_SPRITE: &str = "sprGearBox";
const EMPTY_SPRITE: &str = "sprGearBoxDisabled";
const UNKNOWN_SPRITE: &str = "sprUnknownItem";
const CURSOR_SPRITE: &str = "sprCursor";
const BOX_SPRITE: &str = "sprTextBox";
const BUTTON_BARS: &str = "sprGearBars";
const LINE_BARS: &str = "sprGearBars2";
const BUTTON_ICONS: &str = "sprGearIcons";
const CELL: f32 = 80.0;
const HALF_SLOT: f32 = CELL / 2.25;
const TREASURES: f32 = 46.0;
const LANDS: f32 = 49.0;
const SKILLS: f32 = 64.0;
const BAR_WIDTH: f32 = 335.0;
const BUTTON_BAR_WIDTH: f32 = 150.0;
const NAME_TICKS: f32 = 60.0;
const TICKS_PER_SECOND: f32 = 60.0;

/// A place of a group: its gear category, its ring and its corner among the cells.
struct Place {
    category: u8,
    ring: &'static str,
    at: Vec2,
}

/// A framed group of places.
struct Group {
    title: &'static str,
    title_at: Vec2,
    title_scale: f32,
    frame: usize,
    back: Rect,
    places: Vec<Place>,
}

const A1: &str = "sprGearProgressBarA1";
const C1: &str = "sprGearProgressBarC1";
const D1: &str = "sprGearProgressBarD1";
const A2: &str = "sprGearProgressBarA2";
const A5: &str = "sprGearProgressBarA5";
const A8: &str = "sprGearProgressBarA8";
const A9: &str = "sprGearProgressBarA9";
const B6: &str = "sprGearProgressBarB6";
const B8: &str = "sprGearProgressBarB8";
const B9: &str = "sprGearProgressBarB9";

fn groups(size: Vec2) -> [Group; 4] {
    let centre = size.x * 0.5;
    let top = size.y * 0.5 - 10.0;
    let low = size.y * 0.5 + 100.0;
    let margin = CELL / 8.0;
    let cell = |x: f32, y: f32, category: u8, ring| Place {
        category,
        ring,
        at: vec2(x, y),
    };
    let tools = [
        (0, A9),
        (1, A5),
        (39, A1),
        (2, A8),
        (3, A8),
        (40, A1),
        (4, A2),
        (5, A2),
        (6, A2),
        (34, A2),
        (35, A1),
    ];
    let accessories = [
        (11, B6, 0.0, 0.0),
        (12, B9, 1.0, 0.0),
        (9, B8, 0.0, 1.0),
        (8, B8, 1.0, 1.0),
        (10, B8, 0.0, 2.0),
        (7, B8, 1.0, 2.0),
    ];
    let artifacts: [[u8; 5]; 3] = [
        [13, 16, 19, 22, 36],
        [14, 17, 20, 23, 37],
        [15, 18, 21, 24, 38],
    ];
    let seals: [[u8; 3]; 3] = [[25, 28, 31], [26, 29, 32], [27, 30, 33]];
    let rows = |x: f32, y: f32, ring: &'static str, table: &[&[u8]]| {
        table
            .iter()
            .enumerate()
            .flat_map(|(row, columns)| {
                columns.iter().enumerate().map(move |(column, &category)| {
                    let at = vec2(x, y) + vec2(column as f32, row as f32) * CELL;

                    cell(at.x, at.y, category, ring)
                })
            })
            .collect::<Vec<_>>()
    };
    let left = centre - 380.0;
    let middle = centre - 30.0;
    let right = centre + 320.0;

    [
        Group {
            title: "uiGearTools",
            title_at: vec2(centre + 15.0, top - CELL / 1.5),
            title_scale: 1.25,
            frame: 0,
            back: Rect::new(
                centre - 11.0 * CELL * 0.5 - CELL / 7.0,
                top - CELL * 0.5 - CELL / 7.0,
                11.0 * CELL + CELL / 7.0 * 2.0,
                CELL + CELL / 7.0 * 2.0,
            ),
            places: (0..)
                .zip(tools)
                .map(|(slot, (category, ring))| {
                    let x = centre + CELL * 0.5 - CELL * 5.5 + slot as f32 * CELL;

                    cell(x, top, category, ring)
                })
                .collect(),
        },
        Group {
            title: "uiGearAccessories",
            title_at: vec2(left + 15.0, low - 14.0),
            title_scale: 1.25,
            frame: 1,
            back: Rect::new(
                left - CELL - margin,
                low - margin,
                (CELL + margin) * 2.0,
                CELL * 3.0 + margin * 2.0,
            ),
            places: accessories
                .iter()
                .map(|&(category, ring, column, row)| {
                    cell(
                        left - CELL * 0.5 + column * CELL,
                        low + CELL * 0.5 + row * CELL,
                        category,
                        ring,
                    )
                })
                .collect(),
        },
        Group {
            title: "uiGearSeals",
            title_at: vec2(middle - 28.0, low - 14.0),
            title_scale: 1.25,
            frame: 3,
            back: Rect::new(
                middle - CELL * 2.0 - margin,
                low - margin,
                CELL * 3.0 + margin * 2.0,
                CELL * 3.0 + margin * 2.0,
            ),
            places: rows(
                middle - 120.0,
                low + 40.0,
                D1,
                &[&seals[0], &seals[1], &seals[2]],
            ),
        },
        Group {
            title: "uiGearArtifacts",
            title_at: vec2(right + 20.0, low - 14.0),
            title_scale: 1.25,
            frame: 2,
            back: Rect::new(
                right - CELL * 2.0 - margin - 28.0,
                low - margin,
                CELL * 4.0 + margin * 2.0 + 84.0,
                CELL * 3.0 + margin * 2.0,
            ),
            places: rows(
                right - 144.0,
                low + 40.0,
                C1,
                &[&artifacts[0], &artifacts[1], &artifacts[2]],
            ),
        },
    ]
}

/// The item worn in a category, with its step up that category.
fn worn(world: &World, category: u8) -> Option<(&str, usize)> {
    let category = registry::category_number(category)?;
    let item = world.worn(category.key)?;
    let number = registry::item_of(item)?.number;
    let step = category
        .items
        .iter()
        .position(|&held| held == number)
        .unwrap_or(0);

    Some((item, step + 1))
}

/// The gear whose description is open.
struct Detail {
    item: String,
    category: u8,
    age: f32,
}

#[derive(Default)]
pub struct Gear {
    detail: Option<Detail>,
}

impl Gear {
    /// Closes the description; `true` if one was open.
    pub fn back(&mut self) -> bool {
        self.detail.take().is_some()
    }

    pub fn frame(
        &mut self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        alpha: f32,
        orders: &mut Vec<Order>,
    ) {
        let size = gui::size();
        let now = get_time();
        let tint = faded(WHITE, alpha);

        lines(gui, strings, world, alpha);

        orders.extend(self.buttons(gui, strings, world, alpha, now));

        let mut clicked = None;

        for group in groups(size) {
            gui.nine(SLOT_SPRITE, group.frame, group.back, tint);
            gui.text(
                Face::Plain,
                strings.get(group.title),
                group.title_at,
                group.title_scale,
                Align::Centre,
                faded(CHALK, alpha),
            );

            for place in &group.places {
                let owned = worn(world, place.category);
                let slot = Rect::new(
                    place.at.x - HALF_SLOT,
                    place.at.y - HALF_SLOT,
                    HALF_SLOT * 2.0,
                    HALF_SLOT * 2.0,
                );
                let sprite = if owned.is_some() {
                    SLOT_SPRITE
                } else {
                    EMPTY_SPRITE
                };

                gui.nine(sprite, group.frame, slot, tint);
                gui.circle(place.at - vec2(0.0, 4.0), 24.0, faded(BLACK, alpha * 0.25));

                let Some((item, step)) = owned else {
                    gui.sprite(UNKNOWN_SPRITE, 0, place.at - vec2(0.0, 4.0), 3.0, tint);

                    continue;
                };

                gui.sprite(place.ring, step, place.at + vec2(0.0, 3.0), 1.0, tint);
                gui.item(item, place.at - vec2(0.0, 8.0), 4.0, tint);

                if gui.point_at(slot, ui::HOVER) {
                    let swing = 8.0 * wave(1.0, 1.8, 1.0, now);
                    let cursor = Rect::new(
                        slot.x - swing,
                        slot.y - swing,
                        slot.w + swing * 2.0,
                        slot.h + swing * 2.0,
                    );

                    gui.nine(CURSOR_SPRITE, 0, cursor, tint);
                    gui.text(
                        Face::Plain,
                        &strings.item(item),
                        place.at + vec2(4.5, 16.0),
                        1.0,
                        Align::Centre,
                        tint,
                    );

                    if gui::clicked() {
                        clicked = Some(Detail {
                            item: item.to_owned(),
                            category: place.category,
                            age: 0.0,
                        });
                    }
                }
            }
        }

        match (&mut self.detail, clicked) {
            (None, Some(detail)) => self.detail = Some(detail),
            (Some(_), _) if gui::clicked() => self.detail = None,
            (Some(detail), _) => {
                detail.age += get_frame_time() * TICKS_PER_SECOND;
                describe(gui, strings, world, detail);
            }
            (None, None) => {}
        }
    }

    /// The skill and feat buttons; says which screen was asked for.
    fn buttons(
        &self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        alpha: f32,
        now: f64,
    ) -> Option<Order> {
        let size = gui::size();
        let tint = faded(WHITE, alpha);
        let (left, right) = (size.x * 0.5 - 150.0, size.x * 0.5 + 150.0);
        let y = 210.0 * alpha;
        let learned = world.progress().learned;
        let bar = |gui: &mut Gui<'_>, x: f32, frame: usize, share: f32| {
            let width = share * BUTTON_BAR_WIDTH;

            gui.sprite(BUTTON_BARS, frame, vec2(x, y), 1.0, tint);
            gui.part(
                BUTTON_BARS,
                frame + 1,
                Rect::new(0.0, 0.0, width, 15.0),
                Rect::new(x, y, width, 15.0),
                tint,
            );
        };

        bar(gui, left - 25.0, 0, f32::from(learned) / SKILLS);
        bar(
            gui,
            right - 125.0,
            2,
            f32::from(world.feats().completed()) / FEATS as f32,
        );

        for (x, text) in [
            (left + 60.0, format!("{learned}/64")),
            (
                right - 35.0,
                format!("{}/{FEATS}", world.feats().completed()),
            ),
        ] {
            gui.text(
                Face::Plain,
                &text,
                vec2(x, y + 35.0),
                1.0,
                Align::Centre,
                tint,
            );
        }

        let skills = Rect::new(left - 25.0, y - 70.0, 150.0, 65.0);

        gui.nine(BOX_SPRITE, 3, skills, tint);
        gui.sprite(
            BUTTON_ICONS,
            0,
            vec2(left - 10.0, y - 45.0) + 12.0,
            2.0,
            tint,
        );

        let label = if world.vitals().points > 0 {
            let pulse = wave(0.0, 1.0, 1.0, now);

            faded(Color::new(pulse, 1.0, 1.0 - pulse, 1.0), alpha)
        } else {
            faded(CHALK, alpha)
        };

        gui.text(
            Face::Plain,
            strings.get("uiSkills"),
            vec2(left + 80.0, y - 25.0),
            1.25,
            Align::Centre,
            label,
        );

        let feats = Rect::new(right - 125.0, y - 70.0, 150.0, 65.0);

        gui.nine(BOX_SPRITE, 2, feats, tint);
        gui.sprite(
            BUTTON_ICONS,
            1,
            vec2(right - 100.0, y - 45.0) + 12.0,
            2.0,
            tint,
        );
        gui.text(
            Face::Plain,
            strings.get("uiFeats"),
            vec2(right - 20.0, y - 25.0),
            1.25,
            Align::Centre,
            faded(CHALK, alpha),
        );

        for (button, order) in [(skills, Order::SkillGrid), (feats, Order::Feats)] {
            if !gui::hovering(button) {
                continue;
            }

            let swing = 15.0 * wave(1.0, 1.8, 1.0, now);

            gui.nine(
                CURSOR_SPRITE,
                0,
                Rect::new(
                    button.x - swing,
                    button.y - swing,
                    button.w + swing * 2.0,
                    button.h + swing * 2.0,
                ),
                tint,
            );

            if gui.point_at(button, ui::HOVER) && gui::clicked() {
                gui.play(ui::CONFIRM);

                return Some(order);
            }
        }

        None
    }
}

/// The treasure and land counts in the corner.
fn lines(gui: &mut Gui<'_>, strings: &Strings, world: &World, alpha: f32) {
    let tint = faded(WHITE, alpha);
    let lands = if world.character().is_single_island() {
        (1, "1/1".to_owned())
    } else {
        let owned = world.progress().lands.count_ones();

        (owned, format!("{owned}/49"))
    };
    let found = world.finds().chests_opened;
    let rows = [
        (
            160.0,
            "sprTreasureFound",
            format!("{}  {found}/46", strings.get("uiTreasureFound")),
            f32::from(found) / TREASURES,
        ),
        (
            220.0,
            "sprPurchaseLand",
            format!("{}  {}", strings.get("uiLandsOwned"), lands.1),
            lands.0 as f32 / LANDS,
        ),
    ];

    for (y, icon, text, share) in rows {
        gui.round_rect(
            Rect::new(-4.0, y - 20.0, 339.0, 41.0),
            faded(BLACK, alpha * 0.5),
        );
        gui.sprite(icon, 0, vec2(25.0, y), 1.0, tint);
        gui.text(
            Face::Plain,
            &text,
            vec2(75.0, y + 9.0),
            1.0,
            Align::Left,
            faded(CHALK, alpha),
        );
        gui.sprite(LINE_BARS, 0, vec2(0.0, y + 21.0), 1.0, tint);

        let width = share.min(1.0) * BAR_WIDTH;

        gui.part(
            LINE_BARS,
            1,
            Rect::new(0.0, 0.0, width, 8.0),
            Rect::new(0.0, y + 21.0, width, 8.0),
            tint,
        );
    }
}

fn describe(gui: &mut Gui<'_>, strings: &Strings, world: &World, detail: &Detail) {
    let size = gui::size();
    let grown = elastic(0.0, 1.0, detail.age, NAME_TICKS);
    let shade = (detail.age / 10.0).min(1.0) / 1.25;

    gui.rect(
        Rect::new(0.0, size.y * 0.5 - 300.0 * grown, size.x, 600.0 * grown),
        faded(BLACK, shade),
    );
    gui.item(
        &detail.item,
        vec2(size.x * 0.5, size.y * 0.5 - 16.0 - grown * 32.0),
        3.0 + 3.0 * grown,
        WHITE,
    );

    let value = registry::item_of(&detail.item).map_or(0.0, |item| item.damage);
    let hit = damage(world.tool(), world.character());
    // Weapons say what they do; the rods and the orb their own way.
    let damage = match detail.category {
        4 => Some("0.3".to_owned()),
        5 => Some(hit.to_string()),
        6 => Some((4.0 + hit * 2.0).to_string()),
        35 => Some("inf".to_owned()),
        0..=3 | 34 | 39 | 40 if value > 0.0 => {
            Some((value * world.character().wrath.max(1.0)).to_string())
        }
        _ => None,
    };
    let mut text = strings.item(&detail.item);

    text.push_str("\n\n");

    if let Some(damage) = damage {
        text.push_str(&format!("{damage} {}\n", strings.get("uiAttackDamage")));
    }

    text.push_str(
        strings
            .item_description(&detail.item)
            .trim_start_matches('\n'),
    );

    let lines = text.lines().count() as f32;

    // The text hangs from its middle.
    gui.text(
        Face::Plain,
        &text,
        vec2(
            size.x * 0.5 + 5.0,
            size.y * 0.5 + 32.0 + grown * 72.0 + lines * 6.0,
        ),
        grown,
        Align::Centre,
        CHALK,
    );
}
