//! Real connections on this machine, without relays or lookup.

use std::thread;
use std::time::{Duration, Instant};

use forager_net::{Identity, Link, Reach};
use forager_protocol::{ClientMessage, GameId, Refusal, ServerMessage, VERSION, WireChange, heard};
use forager_sim::{Area, Enemy, Map, Room, Scene, Sfx, Species, TICK, Vec2, vec2};

use super::{Hosting, MAX_GUESTS};
use crate::Server;

const GAME: GameId = [7; 32];
const OTHER_GAME: GameId = [8; 32];
const SPAWN: Vec2 = vec2(50.0, 50.0);
const DEADLINE: Duration = Duration::from_secs(20);
const PAUSE: Duration = Duration::from_millis(2);

fn hosted() -> (Server, Hosting) {
    let server = Server::new(Map::open(vec2(100.0, 100.0)));
    let hosting =
        Hosting::start(Reach::Local, Identity::default(), GAME, SPAWN, MAX_GUESTS).unwrap();

    (server, hosting)
}

/// Runs the host until `done` says so.
fn run_until(
    server: &mut Server,
    hosting: &mut Hosting,
    mut done: impl FnMut(&Server, &Hosting) -> bool,
) {
    let started = Instant::now();

    while !done(server, hosting) {
        assert!(started.elapsed() < DEADLINE, "nothing happened");

        hosting.receive(server);

        if server.advance(TICK) > 0 {
            hosting.send_state(server);
        }

        thread::sleep(PAUSE);
    }
}

/// Joins while the host keeps running, as joining waits for its answer.
fn join(
    server: &mut Server,
    hosting: &mut Hosting,
    version: u16,
    game: GameId,
) -> (Link, ServerMessage) {
    let code = hosting.code().to_owned();
    let joining = thread::spawn(move || {
        Link::join(&code, Reach::Local, &ClientMessage::Hello { version, game }).unwrap()
    });

    run_until(server, hosting, |_, _| joining.is_finished());

    joining.join().unwrap()
}

#[test]
fn a_guest_moves_sees_it_and_leaves() {
    let (mut server, mut hosting) = hosted();
    let (mut link, answer) = join(&mut server, &mut hosting, VERSION, GAME);
    let ServerMessage::Welcome { you, world } = answer else {
        panic!("not welcomed: {answer:?}");
    };

    assert_eq!(world.into_world().unwrap().map().size(), vec2(100.0, 100.0));

    link.send(&ClientMessage::Input {
        x: 1.0,
        y: 0.0,
        swing: None,
        pointer: None,
    });

    let mut seen = SPAWN.x;

    run_until(&mut server, &mut hosting, |_, _| {
        while let Some(ServerMessage::State { players, .. }) = link.poll() {
            if let Some(me) = players.iter().find(|player| player.number == you) {
                seen = me.x;
            }
        }

        seen > SPAWN.x + 1.0
    });

    drop(link);
    run_until(&mut server, &mut hosting, |server, hosting| {
        hosting.guests() == 0 && server.world().players().count() == 0
    });
}

#[test]
fn refuses_other_versions_and_other_game_files() {
    let (mut server, mut hosting) = hosted();

    for (version, game, reason) in [
        (VERSION + 1, GAME, Refusal::Version),
        (VERSION, OTHER_GAME, Refusal::GameFiles),
    ] {
        let (_link, answer) = join(&mut server, &mut hosting, version, game);

        assert_eq!(answer, ServerMessage::Refused(reason));
        assert_eq!(server.world().players().count(), 0);
    }
}

#[test]
fn refuses_a_guest_too_many() {
    let (mut server, mut hosting) = hosted();
    let guests: Vec<_> = (0..MAX_GUESTS)
        .map(|_| join(&mut server, &mut hosting, VERSION, GAME))
        .collect();
    let (_link, answer) = join(&mut server, &mut hosting, VERSION, GAME);

    assert_eq!(answer, ServerMessage::Refused(Refusal::Full));
    assert_eq!(hosting.guests(), guests.len());
}

#[test]
fn a_guest_learns_of_dropped_items() {
    let (mut server, mut hosting) = hosted();
    let (mut link, _) = join(&mut server, &mut hosting, VERSION, GAME);

    server
        .world_mut()
        .drop_item("Forager.wood".to_owned(), 1, vec2(1.0, 1.0));

    let changes = server.take_changes();

    hosting.send_changes(&mut server, &changes);

    let mut heard = false;

    run_until(&mut server, &mut hosting, |_, _| {
        while let Some(message) = link.poll() {
            heard |= matches!(
                &message,
                ServerMessage::Changes(changes) if matches!(changes[..], [WireChange::Dropped(_)])
            );
        }

        heard
    });
}

#[test]
fn a_guest_hears_what_the_host_does() {
    let (mut server, mut hosting) = hosted();
    let (mut link, _) = join(&mut server, &mut hosting, VERSION, GAME);

    hosting.send_sounds(&[Sfx::Secret, Sfx::TreeDown]);

    let mut got = Vec::new();

    run_until(&mut server, &mut hosting, |_, _| {
        while let Some(message) = link.poll() {
            if let ServerMessage::Sounds(numbers) = message {
                got.extend(heard(&numbers));
            }
        }

        !got.is_empty()
    });

    assert_eq!(got, [Sfx::Secret, Sfx::TreeDown]);
}

#[test]
fn a_guest_is_told_only_of_the_enemies_where_they_are() {
    let (mut server, mut hosting) = hosted();
    let room = Area {
        min: vec2(200.0, 0.0),
        max: vec2(300.0, 100.0),
    };

    server.world_mut().map_mut().add_room(
        Room {
            area: room,
            entry: room.min,
            layers: Vec::new(),
            decor: Vec::new(),
            zones: Vec::new(),
            instances: Default::default(),
            large: Default::default(),
        },
        Vec::new(),
    );
    server.world_mut().set_scene(Scene {
        enemies: vec![
            Enemy::new(Species::Slime, 1, vec2(80.0, 80.0)),
            Enemy::new(Species::Slime, 2, vec2(250.0, 50.0)),
        ],
        ..Scene::default()
    });

    let (mut link, _) = join(&mut server, &mut hosting, VERSION, GAME);
    let mut told = None;

    run_until(&mut server, &mut hosting, |_, _| {
        while let Some(message) = link.poll() {
            if let ServerMessage::State { fight, .. } = message {
                told = fight.into_scene();
            }
        }

        told.is_some()
    });

    let ids: Vec<u32> = told.unwrap().enemies.iter().map(|enemy| enemy.id).collect();

    assert_eq!(ids, [1]);
}
