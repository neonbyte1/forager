//! Turns what was asked for into a running session. Loading and connecting take a
//! while, so this runs beside the window.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use forager_assets::{Assets, fingerprint};
use forager_net::Reach;
use forager_server::{Slot, open_slot};

use crate::session::{Game, Session};

/// A slot to load and where its progress goes.
#[derive(Clone, Debug)]
pub struct SlotChoice {
    pub source: PathBuf,
    /// Without it nothing is saved.
    pub save_to: Option<PathBuf>,
}

/// What the player wants to play.
#[derive(Clone, Debug)]
pub enum Request {
    Solo(SlotChoice),
    SameScreen(SlotChoice),
    Host(SlotChoice),
    Join(String),
}

pub fn launch(request: Request, data: &Path, reach: Reach, assets: &Assets) -> Result<Session> {
    let load = |choice: SlotChoice| -> Result<Slot> {
        open_slot(&choice.source, choice.save_to.as_deref())
            .with_context(|| format!("loading slot {}", choice.source.display()))
    };
    let game = match request {
        Request::Solo(choice) => Game::Solo(load(choice)?),
        Request::SameScreen(choice) => Game::SameScreen(load(choice)?),
        Request::Host(choice) => Game::Host {
            slot: load(choice)?,
            reach,
            game: fingerprint(data)?,
        },
        Request::Join(code) => Game::Join {
            code,
            reach,
            game: fingerprint(data)?,
        },
    };

    Session::start(game, assets)
}
