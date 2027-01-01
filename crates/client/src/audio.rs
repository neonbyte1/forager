//! Everything that is heard: the recordings of the player's own game files, mixed
//! here and handed to the speakers.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use forager_assets::Assets;
use forager_sim::Sfx;
use macroquad::rand::gen_range;

pub use self::cues::{Cue, Mode, Pitch, sound, ui, world as world_cue};
pub use self::mixer::VoiceId;

use self::decode::Recording;
use self::device::Device;
use self::mixer::{Mixer, Track};
use self::music::{Director, Step};

mod cues;
mod decode;
mod device;
pub mod loops;
mod mixer;
pub mod music;

const EFFECTS_GROUP: usize = 0;
const MUSIC_GROUP: usize = 1;
/// Balanced sounds are heard once in this many windows a second, which is ten of
/// the original's ticks.
const WINDOWS_PER_SECOND: f64 = 6.0;
/// The rate mixed for where there are no speakers.
const SILENT_RATE: u32 = 44_100;

/// How loud sounds and music are, each from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volumes {
    pub sound: f32,
    pub music: f32,
}

pub struct Audio {
    mixer: Arc<Mutex<Mixer>>,
    /// Dropped, the speakers fall silent.
    _output: Option<cpal::Stream>,
    volumes: Volumes,
    window: u64,
    /// The balanced sounds heard in this window.
    windowed: Vec<u16>,
    director: Director,
    music: Option<(u16, VoiceId)>,
}

impl Audio {
    /// Silent, with a line on the terminal, if the sounds cannot be read or there
    /// are no speakers.
    pub fn load(assets: &Assets, volumes: Volumes) -> Self {
        let tracks = tracks(assets).unwrap_or_else(|error| {
            eprintln!("No sound: {error:#}");

            Vec::new()
        });
        let device = Device::default_output()
            .inspect_err(|error| eprintln!("No sound: {error:#}"))
            .ok();
        let rate = device.as_ref().map_or(SILENT_RATE, Device::rate);
        let mut mixer = Mixer::new(tracks, rate);

        // The game sets the groups' gains to the volumes of its options.
        mixer.set_group(EFFECTS_GROUP, volumes.sound);
        mixer.set_group(MUSIC_GROUP, volumes.music);

        let mixer = Arc::new(Mutex::new(mixer));
        let output = device.and_then(|device| {
            device
                .start(mixer.clone())
                .inspect_err(|error| eprintln!("No sound: {error:#}"))
                .ok()
        });

        Self {
            mixer,
            _output: output,
            volumes,
            window: 0,
            windowed: Vec::new(),
            director: Director::default(),
            music: None,
        }
    }

    fn mixer(&self) -> MutexGuard<'_, Mixer> {
        self.mixer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub const fn volumes(&self) -> Volumes {
        self.volumes
    }

    /// `audio_group_set_gain` for both groups.
    pub fn set_volumes(&mut self, volumes: Volumes) {
        if volumes == self.volumes {
            return;
        }

        self.volumes = volumes;

        let mut mixer = self.mixer();

        mixer.set_group(EFFECTS_GROUP, volumes.sound);
        mixer.set_group(MUSIC_GROUP, volumes.music);
    }

    /// Plays a recording once with its own loudness and pitch, as what depends on
    /// how near it is does.
    pub fn play_tuned(&mut self, number: u16, gain: f32, pitch: f32) {
        self.mixer().play(usize::from(number), false, gain, pitch);
    }

    /// Plays a cue at `now`, in seconds.
    pub fn play(&mut self, cue: &Cue, now: f64) {
        let Some(&number) = cue.sounds.get(gen_range(0, cue.sounds.len())) else {
            return;
        };
        let sound = usize::from(number);

        match cue.mode {
            Mode::Stop => {
                self.mixer().stop_sound(sound);

                return;
            }
            Mode::Alone if self.mixer().is_playing(sound) => return,
            Mode::Limited(percent)
                if self.mixer().is_playing(sound) && gen_range(0.0, 100.0) > f32::from(percent) =>
            {
                return;
            }
            Mode::Balanced => {
                let window = (now * WINDOWS_PER_SECOND) as u64;

                if window != self.window {
                    self.window = window;
                    self.windowed.clear();
                }

                if self.windowed.contains(&number) {
                    return;
                }

                self.windowed.push(number);
            }
            _ => {}
        }

        let mut mixer = self.mixer();
        let voice_pitch = match cue.pitch {
            Pitch::Kept => 1.0,
            Pitch::Sound(low, high) => {
                mixer.set_pitch(sound, gen_range(low, high));

                1.0
            }
            Pitch::Voice(low, high) => gen_range(low, high),
        };

        mixer.play(sound, false, 1.0, voice_pitch);
    }

