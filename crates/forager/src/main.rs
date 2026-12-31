//! The one binary. What it does is chosen by the subcommand.

use std::path::{Path, PathBuf};
use std::{fs, io};

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use forager_assets::Assets;
#[cfg(feature = "client")]
use forager_client::Game;
#[cfg(feature = "client")]
use forager_net::Reach;

const SAVE_EXTENSION: &str = "cin";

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
            host,
            join,
            lan,
        } => play(&data, slot.as_deref(), host, join, lan),
        Role::Sprites { data, filter } => list_sprites(&mut Assets::load(&data)?, &filter),
        Role::SaveCheck { folder } => check_saves(&folder),
    }
}

#[cfg(feature = "client")]
fn play(
    data: &Path,
    slot: Option<&Path>,
    host: bool,
    join: Option<String>,
    lan: bool,
) -> Result<()> {
    let reach = if lan { Reach::Local } else { Reach::Internet };
    let slot = slot
        .map(|folder| {
            forager_server::read_slot(folder)
                .with_context(|| format!("loading slot {}", folder.display()))
        })
        .transpose()?;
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

    ensure!(failed == 0, "{failed} of {} files failed", files.len());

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
