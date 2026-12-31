mod player;
mod sandbox;

use std::path::PathBuf;

use anyhow::{Context, Result};
use forager_assets::Assets;

const USAGE: &str = "usage: forager-rs <data.win> [--sprites [filter]]";

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let path = PathBuf::from(args.next().context(USAGE)?);
    let mode = args.next();
    let mut assets = Assets::load(&path)?;

    match mode {
        None => {
            // macroquad's entry point cannot return a value, so report here.
            macroquad::Window::new("forager-rs", async move {
                if let Err(error) = sandbox::run(assets).await {
                    eprintln!("Error: {error:#}");
                    std::process::exit(1);
                }
            });

            Ok(())
        }
        Some(mode) if mode == "--sprites" => {
            let filter = args
                .next()
                .map(|f| f.to_string_lossy().to_lowercase())
                .unwrap_or_default();

            list_sprites(&mut assets, &filter)
        }
        Some(_) => anyhow::bail!(USAGE),
    }
}

fn list_sprites(assets: &mut Assets, filter: &str) -> Result<()> {
    let names: Vec<String> = assets
        .sprite_names()
        .filter(|(name, _)| name.to_lowercase().contains(filter))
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
