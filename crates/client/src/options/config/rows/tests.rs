use forager_save::config::{Config, option};

use super::{EXIT_ROW, press, step};

fn pressed(row: usize, presses: &[bool]) -> Config {
    let mut config = Config::new("english");

    for &right in presses {
        press(&mut config, row, right);
    }

    config
}

#[test]
fn volumes_and_zoom_stop_at_their_ends() {
    assert_eq!(
        pressed(option::SOUND, &[true; 20]).number(option::SOUND),
        1.0
    );
    assert_eq!(
        pressed(option::MUSIC, &[false; 20]).number(option::MUSIC),
        0.0
    );
    assert_eq!(
        pressed(option::MUSIC, &[true, false]).number(option::MUSIC),
        0.25
    );
    assert_eq!(
        pressed(option::ZOOM, &[true; 3]).number(option::ZOOM),
        100.0
    );
    assert_eq!(pressed(option::ZOOM, &[false; 9]).number(option::ZOOM), 0.0);
}

#[test]
fn the_lists_go_round_as_the_originals_arrows_do() {
    let text = |row, presses: &[bool]| pressed(row, presses).text(row).to_owned();

    assert_eq!(text(option::LANGUAGE, &[true]), "french");
    assert_eq!(text(option::LANGUAGE, &[false; 3]), "turkish");
    assert_eq!(text(option::TOAST, &[true]), "no");
    assert_eq!(text(option::TOAST, &[false]), "new only");
    assert_eq!(text(option::RANGES, &[true]), "no");
    assert_eq!(text(option::RANGES, &[false]), "build only");
    assert_eq!(text(option::GLYPHS, &[true]), "switch");
    assert_eq!(text(option::GLYPHS, &[false]), "ps4");
    assert!(!pressed(option::SHAKE, &[true]).flag(option::SHAKE));
    assert_eq!(pressed(option::INPUT, &[false]).number(option::INPUT), 4.0);
}

#[test]
fn a_controller_skips_the_rows_that_are_not_there() {
    // In a game: no language at the top, exit at the bottom.
    assert_eq!(step(1, false, 1, true, true), EXIT_ROW);
    assert_eq!(step(EXIT_ROW, true, 1, true, true), 1);
    // In the main menu there is no exit to step to.
    assert_eq!(step(0, false, 1, true, false), EXIT_ROW - 1);
    assert_eq!(step(EXIT_ROW - 1, true, 1, true, false), 0);
    // Vibration is for a controller in use, the input for one that is there.
    assert_eq!(step(option::INPUT, true, 1, false, false), option::FPS);
    assert_eq!(step(option::MUSIC, true, 0, false, false), option::FPS);
}
