//! The original's codes of keys, mouse buttons, pad buttons and axes, what they
//! are here, and the frame of each in the glyph sprites.

use gilrs::{Axis, Button};
use macroquad::prelude::{KeyCode, MouseButton};

/// `vk_shift`, `vk_control` and `vk_enter`, which two keys answer to.
const SHIFT: i32 = 16;
const CONTROL: i32 = 17;
const ENTER: i32 = 13;
const SUPER: i32 = 91;

/// The mouse buttons, as `mb_left`, `mb_right` and `mb_middle`.
const MOUSE: [(i32, MouseButton); 3] = [
    (1, MouseButton::Left),
    (2, MouseButton::Right),
    (3, MouseButton::Middle),
];

#[rustfmt::skip]
const KEYS: [(i32, KeyCode); 83] = [
    (48, KeyCode::Key0), (49, KeyCode::Key1), (50, KeyCode::Key2), (51, KeyCode::Key3),
    (52, KeyCode::Key4), (53, KeyCode::Key5), (54, KeyCode::Key6), (55, KeyCode::Key7),
    (56, KeyCode::Key8), (57, KeyCode::Key9),
    (65, KeyCode::A), (66, KeyCode::B), (67, KeyCode::C), (68, KeyCode::D), (69, KeyCode::E),
    (70, KeyCode::F), (71, KeyCode::G), (72, KeyCode::H), (73, KeyCode::I), (74, KeyCode::J),
    (75, KeyCode::K), (76, KeyCode::L), (77, KeyCode::M), (78, KeyCode::N), (79, KeyCode::O),
    (80, KeyCode::P), (81, KeyCode::Q), (82, KeyCode::R), (83, KeyCode::S), (84, KeyCode::T),
    (85, KeyCode::U), (86, KeyCode::V), (87, KeyCode::W), (88, KeyCode::X), (89, KeyCode::Y),
    (90, KeyCode::Z),
    (8, KeyCode::Backspace), (9, KeyCode::Tab), (ENTER, KeyCode::Enter),
    (ENTER, KeyCode::KpEnter), (SHIFT, KeyCode::LeftShift), (SHIFT, KeyCode::RightShift),
    (CONTROL, KeyCode::LeftControl), (CONTROL, KeyCode::RightControl),
    (20, KeyCode::CapsLock), (27, KeyCode::Escape), (32, KeyCode::Space),
    (33, KeyCode::PageUp), (34, KeyCode::PageDown), (35, KeyCode::End), (36, KeyCode::Home),
    (37, KeyCode::Left), (38, KeyCode::Up), (39, KeyCode::Right), (40, KeyCode::Down),
    (45, KeyCode::Insert), (46, KeyCode::Delete), (SUPER, KeyCode::LeftSuper),
    (SUPER, KeyCode::RightSuper), (106, KeyCode::KpMultiply), (107, KeyCode::KpAdd),
    (112, KeyCode::F1), (113, KeyCode::F2), (114, KeyCode::F3), (115, KeyCode::F4),
    (116, KeyCode::F5), (117, KeyCode::F6), (118, KeyCode::F7), (119, KeyCode::F8),
    (120, KeyCode::F9), (121, KeyCode::F10), (122, KeyCode::F11), (123, KeyCode::F12),
    (144, KeyCode::NumLock), (164, KeyCode::LeftAlt), (186, KeyCode::Semicolon),
    (187, KeyCode::Equal), (188, KeyCode::Comma), (190, KeyCode::Period),
    (191, KeyCode::Slash), (192, KeyCode::GraveAccent), (219, KeyCode::LeftBracket),
    (220, KeyCode::Backslash),
];
/// `]`, `'` and our own codes for one side of a modifier, which two players at one
/// keyboard share out.
const MORE_KEYS: [(i32, KeyCode); 5] = [
    (221, KeyCode::RightBracket),
    (222, KeyCode::Apostrophe),
    (-160, KeyCode::LeftShift),
    (-161, KeyCode::RightShift),
    (-163, KeyCode::RightControl),
];

