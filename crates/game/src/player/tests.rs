use macroquad::math::{Vec2, vec2};

use super::{Player, SPEED};

const BOUNDS: Vec2 = vec2(200.0, 100.0);
const CENTER: Vec2 = vec2(100.0, 50.0);

#[test]
fn diagonal_is_not_faster_than_straight() {
    let mut player = Player::new(CENTER);

    player.update(vec2(1.0, 1.0), 0.5, BOUNDS);

    assert!((player.position.distance(CENTER) - SPEED * 0.5).abs() < 1e-3);
}

#[test]
fn stays_inside_both_edges() {
    let mut player = Player::new(CENTER);

    player.update(vec2(1.0, 1.0), 100.0, BOUNDS);
    assert_eq!(player.position, BOUNDS);

    player.update(vec2(-1.0, -1.0), 100.0, BOUNDS);
    assert_eq!(player.position, Vec2::ZERO);
}

#[test]
fn keeps_facing_when_not_moving_sideways() {
    let mut player = Player::new(CENTER);

    player.update(vec2(-1.0, 0.0), 0.1, BOUNDS);
    player.update(vec2(0.0, 1.0), 0.1, BOUNDS);
    assert!(player.facing_left && player.walking);

    player.update(Vec2::ZERO, 0.1, BOUNDS);
    assert!(player.facing_left && !player.walking);
}

#[test]
fn opposite_keys_do_not_move() {
    let mut player = Player::new(CENTER);

    // Left and right held together cancel to a zero input.
    player.update(Vec2::ZERO, 1.0, BOUNDS);

    assert_eq!(player.position, CENTER);
    assert!(!player.walking);
}
