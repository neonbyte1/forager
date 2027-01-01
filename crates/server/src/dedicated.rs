//! A world served without anybody playing on the machine that runs it.

use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use forager_net::new_key;
use forager_sim::{TICK, Vec2, World};

use crate::{Hosting, Server, Store, StoreError};

/// Nobody hosts from inside the game, so all four players join.
pub const MAX_PLAYERS: usize = 4;
/// The secret behind the join code, kept with the save.
const KEY_FILE: &str = "server.key";
const AUTOSAVE_SECONDS: f32 = 60.0;
/// How long to sleep while nobody is there.
const IDLE: Duration = Duration::from_millis(50);

pub struct Dedicated {
    server: Server,
    hosting: Hosting,
    store: Store,
    /// Where the player of the save stands; nobody here moves them.
    home: Vec2,
    guests: usize,
    /// Seconds since the world was written.
    unsaved: f32,
    /// Whether anything may have changed since then.
    changed: bool,
}

impl Dedicated {
    pub fn new(world: World, home: Vec2, store: Store, hosting: Hosting) -> Self {
        Self {
            server: Server::of(world),
            hosting,
            store,
            home,
            guests: 0,
            unsaved: 0.0,
            changed: false,
        }
    }

    pub fn code(&self) -> &str {
        self.hosting.code()
    }

    /// Serves until `stop` is set, then saves.
    pub fn run(&mut self, stop: &AtomicBool) -> Result<(), StoreError> {
        let tick = Duration::from_secs_f32(TICK);
        let mut last = Instant::now();
        let mut due = last;

        while !stop.load(Ordering::Relaxed) {
            let now = Instant::now();

            self.update(now.duration_since(last).as_secs_f32());
            last = now;

            if self.guests == 0 {
                thread::sleep(IDLE);
                due = Instant::now();
            } else {
                // By deadline: sleeping a whole tick after the work falls behind
                // the ticks, and guests would get fewer states than there are.
                due = (due + tick).max(now);
                thread::sleep(due.saturating_duration_since(Instant::now()));
            }
        }

        self.save()
    }

    /// One turn of the loop. Saves now and then, and when the last guest leaves.
    fn update(&mut self, elapsed: f32) {
        self.hosting.receive(&mut self.server);

        // A portal or the end of a run asks for the world to be written before
        // the players go on.
        if self.server.world().travel_pending() {
            if let Err(error) = self.save() {
                eprintln!("Error: {error}: {:?}", std::error::Error::source(&error));
            }

            self.server.travel();
        }

        let ticks = self.server.advance(elapsed);
        let changes = self.server.take_changes();

        self.hosting.send_changes(&mut self.server, &changes);
        self.hosting.send_sounds(&self.server.take_sounds());

        if ticks > 0 {
            self.hosting.send_state(&self.server);
        }

        let guests = self.hosting.guests();
        let emptied = guests == 0 && self.guests > 0;

        if guests != self.guests {
            println!("Players: {guests}");
            self.guests = guests;
        }

        self.changed |= guests > 0 || !changes.is_empty();
        self.unsaved += elapsed;

        if emptied || (self.changed && self.unsaved >= AUTOSAVE_SECONDS) {
            // Kept running: the next attempt may work, and the players are still here.
            if let Err(error) = self.save() {
                eprintln!("Error: {error}: {:?}", std::error::Error::source(&error));
            }
        }
    }

    fn save(&mut self) -> Result<(), StoreError> {
        self.unsaved = 0.0;
        self.store.save(self.server.world(), self.home, None)?;
        self.changed = false;

        Ok(())
    }
}

/// The key in `folder`, made on first use and readable by its owner only. A damaged
/// one is an error, as replacing it would change the join code.
pub fn server_key(folder: &Path) -> io::Result<[u8; 32]> {
    let path = folder.join(KEY_FILE);

    match fs::read(&path) {
        Ok(bytes) => bytes
            .try_into()
            .map_err(|_| io::Error::new(ErrorKind::InvalidData, format!("{KEY_FILE} is damaged"))),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let key = new_key();
            let mut options = OpenOptions::new();

            options.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);

            fs::create_dir_all(folder)?;
            options.open(path)?.write_all(&key)?;

            Ok(key)
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests;
