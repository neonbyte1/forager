//! What the local players do with their keys, mice and pads.

use forager_save::config::Secret;
use forager_sim::{Command, TILE, Tool, World, tends};
use macroquad::prelude::*;

use super::screens::Screens;
use crate::Shell;
use crate::gui;
use crate::input::{self, Controls, action};
use crate::interact::use_aimed;
use crate::panels;
use crate::placement::Lens;
use crate::session::{Session, Shown};

/// What the original's stick has to leave before it rolls.
const ROLL_STICK: f32 = 0.1;
const NUMBER_KEYS: [KeyCode; 10] = [
    KeyCode::Key1,
    KeyCode::Key2,
    KeyCode::Key3,
    KeyCode::Key4,
    KeyCode::Key5,
    KeyCode::Key6,
    KeyCode::Key7,
    KeyCode::Key8,
    KeyCode::Key9,
    KeyCode::Key0,
];
const DIRECTIONS: [(usize, Vec2); 4] = [
    (action::UP, Vec2::new(0.0, -1.0)),
    (action::RIGHT, Vec2::new(1.0, 0.0)),
    (action::DOWN, Vec2::new(0.0, 1.0)),
    (action::LEFT, Vec2::new(-1.0, 0.0)),
];

/// The state the local players' input keeps from frame to frame.
pub struct Hands {
    /// Which way each last walked, which is where keys swing.
    headings: [Vec2; 2],
    /// What each would swing at without the mouse.
    pub aims: [Vec2; 2],
    /// Whether the mouse rather than the keys aims for the first.
    pub mouse_aims: bool,
    /// The secret `singleClickAttack` has the first swinging on.
    swinging: bool,
    /// How far directions have moved the ghost being placed from where it is aimed.
    ghost: Vec2,
}

impl Default for Hands {
    fn default() -> Self {
        Self {
            headings: [Vec2::X; 2],
            aims: [Vec2::ZERO; 2],
            mouse_aims: false,
            swinging: false,
            ghost: Vec2::ZERO,
        }
    }
}

/// Whether what the player holds is aimed with the right stick.
fn aimed_by_stick(world: &World, player: &Shown, selected: u8) -> bool {
    matches!(
        world.tool_for(player.position, selected),
        Tool::Bow(_) | Tool::Rod(..) | Tool::Obliterator
    )
}

/// Moves the hotbar on or back by a place.
fn cycle(session: &mut Session, index: usize, at: Vec2, on: bool) {
    let count = session
        .world()
        .hotbar(at)
        .count()
        .min(usize::from(u8::MAX) + 1);

    if count > 0 {
        let now = usize::from(session.selected(index)).min(count - 1);
        let next = if on { now + 1 } else { now + count - 1 } % count;

        session.select(index, next as u8);
    }
}

fn hotbar(session: &mut Session) {
    let places: Vec<Vec2> = session
        .players()
        .iter()
        .filter(|player| player.local)
        .map(|player| player.position)
        .collect();

    if !input::player(0).pad
        && let Some(slot) = (0..)
            .zip(NUMBER_KEYS)
            .find_map(|(slot, key)| is_key_pressed(key).then_some(slot))
    {
        session.select(0, slot);
    }

    let wheel = mouse_wheel().1;

    for (index, &at) in places.iter().enumerate() {
        let controls = input::player(index);
        let rolled = index == 0 && !controls.pad;
        let on = controls.cycles && controls.pressed(action::AFTER) || rolled && wheel < 0.0;
        let back = controls.cycles && controls.pressed(action::BEFORE) || rolled && wheel > 0.0;

        if on || back {
            cycle(session, index, at, on);
        }
    }
}

impl Hands {
    /// What happens at once: menus, using things, droids, the hotbar and rolls.
    pub fn act(&mut self, session: &mut Session, screens: &mut Screens) {
        let local = session.local_players();
        let shown = session.players();
        let drawing = |index: usize| {
            shown
                .iter()
                .filter(|player| player.local)
                .nth(index)
                .is_some_and(|player| player.draw > 0)
        };

        for (index, aim) in self.aims.into_iter().enumerate().take(local) {
            let controls = input::player(index);
            let drawn = drawing(index);
            let right = index == 0 && !controls.pad && is_mouse_button_pressed(MouseButton::Right);

            if controls.pressed(action::MENU) {
                // The second player's key opens and shuts their own menu.
                let own = screens.menu.as_ref().is_some_and(|menu| menu.player == 1);

                if index == 1 && own {
                    screens.menu = None;
                } else if index == 0 || screens.menu.is_none() {
                    screens.escape(index);
                }
            }

            // The right button and `B` let go of a drawn bow.
            if drawn && (controls.pressed(action::CANCEL) || right) {
                session.slacken(index);
            }

            let used = controls.pressed(action::INTERACT) || right && !drawn;

            if used {
                if !screens.busy(index) {
                    use_aimed(session, screens, index, aim);
                } else if !controls.pad {
                    // A pad presses what its cursor is on; `B` closes for it.
                    close_by_use(screens, index);
                }
            }
        }

        if is_key_pressed(KeyCode::R) {
            let structure = screens.craft.as_ref().map(|open| open.station).or_else(|| {
                session
                    .aimed_at(0, self.aims[0])
                    .filter(|object| tends(object))
                    .map(|object| object.id)
            });

            if let Some(structure) = structure {
                session.toggle_droid(0, structure);
            }
        }

        if screens.pointing() || screens.showing {
            return;
        }

        hotbar(session);

        for (index, player) in session
            .players()
            .iter()
            .filter(|player| player.local)
            .enumerate()
        {
            let controls = input::player(index);
            // The right stick rolls, unless it is what aims the weapon held.
            let flicked = (controls.right.abs().max_element() > ROLL_STICK
                && !aimed_by_stick(session.world(), player, session.selected(index)))
            .then_some(controls.right);

            if flicked.is_some() || controls.pressed(action::DODGE) {
                session.roll(index, flicked);
            }
        }
    }