/// `global.v5da`: what can be bound, in the order of the keyboard glyphs' frames.
#[rustfmt::skip]
pub const BINDABLE_KEYS: [i32; 89] = [
    48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 121, 122, 123, 65, 164, 40, 37, 39, 38, 106,
    66, 8, 219, 221, 67, 20, 17, 68, 46, 69, 35, 13, 13, 27, 70, 112, 113, 114, 115, 116,
    117, 118, 119, 120, 121, 122, 123, 71, 72, 36, 73, 45, 74, 75, 76, 77, 188, 190, 187, 78,
    144, 79, 80, 34, 33, 187, 107, 81, 191, 222, 82, 83, 186, 16, 220, 32, 84, 9, 192, 85,
    86, 87, 91, 88, 89, 90, 1, 3, 2,
];
/// `global.vdb`: the same for a pad, after nothing.
pub const BINDABLE_PAD: [i32; 17] = [
    0, 32781, 32784, 32782, 32783, 32779, 32780, 32769, 32770, 32771, 32772, 32773, 32774, 32775,
    32776, 32777, 32778,
];
/// What a glyph of no key shows.
const NO_KEY_FRAME: usize = 89;
const NO_BUTTON_FRAME: usize = 17;

const BUTTONS: [(i32, Button); 16] = [
    (32769, Button::South),
    (32770, Button::East),
    (32771, Button::West),
    (32772, Button::North),
    (32773, Button::LeftTrigger),
    (32774, Button::RightTrigger),
    (32775, Button::LeftTrigger2),
    (32776, Button::RightTrigger2),
    (32777, Button::Select),
    (32778, Button::Start),
    (32779, Button::LeftThumb),
    (32780, Button::RightThumb),
    (32781, Button::DPadUp),
    (32782, Button::DPadDown),
    (32783, Button::DPadLeft),
    (32784, Button::DPadRight),
];
/// The axes, and the frames of each one's negative and positive glyph.
const AXES: [(i32, Axis, [usize; 2]); 4] = [
    (32785, Axis::LeftStickX, [19, 21]),
    (32786, Axis::LeftStickY, [20, 18]),
    (32787, Axis::RightStickX, [23, 25]),
    (32788, Axis::RightStickY, [24, 22]),
];

/// The buttons a code stands for.
pub fn button(code: i32) -> Option<Button> {
    BUTTONS
        .iter()
        .find_map(|&(held, button)| (held == code).then_some(button))
}

pub fn buttons() -> impl Iterator<Item = (i32, Button)> {
    BUTTONS.into_iter()
}

/// The axis and direction (-1 or 1) of a stick code, in the original's sense:
/// down and right are positive.
pub fn stick(code: i32) -> Option<(Axis, f32)> {
    AXES.iter().find_map(|&(axis_code, axis, _)| {
        (code.abs() == axis_code).then_some((axis, code.signum() as f32))
    })
}

/// The stick codes with their axes.
pub fn sticks() -> impl Iterator<Item = (i32, Axis)> {
    AXES.into_iter().map(|(code, axis, _)| (code, axis))
}

/// The keys that answer to a code.
pub fn keys(code: i32) -> impl Iterator<Item = KeyCode> {
    KEYS.into_iter()
        .chain(MORE_KEYS)
        .filter(move |&(held, _)| held == code)
        .map(|(_, key)| key)
}

/// The code of a key, if the original has one.
pub fn code_of(key: KeyCode) -> Option<i32> {
    KEYS.into_iter()
        .chain(MORE_KEYS)
        .find_map(|(code, held)| (held == key).then_some(code))
}

pub fn mouse(code: i32) -> Option<MouseButton> {
    MOUSE
        .iter()
        .find_map(|&(held, button)| (held == code).then_some(button))
}

pub fn mouse_buttons() -> impl Iterator<Item = (i32, MouseButton)> {
    // The order the original looks in.
    [MOUSE[0], MOUSE[2], MOUSE[1]].into_iter()
}

/// The frame of `sprGlyphsKeyboardNew` for a key or mouse code.
pub fn key_frame(code: i32) -> usize {
    BINDABLE_KEYS
        .iter()
        .position(|&held| held == code)
        .unwrap_or(NO_KEY_FRAME)
}

/// The frame of the pad glyph sprites for a button or stick code.
pub fn pad_frame(code: i32) -> usize {
    if let Some(&(_, _, frames)) = AXES.iter().find(|&&(axis, ..)| axis == code.abs()) {
        return frames[usize::from(code > 0)];
    }

    BINDABLE_PAD
        .iter()
        .position(|&held| held == code && code != 0)
        .unwrap_or(NO_BUTTON_FRAME)
}
