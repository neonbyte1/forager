use macroquad::prelude::*;

use super::placed;

const VIEW: Rect = Rect {
    x: 0.0,
    y: 0.0,
    w: 200.0,
    h: 150.0,
};
/// A building anchored at the middle of its base.
const ORIGIN: Vec2 = vec2(40.0, 70.0);
const SIZE: Vec2 = vec2(80.0, 80.0);

#[test]
fn a_sprite_anchored_off_screen_can_still_be_visible() {
    let anchor = vec2(100.0, VIEW.h + 30.0);

    assert!(!VIEW.contains(anchor));
    assert!(placed(ORIGIN, SIZE, anchor, false).overlaps(&VIEW));
}

#[test]
fn a_sprite_wholly_off_screen_is_not_visible() {
    let anchor = vec2(100.0, VIEW.h + ORIGIN.y + 1.0);

    assert!(!placed(ORIGIN, SIZE, anchor, false).overlaps(&VIEW));
}

#[test]
fn flipping_mirrors_around_the_origin() {
    let origin = vec2(8.0, 15.0);
    let size = vec2(15.0, 20.0);
    let at = vec2(50.0, 50.0);

    assert_eq!(placed(origin, size, at, false).x, 42.0);
    assert_eq!(placed(origin, size, at, true).x, 43.0);
}
