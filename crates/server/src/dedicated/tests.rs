use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use forager_net::{Identity, Link, Reach};
use forager_protocol::{ClientMessage, GameId, ServerMessage, VERSION, WireChange};

use super::{Dedicated, KEY_FILE, MAX_PLAYERS, server_key};
use crate::furnish::stocked;
use crate::store::tests::{START, slot_folder};
use crate::{Hosting, open_slot};

const GAME: GameId = [3; 32];
const DEADLINE: Duration = Duration::from_secs(20);

#[test]
fn what_a_guest_picks_up_is_saved_when_they_leave_and_at_the_stop() {
    let folder = slot_folder("dedicated");
    let (source, destination) = (folder.join("source"), folder.join("served"));
    let mut slot = open_slot(&source, Some(&destination)).unwrap();
    let store = slot.store.take().unwrap();
    let player = slot.player;
    let mut world = stocked(slot);

    world.drop_item("Forager.wood".to_owned(), 5, START);
    world.take_changes();

    let hosting =
        Hosting::start(Reach::Local, Identity::default(), GAME, START, MAX_PLAYERS).unwrap();
    let mut dedicated = Dedicated::new(world, player, store, hosting);
    let code = dedicated.code().to_owned();
    let stop = Arc::new(AtomicBool::new(false));
    let serving = {
        let stop = Arc::clone(&stop);

        thread::spawn(move || dedicated.run(&stop))
    };
    let hello = ClientMessage::Hello {
        version: VERSION,
        game: GAME,
    };
    let (mut link, answer) = Link::join(&code, Reach::Local, &hello).unwrap();

    assert!(matches!(answer, ServerMessage::Welcome { .. }));

    let started = Instant::now();

    // The inventory change is the last thing picking up sends.
    while !matches!(
        link.poll(),
        Some(ServerMessage::Changes(changes))
            if changes.iter().any(|change| matches!(change, WireChange::Inventory(_)))
    ) {
        assert!(started.elapsed() < DEADLINE, "nothing was picked up");
        thread::sleep(Duration::from_millis(2));
    }

    drop(link);

    // The vault already holds wood, so that is where more goes: 9 and the 5.
    let has_wood = || {
        let Ok(slot) = open_slot(&source, Some(&destination)) else {
            return false;
        };

        slot.map.objects().iter().any(|object| {
            object
                .storage
                .contains(&Some(("Forager.wood".to_owned(), 14)))
        })
    };

    while !has_wood() {
        assert!(started.elapsed() < DEADLINE, "not saved when they left");
        thread::sleep(Duration::from_millis(20));
    }

    stop.store(true, Ordering::Relaxed);
    serving.join().unwrap().unwrap();

    assert!(has_wood());
}

#[test]
fn the_key_is_kept_and_a_damaged_one_is_left_alone() {
    let folder = slot_folder("key").join("served");
    let key = server_key(&folder).unwrap();

    assert_eq!(server_key(&folder).unwrap(), key);

    fs::write(folder.join(KEY_FILE), b"short").unwrap();

    assert!(server_key(&folder).is_err());
    assert_eq!(fs::read(folder.join(KEY_FILE)).unwrap(), b"short");
}
