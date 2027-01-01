//! The skill grid (`rmSkillGrid`): 64 skills around the middle, learned by holding.

use forager_sim::{SKILL_HIDDEN, SKILL_LEARNED, SKILL_OPEN, World, registry};
use macroquad::prelude::*;

use crate::audio::ui;
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::{CHALK, elastic, wave};
use crate::input::{self, Controls, action};
use crate::player_menu::Order;
use crate::strings::Strings;

const BACKGROUND_SPRITE: &str = "sprSleepBackground";
const BACKGROUND_SIDE: f32 = 32.0;
const GLOW_SPRITE: &str = "sprGlow";
const SKILL_GLOW_SPRITE: &str = "sprSkillGlow";
const SKILL_SPRITE: &str = "sprSkills";
const CURSOR_SPRITE: &str = "sprCursor";
/// The frames of a skill by sixteens: industry, economy, foraging, magic.
const BORDERS: [&str; 4] = [
    "sprSkillBorderIndustry",
    "sprSkillBorderEconomy",
    "sprSkillBorderForaging",
    "sprSkillBorderMagic",
];
/// The skills column by column, as the grid is read: `GRID[column][row]`.
const GRID: [[u8; 8]; 8] = [
    [15, 11, 7, 3, 35, 39, 43, 47],
    [14, 10, 6, 2, 34, 38, 42, 46],
    [13, 9, 5, 1, 33, 37, 41, 45],
    [12, 8, 4, 0, 32, 36, 40, 44],
    [28, 24, 20, 16, 48, 52, 56, 60],
    [29, 25, 21, 17, 49, 53, 57, 61],
    [30, 26, 22, 18, 50, 54, 58, 62],
    [31, 27, 23, 19, 51, 55, 59, 63],
];
/// The middle of the room and the first node from it.
const ROOM_MIDDLE: Vec2 = vec2(640.0, 360.0);
const FIRST: Vec2 = vec2(-192.0, -192.0);
const STEP: f32 = 48.0;
/// Where the skill looked at goes, from the middle.
const LOOKED_AT: Vec2 = vec2(-75.0, -25.0);
const UNITS_PER_PIXEL: f32 = 1280.0 / 493.714_3;
const SNAP: f32 = 6.0;
const HALF_NODE: f32 = 20.0;
const HOVERED_GROWTH: f32 = 1.2;
const TICKS_PER_SECOND: f32 = 60.0;
/// What holding adds each tick, up to the one that learns; letting go takes more.
const LEARNING: f32 = 0.005;
const FORGETTING: f32 = 0.15;

/// The skill one place over on the grid; `objSkill` steps no further and never
/// round.
fn neighbour(number: u8, right: isize, down: isize) -> Option<u8> {
    let (column, row) = GRID.iter().enumerate().find_map(|(column, held)| {
        let row = held.iter().position(|&held| held == number)?;

        Some((column, row))
    })?;

    GRID.get(column.checked_add_signed(right)?)?
        .get(row.checked_add_signed(down)?)
        .copied()
}

#[derive(Default)]
pub struct SkillGrid {
    /// The skill being looked at, and ticks since.
    looking: Option<(u8, f32)>,
    held: f32,
    /// The node the pointer was over, which is heard once.
    hovered: Option<u8>,
    camera: Option<Vec2>,
    age: f32,
    /// The skill a controller is on.
    walked: u8,
}

impl SkillGrid {
    /// Esc: leaves the skill looked at. `true` once the grid itself should close.
    pub fn back(&mut self) -> bool {
        self.held = 0.0;

        self.looking.take().is_none()
    }

    /// How far the skill looked at is learned while it is held.
    pub fn held(&self) -> Option<f32> {
        self.looking.filter(|_| self.held > 0.0).map(|_| self.held)
    }

    /// Whether a skill is looked at.
    pub const fn looking(&self) -> bool {
        self.looking.is_some()
    }