    /// Plays what happened in the world. The falling of a star is a loop of the
    /// game's, which [`loops::Loops`] makes of the event.
    pub fn hear(&mut self, sfx: Sfx, now: f64) {
        if let Some(cue) = cues::world(sfx) {
            self.play(&cue, now);
        }
    }

    /// Plays a sound as it was last tuned.
    pub fn play_once(&mut self, sound: u16) {
        self.mixer().play(usize::from(sound), false, 1.0, 1.0);
    }

    pub fn is_playing(&self, sound: u16) -> bool {
        self.mixer().is_playing(usize::from(sound))
    }

    /// Has a looped voice go `back` seconds whenever it is `past` seconds in.
    pub fn rewind(&mut self, voice: VoiceId, past: f64, back: f64) {
        self.mixer().rewind(voice, past, back);
    }

    /// Starts a looped voice.
    pub fn start_loop(&mut self, sound: u16, gain: f32, pitch: f32) -> Option<VoiceId> {
        self.mixer().play(usize::from(sound), true, gain, pitch)
    }

    pub fn set_voice(&mut self, voice: VoiceId, gain: f32) {
        self.mixer().set_voice(voice, gain);
    }

    /// The pitch of a sound, which every voice of it follows.
    pub fn set_pitch(&mut self, sound: u16, pitch: f32) {
        self.mixer().set_pitch(usize::from(sound), pitch);
    }

    /// Ends every voice of a sound.
    pub fn stop_sound(&mut self, sound: u16) {
        self.mixer().stop_sound(usize::from(sound));
    }

    /// The gain of a sound, reached after `seconds`.
    pub fn set_gain(&mut self, sound: u16, gain: f32, seconds: f32) {
        self.mixer().set_gain(usize::from(sound), gain, seconds);
    }

    pub fn stop(&mut self, voice: VoiceId) {
        self.mixer().stop(voice);
    }

    /// The track that plays or is about to.
    pub fn playing(&self) -> Option<u16> {
        self.director.track()
    }

    /// `PlayMusic`.
    pub fn music(&mut self, track: u16) {
        let step = self.director.play(track);

        self.follow(step);
    }

    /// One of several tracks.
    pub fn music_of(&mut self, tracks: &[u16]) {
        if let Some(&track) = tracks.get(gen_range(0, tracks.len())) {
            self.music(track);
        }
    }

    /// Fades the music on by `seconds`.
    pub fn update(&mut self, seconds: f32) {
        let step = self.director.advance(seconds);

        self.follow(step);

        if let Some((_, voice)) = self.music {
            // The music's volume again, on top of its group's.
            let gain = self.volumes.music * self.director.fade();

            self.mixer().set_voice(voice, gain);
        }
    }

    fn follow(&mut self, step: Step) {
        let start = match step {
            Step::Nothing => return,
            Step::Start(track) => Some(track),
            Step::Stop => None,
        };

        if let Some((_, voice)) = self.music.take() {
            self.mixer().stop(voice);
        }

        self.music = start.and_then(|track| {
            let voice = self.mixer().play(usize::from(track), true, 0.0, 1.0)?;

            Some((track, voice))
        });
    }
}

fn tracks(assets: &Assets) -> anyhow::Result<Vec<Track>> {
    Ok(assets
        .sounds()?
        .into_iter()
        .map(|sound| {
            let recording = Recording::read(sound.data)
                .inspect_err(|error| eprintln!("Sound {}: {error:#}", sound.name))
                .ok();

            Track {
                recording,
                volume: sound.volume,
                group: sound.group,
            }
        })
        .collect())
}

#[cfg(test)]
mod tests;
