use forager_sim::{SPEED, TICK, vec2};

use super::{MAX_CATCH_UP, Server};

#[test]
fn only_whole_ticks_are_simulated() {
    let mut server = Server::new(vec2(100.0, 100.0));
    let id = server.join(vec2(10.0, 10.0));

    server.set_input(id, vec2(1.0, 0.0));
    server.advance(TICK * 0.6);
    assert_eq!(server.world().player(id).unwrap().position.x, 10.0);

    server.advance(TICK * 0.6);
    assert!((server.world().player(id).unwrap().position.x - (10.0 + SPEED * TICK)).abs() < 1e-4);
}

#[test]
fn a_long_stall_is_capped() {
    let mut server = Server::new(vec2(1000.0, 100.0));
    let id = server.join(vec2(10.0, 10.0));

    server.set_input(id, vec2(1.0, 0.0));
    server.advance(60.0);

    assert!(server.world().player(id).unwrap().position.x <= 10.0 + SPEED * MAX_CATCH_UP + 1e-3);
}

#[test]
fn input_that_is_not_finite_is_ignored() {
    let mut server = Server::new(vec2(100.0, 100.0));
    let id = server.join(vec2(10.0, 10.0));

    server.set_input(id, vec2(f32::NAN, 1.0));
    server.advance(TICK);

    assert_eq!(
        server.world().player(id).unwrap().position,
        vec2(10.0, 10.0)
    );
}
