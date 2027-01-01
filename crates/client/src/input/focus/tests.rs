use macroquad::prelude::*;

use super::{settle, step};

/// Two rows of three places, 100 apart, and one far to the right.
fn grid() -> Vec<Rect> {
    let mut spots: Vec<Rect> = (0..6)
        .map(|place| {
            Rect::new(
                (place % 3) as f32 * 100.0,
                (place / 3) as f32 * 100.0,
                80.0,
                80.0,
            )
        })
        .collect();

    spots.push(Rect::new(900.0, 0.0, 80.0, 80.0));

    spots
}

#[test]
fn a_step_goes_to_the_neighbour_in_that_direction() {
    let spots = grid();
    // Anywhere on the first place counts as its middle.
    let first = vec2(5.0, 70.0);

    assert_eq!(step(&spots, &[], first, Vec2::X), Some(vec2(140.0, 40.0)));
    assert_eq!(step(&spots, &[], first, Vec2::Y), Some(vec2(40.0, 140.0)));
    // Past an edge the row or the column goes round.
    assert_eq!(step(&spots, &[], first, -Vec2::X), Some(vec2(940.0, 40.0)));
    assert_eq!(step(&spots, &[], first, -Vec2::Y), Some(vec2(40.0, 140.0)));
    assert_eq!(
        step(&spots, &[], vec2(240.0, 40.0), Vec2::X),
        Some(vec2(940.0, 40.0))
    );
}

#[test]
fn a_cursor_on_nothing_settles_on_the_nearest_place() {
    let spots = grid();

    assert_eq!(settle(&spots, vec2(40.0, 40.0)), None);
    assert_eq!(settle(&spots, vec2(90.0, 150.0)), Some(vec2(40.0, 140.0)));
    assert_eq!(settle(&[], vec2(90.0, 150.0)), None);
    assert_eq!(step(&[], &[], Vec2::ZERO, Vec2::X), None);
}

#[test]
fn a_screen_can_send_a_step_elsewhere() {
    let spots = grid();
    let routes = [(spots[0], Vec2::X, spots[4])];

    assert_eq!(
        step(&spots, &routes, vec2(5.0, 70.0), Vec2::X),
        Some(vec2(140.0, 140.0))
    );
    // Only that way from only there.
    assert_eq!(
        step(&spots, &routes, vec2(5.0, 70.0), Vec2::Y),
        Some(vec2(40.0, 140.0))
    );
    assert_eq!(
        step(&spots, &routes, vec2(140.0, 40.0), Vec2::X),
        Some(vec2(240.0, 40.0))
    );
    // A route from nowhere under the cursor is not followed.
    assert_eq!(
        step(&spots, &routes, vec2(500.0, 500.0), Vec2::X),
        Some(vec2(940.0, 40.0))
    );
}
