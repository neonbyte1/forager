use std::path::Path;

use forager_assets::Assets;
use forager_sim::Sfx;

use super::cues::{self, sound, ui};
use super::decode::Recording;

/// How many sounds the game of 4.1.9 has.
const SOUNDS: usize = 219;

#[test]
fn every_cue_names_sounds_the_game_has() {
    let numbers = Sfx::ALL
        .iter()
        .filter_map(|&sfx| cues::world(sfx))
        .flat_map(|cue| cue.sounds)
        .chain(ui::HOVER.sounds)
        .chain(&[
            sound::STAR_IDLE,
            sound::SKILL_LOOP_RISE,
            sound::MINECART_LOOP,
        ]);

    for &number in numbers {
        assert!(usize::from(number) < SOUNDS, "no sound {number}");
    }
}

/// Needs the player's own game files beside the repository, which are never part
/// of it.
#[test]
fn all_sounds_of_the_game_decode_from_start_to_end() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Forager/data.win");

    if !data.exists() {
        eprintln!("skipped: no {}", data.display());

        return;
    }

    let sounds = Assets::load(&data).unwrap().sounds().unwrap();

    assert_eq!(sounds.len(), SOUNDS);
    // The second audio group lies in `audiogroup1.dat`.
    assert_eq!(sounds.iter().filter(|sound| sound.group == 1).count(), 17);

    for asset in sounds {
        let recording = Recording::read(asset.data).unwrap_or_else(|error| {
            panic!("{}: {error:#}", asset.name);
        });
        let mut source = recording.source().unwrap();
        let mut frames = 0;

        while source.frame(frames).is_some() {
            frames += 1;
        }

        assert!(frames > 0, "{} is empty", asset.name);
        assert!((22_050..=48_000).contains(&source.rate()), "{}", asset.name);
    }
}
