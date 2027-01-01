//! Which of the original's actions a device holds down, and who plays with what.

use forager_save::config::{ACTIONS, Bindings, UNBOUND};

/// The places of the actions in the bindings.
pub mod action {
    pub const UP: usize = 1;
    pub const RIGHT: usize = 2;
    pub const DOWN: usize = 3;
    pub const LEFT: usize = 4;
    /// The right mouse button and `B`: lets go of a drawn bow.
    pub const CANCEL: usize = 8;
    pub const ATTACK: usize = 9;
    pub const MISC: usize = 10;
    /// The tab, and the hotbar place, before and after.
    pub const BEFORE: usize = 11;
    pub const AFTER: usize = 12;
    pub const RIGHT_TRIGGER: usize = 14;
    pub const DODGE: usize = 17;
    pub const INTERACT: usize = 18;
    pub const MENU: usize = 19;
}

/// A bit for every action.
pub type Held = u32;

pub const fn bit(action: usize) -> Held {
    1 << action
}

/// The part of a keyboard a local player has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// All of it, as bound.
    Whole,
    /// The first of two at one keyboard: the primary keys, the mouse, Space for
    /// the item in hand and left Shift to roll.
    Letters,
    /// The second: arrows and the keys around them.
    Arrows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Keys(Layout),
    /// By place among the connected pads.
    Pad(usize),
}

/// Keys the two at one keyboard share out, by the original's codes.
const SPACE: i32 = 32;
const SHIFT_LEFT_ONLY: i32 = -160;
const SHIFT_RIGHT_ONLY: i32 = -161;
const CONTROL_RIGHT_ONLY: i32 = -163;
const ARROW_KEYS: [(usize, i32); 10] = [
    (action::UP, 38),
    (action::RIGHT, 39),
    (action::DOWN, 40),
    (action::LEFT, 37),
    (action::ATTACK, 13),
    (action::DODGE, SHIFT_RIGHT_ONLY),
    (action::INTERACT, CONTROL_RIGHT_ONLY),
    (action::MENU, 191),
    (action::BEFORE, 188),
    (action::AFTER, 190),
];

/// The codes that hold `action` down for a player of `source`.
pub fn codes(bindings: &Bindings, source: Source, action: usize) -> [i32; 2] {
    match source {
        Source::Pad(_) | Source::Keys(Layout::Whole) => bindings[action],
        Source::Keys(Layout::Letters) => match action {
            action::ATTACK => [bindings[action][0], SPACE],
            action::DODGE => [SHIFT_LEFT_ONLY, UNBOUND],
            _ => [bindings[action][0], UNBOUND],
        },
        Source::Keys(Layout::Arrows) => [
            ARROW_KEYS
                .iter()
                .find_map(|&(held, code)| (held == action).then_some(code))
                .unwrap_or(UNBOUND),
            UNBOUND,
        ],
    }
}

/// The actions of which `down` says a code is held.
pub fn held(bindings: &Bindings, source: Source, down: impl Fn(i32) -> bool) -> Held {
    (0..ACTIONS)
        .filter(|&action| {
            codes(bindings, source, action)
                .into_iter()
                .any(|code| code != UNBOUND && down(code))
        })
        .fold(0, |held, action| held | bit(action))
}

/// Who plays with what: the first as the option says, the second with what is
/// left.
pub fn assign(controller: bool, pads: usize, players: usize) -> [Source; 2] {
    let shared = players > 1;

    if controller && pads > 0 {
        let second = if pads > 1 {
            Source::Pad(1)
        } else {
            Source::Keys(Layout::Whole)
        };

        [Source::Pad(0), second]
    } else if shared && pads > 0 {
        [Source::Keys(Layout::Whole), Source::Pad(0)]
    } else if shared {
        [Source::Keys(Layout::Letters), Source::Keys(Layout::Arrows)]
    } else {
        [Source::Keys(Layout::Whole), Source::Keys(Layout::Arrows)]
    }
}

#[cfg(test)]
mod tests;
