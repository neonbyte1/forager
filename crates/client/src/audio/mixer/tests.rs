use std::sync::Arc;

use super::{Mixer, Track};
use crate::audio::decode::Recording;

const RATE: u32 = 100;

/// Four frames of a quarter, a half, three quarters and all of half the scale.
fn mixer(volume: f32, group: usize) -> Mixer {
    let frames: Arc<[[i16; 2]]> = [4096, 8192, 12_288, 16_384]
        .map(|sample| [sample, sample])
        .into();
    let track = Track {
        recording: Some(Recording::Pcm { rate: RATE, frames }),
        volume,
        group,
    };

    Mixer::new(vec![track], RATE)
}

fn render(mixer: &mut Mixer, frames: usize) -> Vec<f32> {
    let mut out = vec![0.0; frames];

    mixer.render(&mut out, 1);

    out
}

#[test]
fn loudness_is_that_of_recording_sound_voice_and_group() {
    let mut mixer = mixer(0.5, 1);

    mixer.set_group(1, 0.5);
    mixer.set_gain(0, 0.5, 0.0);
    mixer.play(0, false, 0.5, 1.0).unwrap();

    assert_eq!(render(&mut mixer, 1), [0.125 / 16.0]);
}

#[test]
fn a_voice_ends_with_its_recording_unless_looped() {
    let mut once = mixer(1.0, 0);
    let mut looped = mixer(1.0, 0);

    once.play(0, false, 1.0, 1.0).unwrap();
    looped.play(0, true, 1.0, 1.0).unwrap();

    assert_eq!(render(&mut once, 6), [0.125, 0.25, 0.375, 0.5, 0.0, 0.0]);
    assert_eq!(once.voices(), 0);
    assert_eq!(
        render(&mut looped, 6),
        [0.125, 0.25, 0.375, 0.5, 0.125, 0.25]
    );
    assert!(looped.is_playing(0));

    looped.stop_sound(0);

    assert!(!looped.is_playing(0));
}

#[test]
fn the_pitch_of_a_sound_moves_voices_that_already_play() {
    let mut mixer = mixer(1.0, 0);

    mixer.play(0, false, 1.0, 1.0).unwrap();
    mixer.set_pitch(0, 2.0);

    assert_eq!(render(&mut mixer, 3), [0.125, 0.375, 0.0]);
}

#[test]
fn a_gain_is_reached_in_its_time() {
    let mut mixer = mixer(1.0, 0);

    mixer.set_gain(0, 0.0, 0.0);
    mixer.set_gain(0, 1.0, 0.04);
    mixer.play(0, true, 1.0, 1.0).unwrap();

    // Half of the way after two of four hundredths.
    assert_eq!(render(&mut mixer, 2), [0.0625, 0.125]);
}

#[test]
fn what_cannot_be_played_is_refused() {
    let mut mixer = mixer(1.0, 0);

    assert!(mixer.play(1, false, 1.0, 1.0).is_none());
    assert_eq!(mixer.voices(), 0);
}
