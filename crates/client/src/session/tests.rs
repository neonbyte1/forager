use std::collections::BTreeMap;

use forager_protocol::PlayerState;
use forager_server::Server;
use forager_sim::{Map, Vec2, World, vec2};

use super::{SNAP_DISTANCE, apply, corrected, enter, local_spawns};

const HERE: Vec2 = vec2(100.0, 100.0);
const NEAR: Vec2 = vec2(110.0, 100.0);

fn state(number: u32, x: f32) -> PlayerState {
    PlayerState {
        number,
        x,
        y: 0.0,
        facing_left: false,
        walking: false,
        swing_left: 0.0,
        swing_angle: 0.0,
        selected: 0,
        hp: 3,
        safe: 0,
        frozen: 0,
        dead: 0,
        draw: 0,
        riding: false,
        sleeping: false,
    }
}

#[test]
fn a_moving_guest_is_not_pulled_back_by_an_old_answer() {
    assert_eq!(corrected(NEAR, HERE, true), NEAR);
}

#[test]
fn a_standing_guest_closes_in_on_the_host() {
    let target = corrected(NEAR, HERE, false);

    assert!(target.x < NEAR.x && target.x > HERE.x);
}

#[test]
fn a_guest_far_off_is_moved_at_once_even_while_moving() {
    let far = HERE + vec2(SNAP_DISTANCE + 1.0, 0.0);

    assert_eq!(corrected(far, HERE, true), HERE);
}

#[test]
fn players_who_left_or_make_no_sense_are_not_shown() {
    let mut players = BTreeMap::new();

    apply(&mut players, &[state(0, 1.0), state(1, 2.0)]);
    apply(&mut players, &[state(1, 3.0), state(2, f32::NAN)]);

    assert_eq!(players.keys().copied().collect::<Vec<_>>(), [1]);
}

#[test]
fn the_player_of_the_save_starts_where_they_were() {
    assert_eq!(local_spawns(HERE)[0], HERE);
}

#[test]
fn what_is_in_hand_stays_there_in_another_zone() {
    let mut prediction = Server::mirror(World::new(Map::open(HERE)));
    let me = prediction.join(Vec2::ZERO);

    prediction.world_mut().restore_selection(me, 2);

    let me = enter(
        &mut prediction,
        me,
        Server::mirror(World::new(Map::open(HERE))),
    );

    assert_eq!(prediction.world().player(me).unwrap().selected, 2);
}
