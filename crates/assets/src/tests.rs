use std::path::Path;

use super::Assets;

#[test]
fn refuses_a_missing_file() {
    assert!(Assets::load(Path::new("does/not/exist/data.win")).is_err());
}

#[test]
fn refuses_a_file_that_is_not_game_data() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");

    assert!(Assets::load(&manifest).is_err());
}
