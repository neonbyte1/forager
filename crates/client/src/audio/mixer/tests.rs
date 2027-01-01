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
fn the_pitch_of_a_sound_moves_voices_that_already_play() {
    let mut mixer = mixer(1.0, 0);

    mixer.play(0, false, 1.0, 1.0).unwrap();
    mixer.set_pitch(0, 2.0);

    assert_eq!(render(&mut mixer, 3), [0.125, 0.375, 0.0]);
}

#[test]
fn what_cannot_be_played_is_refused() {
    let mut mixer = mixer(1.0, 0);

    assert!(mixer.play(1, false, 1.0, 1.0).is_none());
    assert_eq!(mixer.voices(), 0);
}
