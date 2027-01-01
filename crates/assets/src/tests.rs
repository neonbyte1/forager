use std::fs::File;
use std::path::Path;

use super::{Assets, icon_names};

#[test]
fn refuses_a_missing_file() {
    assert!(Assets::load(Path::new("does/not/exist/data.win")).is_err());
}

#[test]
fn refuses_a_file_that_is_not_game_data() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");

    assert!(Assets::load(&manifest).is_err());
}

#[test]
fn seeds_and_floors_are_named_the_other_way_round() {
    assert_eq!(icon_names("Forager.arrow"), ["sprarrowItem", "sprarrow"]);
    assert_eq!(icon_names("Forager.treesapling")[2], "sprSeedtree");
    assert_eq!(icon_names("Forager.brickfloor")[2], "sprFloorbrickItem");
}

/// Needs the player's own game files beside the repository, which are never part
/// of it.
#[test]
fn game_data_another_program_is_reading_still_loads() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Forager/data.win");

    if !data.exists() {
        eprintln!("skipped: no {}", data.display());

        return;
    }

    let other = File::open(&data).unwrap();

    other.lock_shared().unwrap();

    assert!(Assets::load(&data).is_ok());
}