    /// The commands of the local players. `mouse` is where the first player points,
    /// and `on_bar` whether that is the hotbar.
    pub fn commands(
        &mut self,
        session: &Session,
        screens: &Screens,
        shell: &Shell,
        shown: &[Shown],
        mouse: Option<Vec2>,
        on_bar: bool,
    ) -> Vec<Command> {
        let single_click = shell.settings.secrets.on(Secret::SingleClickAttack);
        let mut commands = Vec::with_capacity(session.local_players());

        let hands = self.headings.iter_mut().zip(&mut self.aims);

        for (index, (heading, aim)) in hands.take(session.local_players()).enumerate() {
            let controls = input::player(index);
            let placing = screens.placing.as_ref().is_some_and(|(_, by)| *by == index);
            let direction = controls.direction();

            // While placing, the directions move the ghost and not the aim.
            if direction != Vec2::ZERO && !placing {
                *heading = direction.normalize();
            }

            if let Some(player) = shown.iter().filter(|player| player.local).nth(index) {
                let stick = controls.pad
                    && controls.right != Vec2::ZERO
                    && aimed_by_stick(session.world(), player, session.selected(index));
                let way = if stick {
                    controls.right.normalize()
                } else {
                    *heading
                };

                *aim = player.position + way * TILE;
            }

            // The mouse belongs to the first player.
            if let Some(mouse) = mouse.filter(|_| index == 0) {
                *aim = mouse;
            }

            // Somebody at a menu stands still.
            if screens.busy(index) {
                commands.push(Command::default());

                continue;
            }

            if index == 0 && single_click && !screens.pointing() {
                self.swinging ^= controls.pressed(action::ATTACK);
            }

            let clicked = !controls.by_mouse(action::ATTACK) || !screens.pointing() && !on_bar;
            let held = controls.down(action::ATTACK) && clicked
                || controls.pad && controls.down(action::RIGHT_TRIGGER)
                || index == 0 && single_click && self.swinging;

            commands.push(Command {
                direction,
                swing: held.then_some(*aim),
                pointer: mouse.filter(|_| index == 0),
            });
        }

        commands
    }

    /// Whether the mouse aims: once it is moved or pressed, until keys are walked
    /// with; never with a pad.
    pub fn watch_mouse(&mut self) {
        let first = input::player(0);

        if mouse_delta_position() != Vec2::ZERO || is_mouse_button_down(MouseButton::Left) {
            self.mouse_aims = true;
        }

        if first.direction() != Vec2::ZERO && !is_mouse_button_down(MouseButton::Left) {
            self.mouse_aims = false;
        }

        if first.pad {
            self.mouse_aims = false;
        }
    }

    /// Where the ghost of player `by` points, and whether they put it down.
    pub fn place(&mut self, by: usize, lens: Lens) -> (Vec2, bool) {
        let controls: Controls = input::player(by);

        if by == 0 && !controls.pad && mouse_delta_position() != Vec2::ZERO {
            self.mouse_aims = true;
        }

        let pointed = by == 0 && self.mouse_aims;

        for (direction, way) in DIRECTIONS {
            if controls.stepped(direction) {
                self.ghost += way * TILE;
            }
        }

        let at = if pointed {
            lens.in_world(gui::mouse())
        } else {
            self.aims[by] + self.ghost
        };
        let confirmed = controls.pressed(action::INTERACT)
            || controls.pad && controls.pressed(action::ATTACK)
            || by == 0 && !controls.pad && is_mouse_button_pressed(MouseButton::Left);

        (at, confirmed)
    }

    /// Puts the ghost back where it is aimed.
    pub fn drop_ghost(&mut self) {
        self.ghost = Vec2::ZERO;
    }
}

/// E at a screen that it opened closes it again.
fn close_by_use(screens: &mut Screens, index: usize) {
    if screens
        .craft
        .as_ref()
        .is_some_and(|craft| craft.player == index)
    {
        screens.craft = None;
    } else if screens.panel.as_ref().is_some_and(|panel| {
        panel.player == index
            && !matches!(
                panel.screen,
                panels::Screen::Orb | panels::Screen::Slots { .. }
            )
    }) {
        screens.panel = None;
    } else if index == 0 {
        screens.boons = None;
        screens.offering = None;
    }
}
