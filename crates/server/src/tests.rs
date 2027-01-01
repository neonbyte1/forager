use std::path::Path;

use forager_assets::Assets;
use forager_sim::{Character, Command, Map, TICK, vec2};

use super::{MAX_CATCH_UP, Server, prototypes};

#[test]
fn only_whole_ticks_are_simulated() {
    let mut server = Server::new(Map::open(vec2(100.0, 100.0)));
    let id = server.join(vec2(10.0, 10.0));

    server.set_input(id, walk(1.0, 0.0));
    server.advance(TICK * 0.6);
    assert_eq!(server.world().player(id).unwrap().position.x, 10.0);

    server.advance(TICK * 0.6);
    // Speeding up, a started pixel counts.
    assert_eq!(server.world().player(id).unwrap().position.x, 11.0);
}

#[test]
fn a_long_stall_is_capped() {
    let mut server = Server::new(Map::open(vec2(1000.0, 100.0)));
    let id = server.join(vec2(10.0, 10.0));

    server.set_input(id, walk(1.0, 0.0));
    server.advance(60.0);

    assert!(server.world().player(id).unwrap().position.x <= 10.0 + pixels() * MAX_CATCH_UP / TICK);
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
    let half_step = pixels() * 0.5;

    server.set_input(id, walk(1.0, 0.0));

    // Up to full speed first.
    for _ in 0..10 {
        server.advance(TICK);
    }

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

/// Needs the player's own game files beside the repository, which are never part
/// of it.
#[test]
fn a_rune_hint_of_newly_bought_land_has_a_picture() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Forager/data.win");

    if !data.exists() {
        eprintln!("skipped: no {}", data.display());

        return;
    }

    let hint = prototypes(&Assets::load(&data).unwrap())
        .into_iter()
        .find(|object| object.name == "objRunicHint")
        .unwrap();

    assert!(hint.sprite.is_some());
}

/// Pixels per tick of a new character at full speed.
fn pixels() -> f32 {
    Character::default().max_speed.ceil()
}

fn walk(x: f32, y: f32) -> Command {
    Command {
        direction: vec2(x, y),
        swing: None,
        pointer: None,
    }
}
