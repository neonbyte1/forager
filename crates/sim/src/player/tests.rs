use glam::{Vec2, vec2};

use super::{Pace, Player};

const CENTER: Vec2 = vec2(100.0, 50.0);
const PACE: Pace = Pace {
    max_speed: 1.005,
    acceleration: 0.15,
    friction: 0.15,
};

fn walk(player: &mut Player, input: Vec2, ticks: u32) {
    for _ in 0..ticks {
        player.accelerate(input, PACE);
        player.travel(|_, _| true);
    }
}

#[test]
fn any_started_pixel_of_speed_counts() {
    let mut player = Player::new(CENTER);

    // Still speeding up: a fraction of a pixel is one pixel.
    walk(&mut player, Vec2::X, 1);
    assert_eq!(player.position, CENTER + vec2(1.0, 0.0));

    walk(&mut player, Vec2::X, 10);

    let before = player.position;

    walk(&mut player, Vec2::X, 1);
    assert_eq!(player.position - before, vec2(2.0, 0.0));
}

#[test]
fn diagonal_walks_both_axes_at_full_speed() {
    let mut player = Player::new(CENTER);

    walk(&mut player, Vec2::ONE, 20);

    assert_eq!(player.velocity, Vec2::splat(PACE.max_speed));
}

#[test]
fn friction_stops_and_turning_brakes_first() {
    let mut player = Player::new(CENTER);

    walk(&mut player, Vec2::X, 20);
    player.accelerate(Vec2::ZERO, PACE);
    assert!((player.velocity.x - (1.005 - 0.15)).abs() < 1e-5);

    player.accelerate(-Vec2::X, PACE);
    // Friction and acceleration both work against the old way.
    assert!((player.velocity.x - (1.005 - 0.45)).abs() < 1e-5);

    walk(&mut player, Vec2::ZERO, 20);
    assert_eq!(player.velocity, Vec2::ZERO);
}

#[test]
fn slips_round_a_corner_and_stops_at_a_wall() {
    let mut player = Player::new(CENTER);

    player.velocity = vec2(1.0, 0.0);
    // The way ahead is shut, but free a little higher.
    player.travel(|from, to| to.y < from.y);
    assert_eq!(player.position, CENTER - Vec2::Y);
    assert_eq!(player.velocity, Vec2::ZERO);

    player.velocity = vec2(1.0, 0.0);
    player.travel(|_, _| false);
    assert_eq!(player.position, CENTER - Vec2::Y);
    assert_eq!(player.velocity, Vec2::ZERO);
}

#[test]
fn keeps_facing_when_not_moving_sideways() {
    let mut player = Player::new(CENTER);

    walk(&mut player, -Vec2::X, 1);
    walk(&mut player, Vec2::Y, 1);
    assert!(player.facing_left && player.walking);

    walk(&mut player, Vec2::ZERO, 1);
    assert!(player.facing_left && !player.walking);
}
