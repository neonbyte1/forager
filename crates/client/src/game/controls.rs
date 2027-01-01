//! What the local players press: the first has the mouse and `WASD`, the second,
//! if there is one, the arrows.

use forager_sim::{Command, TILE, tends};
use macroquad::prelude::*;

use super::screens::Screens;
use crate::interact::use_aimed;
use crate::session::{Session, Shown};

/// Keys in the order up, left, down and right.
type Keys = [KeyCode; 4];

const LETTERS: Keys = [KeyCode::W, KeyCode::A, KeyCode::S, KeyCode::D];
const ARROWS: Keys = [KeyCode::Up, KeyCode::Left, KeyCode::Down, KeyCode::Right];
/// The keys of the first places of the hotbar.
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

/// The state the local players' input keeps from frame to frame.
pub struct Hands {
    /// Which way each last walked, which is where keys swing.
    headings: [Vec2; 2],
    /// What each would swing at without the mouse.
    pub aims: [Vec2; 2],
    /// Whether the mouse rather than the keys aims for the first.
    pub mouse_aims: bool,
}

impl Default for Hands {
    fn default() -> Self {
        Self {
            headings: [Vec2::X; 2],
            aims: [Vec2::ZERO; 2],
            mouse_aims: false,
        }
    }
}

/// The direction held on any of `keysets`.
fn direction(keysets: &[Keys]) -> Vec2 {
    let held = |direction: usize| {
        let down = keysets.iter().any(|keys| is_key_down(keys[direction]));

        f32::from(u8::from(down))
    };
    let [up, left, down, right] = std::array::from_fn(held);

    vec2(right - left, down - up)
}

/// Number keys and the wheel for the first player, comma and period for the second.
fn hotbar(session: &mut Session) {
    let places: Vec<Vec2> = session
        .players()
        .iter()
        .filter(|player| player.local)
        .map(|player| player.position)
        .collect();

    if let Some(slot) = (0..)
        .zip(NUMBER_KEYS)
        .find_map(|(slot, key)| is_key_pressed(key).then_some(slot))
    {
        session.select(0, slot);
    }

    let wheel = mouse_wheel().1;
    let steps = [
        (wheel < 0.0, wheel > 0.0),
        (
            is_key_pressed(KeyCode::Period),
            is_key_pressed(KeyCode::Comma),
        ),
    ];

    for (index, ((on, back), at)) in steps.into_iter().zip(places).enumerate() {
        let count = session
            .world()
            .hotbar(at)
            .count()
            .min(usize::from(u8::MAX) + 1);

        if (on || back) && count > 0 {
            let now = usize::from(session.selected(index)).min(count - 1);
            let next = if on { now + 1 } else { now + count - 1 } % count;

            session.select(index, next as u8);
        }
    }
}

impl Hands {
    /// What happens at once: screens, using things, droids, the hotbar and rolls.
    /// `true` if the game is to be left.
    pub fn act(&mut self, session: &mut Session, screens: &mut Screens) -> bool {
        // Closes what is open first.
        let leaves = is_key_pressed(KeyCode::Escape) && screens.escape();

        if (is_key_pressed(KeyCode::E) || is_mouse_button_pressed(MouseButton::Right))
            && !close_by_use(screens)
            && !screens.busy(0)
        {
            use_aimed(session, screens, 0, self.aims[0]);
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
            return leaves;
        }

        hotbar(session);

        let rolls: &[&[KeyCode]] = if session.local_players() > 1 {
            &[&[KeyCode::LeftShift], &[KeyCode::RightShift]]
        } else {
            &[&[KeyCode::LeftShift, KeyCode::RightShift]]
        };

        for (index, keys) in rolls.iter().enumerate() {
            if keys.iter().any(|&key| is_key_pressed(key)) {
                session.roll(index, None);
            }
        }

        leaves
    }

    /// The commands of the local players. `mouse` is where the first player points.
    pub fn commands(
        &mut self,
        session: &Session,
        screens: &Screens,
        shown: &[Shown],
        mouse: Option<Vec2>,
    ) -> Vec<Command> {
        let controls: &[(&[Keys], KeyCode)] = if session.local_players() > 1 {
            &[(&[LETTERS], KeyCode::Space), (&[ARROWS], KeyCode::Enter)]
        } else {
            &[(&[LETTERS, ARROWS], KeyCode::Space)]
        };
        let hands = self.headings.iter_mut().zip(&mut self.aims);
        let mut commands = Vec::with_capacity(controls.len());

        for (index, (&(keys, button), (heading, aim))) in controls.iter().zip(hands).enumerate() {
            let direction = direction(keys);

            if direction != Vec2::ZERO {
                *heading = direction.normalize();
            }

            if let Some(player) = shown.iter().filter(|player| player.local).nth(index) {
                *aim = player.position + *heading * TILE;
            }

            // The mouse belongs to the first player.
            if let Some(mouse) = mouse.filter(|_| index == 0) {
                *aim = mouse;
            }

            // Somebody at a screen stands still.
            if screens.busy(index) {
                commands.push(Command::default());

                continue;
            }

            let held = is_key_down(button) || index == 0 && is_mouse_button_down(MouseButton::Left);

            commands.push(Command {
                direction,
                swing: held.then_some(*aim),
                pointer: mouse.filter(|_| index == 0),
            });
        }

        commands
    }

    /// Whether the mouse aims: once it is moved or pressed, until keys are walked
    /// with.
    pub fn watch_mouse(&mut self) {
        let walking = direction(&[LETTERS, ARROWS]) != Vec2::ZERO;

        if mouse_delta_position() != Vec2::ZERO || is_mouse_button_down(MouseButton::Left) {
            self.mouse_aims = true;
        }

        if walking && !is_mouse_button_down(MouseButton::Left) {
            self.mouse_aims = false;
        }
    }
}

/// E at a screen that it opened closes it again. Says whether one was open.
fn close_by_use(screens: &mut Screens) -> bool {
    let craft = screens.craft.take().is_some();
    let boons = screens.boons.take().is_some();
    let offering = screens.offering.take().is_some();

    craft || boons || offering
}
