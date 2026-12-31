//! `forager play`, and what `forager` does on its own: find the game's files and open
//! the window.

use std::env;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::Args;
use forager_assets::Assets;
use forager_client::{Config, Request, SlotChoice};
use forager_net::Reach;

const DATA_FILE: &str = "data.win";
/// The folder of the game's files next to the program or the current folder.
const GAME_FOLDER: &str = "Forager";
/// Original saves copied next to the game folder.
const COPIED_SAVES: &str = "saves";
/// Below the user's data folder.
const OWN_FOLDER: &str = "forager-rs";
/// Steam's library below the home folder on Linux and macOS.
const STEAM_APPS: [&str; 2] = [
    ".local/share/Steam/steamapps",
    "Library/Application Support/Steam/steamapps",
];
const WINDOWS_STEAM_APPS: &str = r"C:\Program Files (x86)\Steam\steamapps";
/// Where Proton keeps the saves of the Windows game, below Steam's library.
const PROTON_SAVES: &str = "compatdata/751780/pfx/drive_c/users/steamuser/AppData/Local/Forager";

#[derive(Args, Default)]
pub struct PlayArgs {
    /// The `data.win` of your copy of the game. Looked for if left out.
    data: Option<PathBuf>,
    /// The folder holding the original save slots, which are only read.
    #[arg(long, value_name = "FOLDER")]
    saves: Option<PathBuf>,
    /// Skip the menu and load this slot folder, such as `saveData0`.
    #[arg(long)]
    slot: Option<PathBuf>,
    /// With `--slot`: write progress into this other folder.
    #[arg(long, value_name = "FOLDER", requires = "slot")]
    save_to: Option<PathBuf>,
    /// With `--slot`: let others join. Without it two can play on one keyboard.
    #[arg(long, requires = "slot")]
    host: bool,
    /// Skip the menu and join a hosted world with its code.
    #[arg(long, value_name = "CODE", conflicts_with_all = ["host", "slot"])]
    join: Option<String>,
    /// Stay on the local network, without public relays. Host and guests must agree.
    #[arg(long)]
    lan: bool,
}

pub fn play(args: PlayArgs) -> Result<()> {
    let data = args
        .data
        .or_else(find_data)
        .context("no data.win found; pass the one of your copy of the game")?;
    let request = match (args.join, args.slot) {
        (Some(code), _) => Some(Request::Join(code)),
        (None, Some(source)) => {
            let choice = SlotChoice {
                source,
                save_to: args.save_to,
            };

            Some(if args.host {
                Request::Host(choice)
            } else {
                Request::SameScreen(choice)
            })
        }
        (None, None) => None,
    };
    let saves = args.saves.or_else(|| find_saves(&data));
    let progress = dirs::data_dir()
        .context("this system has no folder for program data")?
        .join(OWN_FOLDER)
        .join(COPIED_SAVES);

    if request.is_none() {
        println!("Game files: {}", data.display());
        println!("Progress is kept in {}", progress.display());
    }

    forager_client::run(Config {
        assets: Assets::load(&data)?,
        data,
        saves,
        progress,
        reach: if args.lan {
            Reach::Local
        } else {
            Reach::Internet
        },
        request,
    });

    Ok(())
}

fn steam_libraries() -> impl Iterator<Item = PathBuf> {
    dirs::home_dir()
        .into_iter()
        .flat_map(|home| STEAM_APPS.map(|apps| home.join(apps)))
        .chain([PathBuf::from(WINDOWS_STEAM_APPS)])
}

fn find_data() -> Option<PathBuf> {
    let beside_program = env::current_exe()
        .ok()
        .and_then(|program| program.parent().map(Path::to_path_buf));
    let here = [Some(PathBuf::from(".")), Some(PathBuf::from(".."))];
    let near = beside_program
        .into_iter()
        .chain(here.into_iter().flatten())
        .flat_map(|folder| [folder.join(GAME_FOLDER), folder]);
    let installed = steam_libraries().map(|apps| apps.join("common").join(GAME_FOLDER));

    near.chain(installed)
        .map(|folder| folder.join(DATA_FILE))
        .find(|file| file.is_file())
}

/// The original game's saves where it keeps them, else a copy next to its folder.
fn find_saves(data: &Path) -> Option<PathBuf> {
    let windows = cfg!(windows)
        .then(dirs::data_local_dir)
        .flatten()
        .map(|local| local.join(GAME_FOLDER));
    let proton = steam_libraries().map(|apps| apps.join(PROTON_SAVES));
    let copied = data
        .canonicalize()
        .ok()
        .and_then(|data| Some(data.parent()?.parent()?.join(COPIED_SAVES)));

    windows
        .into_iter()
        .chain(proton)
        .chain(copied)
        .find(|folder| folder.is_dir())
}
