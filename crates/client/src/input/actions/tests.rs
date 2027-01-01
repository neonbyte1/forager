use forager_save::config::{Device, default_bindings};

use super::{Layout, Source, action, assign, bit, held};

const W: i32 = 87;
const UP_ARROW: i32 = 38;
const SPACE: i32 = 32;
const LEFT_MOUSE: i32 = 1;
const PAD_A: i32 = 32769;
const STICK_UP: i32 = -32786;

fn keyboard(layout: Layout, code: i32) -> u32 {
    held(
        &default_bindings(Device::Keyboard),
        Source::Keys(layout),
        |held| held == code,
    )
}

#[test]
fn a_whole_keyboard_answers_to_both_bindings() {
    for code in [W, UP_ARROW] {
        assert_eq!(keyboard(Layout::Whole, code), bit(action::UP));
    }

    assert_eq!(keyboard(Layout::Whole, SPACE), bit(action::DODGE));
    assert_ne!(keyboard(Layout::Whole, LEFT_MOUSE) & bit(action::ATTACK), 0);
}

#[test]
fn two_at_one_keyboard_do_not_answer_to_each_others_keys() {
    assert_eq!(keyboard(Layout::Letters, UP_ARROW), 0);
    assert_eq!(keyboard(Layout::Arrows, W), 0);
    assert_eq!(keyboard(Layout::Arrows, LEFT_MOUSE), 0);
    // Space is the first player's hand there, not the roll.
    assert_eq!(keyboard(Layout::Letters, SPACE), bit(action::ATTACK));
    assert_eq!(keyboard(Layout::Arrows, UP_ARROW), bit(action::UP));
}

#[test]
fn a_pad_holds_what_its_buttons_and_sticks_are_bound_to() {
    let bindings = default_bindings(Device::Gamepad);
    let pressed = |code: i32| held(&bindings, Source::Pad(0), |held| held == code);

    assert_eq!(pressed(STICK_UP), bit(action::UP));
    assert_ne!(pressed(PAD_A) & bit(action::INTERACT), 0);
    assert_eq!(pressed(W), 0);
}

#[test]
fn the_second_player_gets_what_the_first_does_not_use() {
    let whole = Source::Keys(Layout::Whole);

    assert_eq!(assign(true, 2, 2), [Source::Pad(0), Source::Pad(1)]);
    assert_eq!(assign(true, 1, 2), [Source::Pad(0), whole]);
    assert_eq!(assign(false, 1, 2), [whole, Source::Pad(0)]);
    assert_eq!(
        assign(false, 0, 2),
        [Source::Keys(Layout::Letters), Source::Keys(Layout::Arrows)]
    );
    // A controller asked for and gone.
    assert_eq!(assign(true, 0, 1)[0], whole);
    assert_eq!(assign(false, 2, 1)[0], whole);
}