    pub fn frame(
        &mut self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        elapsed: f32,
        orders: &mut Vec<Order>,
    ) {
        let ticks = elapsed * TICKS_PER_SECOND;
        let size = gui::size();
        let now = get_time();
        let camera = self.camera.unwrap_or(ROOM_MIDDLE);
        let on_screen = |at: Vec2| (at - camera) * UNITS_PER_PIXEL + size * 0.5;
        let controls = input::menu();
        let mouse = (gui::mouse() - size * 0.5) / UNITS_PER_PIXEL + camera;

        self.age += ticks;

        // The room's background, tiled, and a dark glow in its middle.
        let tile = BACKGROUND_SIDE * UNITS_PER_PIXEL;
        let start = on_screen(
            (((camera - size * 0.5 / UNITS_PER_PIXEL) / BACKGROUND_SIDE).floor()) * BACKGROUND_SIDE,
        );
        let mut x = start.x;

        clear_background(BLACK);

        while x < size.x {
            let mut y = start.y;

            while y < size.y {
                gui.sprite(BACKGROUND_SPRITE, 0, vec2(x, y), UNITS_PER_PIXEL, WHITE);
                y += tile;
            }

            x += tile;
        }

        gui.sprite(
            GLOW_SPRITE,
            0,
            on_screen(ROOM_MIDDLE),
            2.0 * UNITS_PER_PIXEL,
            faded(BLACK, 0.35),
        );

        let skills = &world.progress().skills;
        let state = |number: u8| {
            skills
                .get(usize::from(number))
                .copied()
                .unwrap_or(SKILL_HIDDEN)
        };
        let home = |number: u8| {
            GRID.iter().enumerate().find_map(|(column, rows)| {
                let row = rows.iter().position(|&held| held == number)?;

                Some(ROOM_MIDDLE + FIRST + vec2(column as f32, row as f32) * STEP)
            })
        };
        // A controller goes from skill to skill instead of pointing.
        let pointer = if controls.pad {
            let shown: Vec<(u8, Rect)> = GRID
                .iter()
                .flatten()
                .copied()
                .filter(|&number| state(number) != SKILL_HIDDEN)
                .filter_map(|number| {
                    let at = home(number)? - HALF_NODE;

                    Some((
                        number,
                        Rect::new(at.x, at.y, HALF_NODE * 2.0, HALF_NODE * 2.0),
                    ))
                })
                .collect();

            self.walk(controls, &shown)
        } else {
            mouse
        };
        let pointed = GRID.iter().flatten().copied().find(|&number| {
            state(number) != SKILL_HIDDEN
                && home(number).is_some_and(|at| (pointer - at).abs().max_element() <= HALF_NODE)
        });
        let looking = self.looking.map(|(number, _)| number);
        let over = pointed.filter(|_| looking.is_none());

        if over.is_some() && over != self.hovered {
            gui.play(ui::HOVER);
        }

        self.hovered = over;

        for &number in GRID
            .iter()
            .flatten()
            .filter(|&&number| Some(number) != looking)
        {
            if let Some(at) = home(number).filter(|_| state(number) != SKILL_HIDDEN) {
                let hovered = looking.is_none() && pointed == Some(number);

                let grown = if hovered { HOVERED_GROWTH } else { 1.0 };
                let learned = state(number) == SKILL_LEARNED;

                node(
                    gui,
                    number,
                    state(number),
                    on_screen(at),
                    grown,
                    0.0,
                    learned,
                );

                if hovered {
                    let swing = 24.0 * wave(1.0, 1.1, 0.6, now) * UNITS_PER_PIXEL;
                    let middle = on_screen(at);

                    gui.nine(
                        CURSOR_SPRITE,
                        1,
                        Rect::new(middle.x - swing, middle.y - swing, swing * 2.0, swing * 2.0),
                        WHITE,
                    );
                    name(gui, strings, number, state(number), on_screen(at), grown);
                }
            }
        }

        // Where the looked at skill is drawn, which the camera follows.
        let mut looked_at = None;
        let interacting = if controls.pad {
            controls.down(action::INTERACT)
        } else {
            is_mouse_button_down(MouseButton::Left) || is_key_down(KeyCode::E)
        };

        match &mut self.looking {
            Some((number, age)) => {
                let number = *number;

                *age += ticks;

                let ready = *age > 2.0;
                let Some(from) = home(number) else {
                    return;
                };
                let share = (*age / 90.0).min(1.0);
                let eased = 1.0 - 2.0_f32.powf(-10.0 * share);
                let at = from.lerp(ROOM_MIDDLE + LOOKED_AT, eased);
                let grown = elastic(1.0, 2.0, *age, 60.0);

                looked_at = Some(at);

                let open = state(number) == SKILL_OPEN && world.vitals().points > 0;

                gui.rect(
                    Rect::new(0.0, 0.0, size.x, size.y),
                    faded(BLACK, (*age / 10.0).min(1.0) / 1.5),
                );

                if ready && interacting && open {
                    self.held += LEARNING * ticks;

                    if self.held >= 1.0 {
                        gui.play(ui::CHOOSE_SKILL);
                        orders.push(Order::Learn(number));
                        self.held = 0.0;
                        self.looking = None;
                    }
                } else {
                    self.held = (self.held - FORGETTING * ticks).max(0.0);
                }

                let shake = vec2(
                    macroquad::rand::gen_range(-2.0, 2.0),
                    macroquad::rand::gen_range(-2.0, 2.0),
                ) * self.held;

                gui.sprite_ext(
                    SKILL_GLOW_SPRITE,
                    0,
                    on_screen(at),
                    Vec2::splat(grown * UNITS_PER_PIXEL),
                    0.0,
                    faded(WHITE, self.held / 2.0),
                );
                node(
                    gui,
                    number,
                    state(number),
                    on_screen(at + shake),
                    grown,
                    self.held,
                    true,
                );
                name(
                    gui,
                    strings,
                    number,
                    state(number),
                    on_screen(at + shake),
                    grown,
                );

                let text = strings.get(&format!("skillDesc{number}"));

                gui.text(
                    Face::Plain,
                    text,
                    on_screen(at + vec2(75.0, 0.0)),
                    grown / 4.5 * UNITS_PER_PIXEL,
                    Align::Left,
                    CHALK,
                );
            }
            None => {
                let clicked = if controls.pad {
                    controls.pressed(action::INTERACT)
                } else {
                    gui::clicked()
                };

                if clicked {
                    if pointed.is_some() {
                        gui.play(ui::SKILL_VIEW);
                    }

                    self.looking = pointed.map(|number| (number, 0.0));
                }
            }
        }

        self.frames(gui, strings, world, size);

        let mouse = pointer;
        let hovered = looked_at
            .or_else(|| pointed.and_then(home))
            .unwrap_or(mouse);
        let target = ((ROOM_MIDDLE * 2.0 + hovered + mouse * 2.0) / 5.0 / SNAP).round() * SNAP;
        let follow = 1.0 - 0.9_f32.powf(ticks);

        self.camera = Some(camera.lerp(target, follow));
    }

