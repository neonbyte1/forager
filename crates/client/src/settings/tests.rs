use std::fs;
use std::path::PathBuf;

use forager_save::config::{Config, Device, option};

use super::Settings;

/// An empty folder of its own for a test.
fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("forager-{name}-{}", std::process::id()));

    // A leftover of an earlier run would answer for this one.
    let _ = fs::remove_dir_all(&path);

    fs::create_dir_all(&path).unwrap();

    path
}

fn original(language: &str, feats: f64) -> String {
    let mut config = Config::new(language);

    config.total_feats = feats;

    config.write()
}

#[test]
fn the_originals_options_are_taken_until_ours_are_written() {
    let base = folder("settings");
    let (theirs, ours) = (base.join("theirs"), base.join("ours"));

    fs::create_dir_all(&theirs).unwrap();
    fs::write(theirs.join("config.txt"), original("korean", 5.0)).unwrap();

    let mut settings = Settings::load(&ours, Some(&theirs));

    assert_eq!(settings.language(), "korean");

    settings.config.set_text(option::LANGUAGE, "thai");
    settings.config.reassign(Device::Keyboard, 17, false, 70);
    settings.save().unwrap();
    // The original earns a feat afterwards.
    fs::write(theirs.join("config.txt"), original("korean", 13.0)).unwrap();

    let again = Settings::load(&ours, Some(&theirs));

    assert_eq!(again.language(), "thai");
    assert_eq!(again.config.bindings(Device::Keyboard)[17], [70, -4]);
    assert_eq!(again.config.total_feats, 13.0);
    assert_eq!(
        fs::read_to_string(theirs.join("config.txt")).unwrap(),
        original("korean", 13.0)
    );
}

#[test]
fn a_damaged_file_and_an_unknown_language_give_english() {
    let base = folder("settings-damaged");

    fs::write(base.join("config.txt"), original("klingon", 0.0)).unwrap();

    assert_eq!(Settings::load(&base, None).language(), "english");

    fs::write(base.join("config.txt"), "{").unwrap();

    assert!(Settings::load(&base, None).config.flag(option::SHAKE));
}
