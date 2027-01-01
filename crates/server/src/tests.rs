use forager_sim::{Character, Command, Map, TICK, vec2};

use super::{MAX_CATCH_UP, Server};

#[test]
fn only_whole_ticks_are_simulated() {
    let mut server = Server::new(Map::open(vec2(100.0, 100.0)));
    let id = server.join(vec2(10.0, 10.0));

    server.set_input(id, walk(1.0, 0.0));
    server.advance(TICK * 0.6);
    assert_eq!(server.world().player(id).unwrap().position.x, 10.0);

    server.advance(TICK * 0.6);
    assert!((server.world().player(id).unwrap().position.x - (10.0 + speed())).abs() < 1e-4);
}

#[test]
fn a_long_stall_is_capped() {
    let mut server = Server::new(Map::open(vec2(1000.0, 100.0)));
    let id = server.join(vec2(10.0, 10.0));

    server.set_input(id, walk(1.0, 0.0));
    server.advance(60.0);

    assert!(
        server.world().player(id).unwrap().position.x
            <= 10.0 + speed() * MAX_CATCH_UP / TICK + 1e-3
    );
}

#[test]
fn input_that_is_not_finite_is_ignored() {
    let mut server = Server::new(Map::open(vec2(100.0, 100.0)));
    let id = server.join(vec2(10.0, 10.0));

    server.set_input(id, walk(f32::NAN, 1.0));
    server.advance(TICK);

    assert_eq!(
        server.world().player(id).unwrap().position,
        vec2(10.0, 10.0)
    );
}

#[test]
fn a_screen_faster_than_the_ticks_sees_even_steps() {
    let mut server = Server::new(Map::open(vec2(100.0, 100.0)));
    let id = server.join(vec2(10.0, 10.0));
    let half_step = speed() * 0.5;

    server.set_input(id, walk(1.0, 0.0));
    server.advance(TICK);

    let mut before = server.shown_position(id).unwrap().x;

    for _ in 0..8 {
        server.advance(TICK * 0.5);

        let shown = server.shown_position(id).unwrap().x;

        assert!(
            (shown - before - half_step).abs() < 1e-3,
            "{}",
            shown - before
        );
        before = shown;
    }
}

/// Pixels per tick of a new character.
fn speed() -> f32 {
    Character::default().max_speed
}

fn walk(x: f32, y: f32) -> Command {
    Command {
        direction: vec2(x, y),
        swing: None,
    }
}