    /// Moves the controller's skill by the directions and says where it is.
    fn walk(&mut self, controls: Controls, shown: &[(u8, Rect)]) -> Vec2 {
        for (direction, right, down) in [
            (action::UP, 0, -1),
            (action::RIGHT, 1, 0),
            (action::DOWN, 0, 1),
            (action::LEFT, -1, 0),
        ] {
            if controls.stepped(direction)
                && self.looking.is_none()
                && let Some(next) = neighbour(self.walked, right, down)
                && shown.iter().any(|&(number, _)| number == next)
            {
                self.walked = next;
            }
        }

        shown
            .iter()
            .find(|&&(number, _)| number == self.walked)
            .or_else(|| shown.first())
            .map_or(ROOM_MIDDLE, |(_, area)| area.center())
    }

    /// The bars above and below the grid with their texts.
    fn frames(&self, gui: &mut Gui<'_>, strings: &Strings, world: &World, size: Vec2) {
        let shown = (self.age / 25.0).min(1.0);
        let looking = f32::from(u8::from(self.looking.is_some()));
        let middle = size.x * 0.5;
        let y = size.y - (16.0 + looking * 16.0) * shown;

        gui.rect(
            Rect::new(0.0, 0.0, size.x, 64.0 * shown),
            faded(BLACK, shown * 0.5),
        );
        gui.text(
            Face::Plain,
            &format!(
                "{}: {}",
                strings.get("uiSkillPoints"),
                world.vitals().points
            ),
            vec2(middle, 32.0 + 16.0 * shown),
            0.5 + shown,
            Align::Centre,
            faded(WHITE, shown),
        );

        let footer = (48.0 + 32.0 * looking) * shown;

        gui.rect(
            Rect::new(0.0, size.y - footer, size.x, footer),
            faded(BLACK, shown * 0.5),
        );

        let select = if self.looking.is_some() {
            "uiLearnSkill"
        } else {
            "uiSelectSkill"
        };
        let glyph = shown * 0.5 + looking * 0.25;
        let text = shown + looking * 0.25;
        let tint = faded(WHITE, shown);

        gui.prompt(
            action::INTERACT,
            vec2(middle - 220.0 - 40.0 * looking, y - 6.0),
            glyph,
            tint,
        );
        gui.text(
            Face::Plain,
            strings.get(select),
            vec2(middle - 172.0 - 40.0 * looking, y + 2.0),
            text,
            Align::Left,
            tint,
        );
        gui.prompt(action::MENU, vec2(middle + 132.0, y - 6.0), glyph, tint);
        gui.text(
            Face::Plain,
            strings.get("uiExit"),
            vec2(middle + 176.0, y + 2.0),
            text,
            Align::Left,
            tint,
        );
    }
}

/// `lit` draws it as learned ones are: those are, and the one looked at.
fn node(gui: &mut Gui<'_>, number: u8, state: i8, at: Vec2, grown: f32, held: f32, lit: bool) {
    let tint = if lit {
        WHITE
    } else {
        Color::from_rgba(128, 128, 128, 128)
    };
    let border = registry::skills()
        .get(usize::from(number))
        .map_or(0, |skill| usize::from(skill.number) / 16);
    let frame = usize::try_from(state).unwrap_or(0);
    let scale = grown * UNITS_PER_PIXEL;

    gui.sprite(BORDERS[border.min(3)], frame, at, scale, tint);
    gui.sprite(SKILL_SPRITE, number.into(), at, scale, tint);

    if held > 0.0 {
        gui.sprite(SKILL_SPRITE, number.into(), at, scale, faded(WHITE, held));
    }
}

fn name(gui: &mut Gui<'_>, strings: &Strings, number: u8, state: i8, at: Vec2, grown: f32) {
    let tint = if state == SKILL_LEARNED {
        YELLOW
    } else {
        CHALK
    };

    gui.text(
        Face::Plain,
        strings.get(&format!("skillName{number}")),
        at + vec2(3.0, 16.0) * grown * UNITS_PER_PIXEL,
        grown / 3.0 * UNITS_PER_PIXEL,
        Align::Centre,
        tint,
    );
}

#[cfg(test)]
mod tests;
