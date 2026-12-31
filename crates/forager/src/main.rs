//! The one binary. What it does is chosen by the subcommand.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::{fs, io};

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use forager_assets::Assets;
#[cfg(feature = "client")]
use forager_client::Game;
use forager_net::{Identity, Reach};
use forager_server::{Dedicated, Hosting, MAX_PLAYERS};

/// Fixed, so that a server keeps its join code on a local network.
const SERVER_PORT: u16 = 7790;
const SAVE_EXTENSION: &str = "cin";
const GAME_FILE: &str = "Data.cin";

#[derive(Parser)]
#[command(name = "forager", version)]
struct Cli {
    #[command(subcommand)]
    role: Role,
}

#[derive(Subcommand)]
enum Role {
    /// Open the game window.
    #[cfg(feature = "client")]
    Play {
        /// The `data.win` of your copy of the game.
        data: PathBuf,
        /// A save slot folder, such as `saveData0`. It is only read.
        #[arg(long)]
        slot: Option<PathBuf>,
        /// Write progress into this other folder. A save already there is continued.
        #[arg(long, value_name = "FOLDER", requires = "slot")]
        save_to: Option<PathBuf>,
        /// Let others join this world. Prints the code they need.
        #[arg(long)]
        host: bool,
        /// Join a hosted world with its code.
        #[arg(long, value_name = "CODE", conflicts_with_all = ["host", "slot"])]
        join: Option<String>,
        /// Stay on the local network, without public relays. Host and guests must agree.
        #[arg(long)]
        lan: bool,
    },
    /// Serve a world without opening a window.
    Server {
        /// The `data.win` of your copy of the game.
        data: PathBuf,
        /// The save slot folder to start from. It is only read.
        #[arg(long)]
        slot: PathBuf,
        /// Where the served world is saved, and continued from.
        #[arg(long, value_name = "FOLDER")]
        save_to: PathBuf,
        /// Stay on the local network, without public relays. Guests must agree.
        #[arg(long)]
        lan: bool,
        /// The UDP port to listen on.
        #[arg(long, default_value_t = SERVER_PORT)]
        port: u16,
    },
    /// List the sprites in `data.win`.
    Sprites {
        data: PathBuf,
        #[arg(default_value = "")]
        filter: String,
    },
    /// Check that every save file below a folder survives a round trip. Writes nothing.
    SaveCheck { folder: PathBuf },
}

fn main() -> Result<()> {
    match Cli::parse().role {
        #[cfg(feature = "client")]
        Role::Play {
            data,
            slot,
            save_to,
            host,
            join,
            lan,
        } => {
            let slot = slot.map(|folder| (folder, save_to));

            play(&data, slot, host, join, lan)
        }
        Role::Server {
            data,
            slot,
            save_to,
            lan,
            port,
        } => serve(&data, &slot, &save_to, lan, port),
        Role::Sprites { data, filter } => list_sprites(&mut Assets::load(&data)?, &filter),
        Role::SaveCheck { folder } => check_saves(&folder),
    }
}

#[cfg(feature = "client")]
fn play(
    data: &Path,
    slot: Option<(PathBuf, Option<PathBuf>)>,
    host: bool,
    join: Option<String>,
    lan: bool,
) -> Result<()> {
    let reach = if lan { Reach::Local } else { Reach::Internet };
    let slot = slot
        .map(|(folder, save_to)| {
            forager_server::open_slot(&folder, save_to.as_deref())
                .with_context(|| format!("loading slot {}", folder.display()))
        })
        .transpose()?;

    match slot.as_ref().and_then(|slot| slot.store.as_ref()) {
        Some(store) => println!("Saving to {}", store.destination().display()),
        None => println!("Nothing will be saved; see --save-to"),
    }

    let game = match join {
        Some(code) => Game::Join {
            code,
            reach,
            game: forager_assets::fingerprint(data)?,
        },
        None if host => Game::Host {
            slot,
            reach,
            game: forager_assets::fingerprint(data)?,
        },
        None => Game::Local(slot),
    };

    forager_client::play(Assets::load(data)?, game)
}

fn serve(data: &Path, slot: &Path, save_to: &Path, lan: bool, port: u16) -> Result<()> {
    let reach = if lan { Reach::Local } else { Reach::Internet };
    let mut slot = forager_server::open_slot(slot, Some(save_to))
        .with_context(|| format!("loading slot {}", slot.display()))?;
    let store = slot.store.take().context("the slot has nowhere to save")?;
    let identity = Identity {
        key: Some(forager_server::server_key(save_to).context("reading the server key")?),
        port: Some(port),
    };
    let game = forager_assets::fingerprint(data)?;
    let (world, home) = forager_server::world_of(slot, &Assets::load(data)?);
    let hosting = Hosting::start(reach, identity, game, home, MAX_PLAYERS)?;
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);

    ctrlc::set_handler(move || stopped.store(true, Ordering::Relaxed))
        .context("cannot listen for the signal to stop")?;

    let mut server = Dedicated::new(world, home, store, hosting);

    println!("Saving to {}", save_to.display());
    println!(
        "Join code, for up to {MAX_PLAYERS} players:\n{}",
        server.code()
    );

    server.run(&stop)?;
    println!("Saved and stopped");

    Ok(())
}

fn list_sprites(assets: &mut Assets, filter: &str) -> Result<()> {
    let filter = filter.to_lowercase();
    let names: Vec<String> = assets
        .sprite_names()
        .filter(|(name, _)| name.to_lowercase().contains(&filter))
        .map(|(name, _)| name.to_owned())
        .collect();

    for name in names {
        let (frames, origin) = assets.frames(&name)?;
        let size = frames.first().map(|f| f.dimensions());

        println!(
            "{name} frames={} size={size:?} origin={origin:?}",
            frames.len()
        );
    }

    Ok(())
}

fn check_saves(folder: &Path) -> Result<()> {
    let mut files = Vec::new();

    collect_saves(folder, &mut files)
        .with_context(|| format!("cannot read {}", folder.display()))?;
    files.sort();
    ensure!(
        !files.is_empty(),
        "no .cin files below {}",
        folder.display()
    );

    let mut failed = 0;

    for file in &files {
        let checked = fs::read(file)
            .map_err(anyhow::Error::from)
            .and_then(|bytes| Ok(forager_save::verify_lossless(&bytes)?));

        match checked {
            Ok(()) => println!("ok    {}", file.display()),
            Err(error) => {
                println!("FAIL  {}: {error:#}", file.display());
                failed += 1;
            }
        }
    }

    // A folder with a game file is a whole slot, which can also be loaded and saved.
    for slot in files
        .iter()
        .filter(|file| file.ends_with(GAME_FILE))
        .filter_map(|file| file.parent())
    {
        match forager_server::check_slot(slot) {
            Ok(()) => println!("ok    {} loads and saves unchanged", slot.display()),
            Err(error) => {
                println!("FAIL  {}: {:#}", slot.display(), anyhow::Error::from(error));
                failed += 1;
            }
        }
    }

    ensure!(failed == 0, "{failed} checks failed");

    Ok(())
}

fn collect_saves(folder: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();

        // `file_type` does not follow links, so a link cannot make this endless.
        if entry.file_type()?.is_dir() {
            collect_saves(&path, files)?;
        } else if path
            .extension()
            .is_some_and(|extension| extension == SAVE_EXTENSION)
        {
            files.push(path);
        }
    }

    Ok(())
}
