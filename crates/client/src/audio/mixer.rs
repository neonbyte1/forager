//! Mixes what is playing into the speakers' stream. Loudness is the recording's own,
//! times its sound's, its voice's and its audio group's, as GameMaker has it;
//! pitch is the sound's times the voice's.

use super::decode::{Frame, Recording, Source};

/// The game's audio groups: effects, then music.
const GROUPS: usize = 2;
/// GameMaker's default number of voices.
const MOST_VOICES: usize = 128;
const MOST_PITCH: f32 = 16.0;

/// One sound of the game.
pub struct Track {
    /// `None` where it could not be read, which is then silent.
    pub recording: Option<Recording>,
    pub volume: f32,
    pub group: usize,
}

/// What of a sound can be changed while it plays.
#[derive(Clone, Copy)]
struct Setting {
    gain: f32,
    /// Where the gain is going, and by how much for each second.
    target: f32,
    slope: f32,
    pitch: f32,
}

struct Voice {
    id: u64,
    sound: usize,
    source: Source,
    /// Frames of the source, with the part between two.
    position: f64,
    gain: f32,
    pitch: f32,
    looped: bool,
    /// The frame after which it goes back, and by how many.
    rewind: Option<(f64, f64)>,
}

/// A voice that was started, to change or stop it later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceId(u64);

pub struct Mixer {
    tracks: Vec<Track>,
    settings: Vec<Setting>,
    voices: Vec<Voice>,
    groups: [f32; GROUPS],
    /// Frames a second of the speakers.
    rate: u32,
    started: u64,
}

impl Mixer {
    pub fn new(tracks: Vec<Track>, rate: u32) -> Self {
        let settings = vec![
            Setting {
                gain: 1.0,
                target: 1.0,
                slope: 0.0,
                pitch: 1.0,
            };
            tracks.len()
        ];

        Self {
            tracks,
            settings,
            voices: Vec::new(),
            groups: [1.0; GROUPS],
            rate,
            started: 0,
        }
    }

    pub fn set_group(&mut self, group: usize, gain: f32) {
        if let Some(held) = self.groups.get_mut(group) {
            *held = gain;
        }
    }

    /// `None` if there is no such sound.
    pub fn play(&mut self, sound: usize, looped: bool, gain: f32, pitch: f32) -> Option<VoiceId> {
        let source = self.tracks.get(sound)?.recording.as_ref()?.source().ok()?;

        // Whatever plays longest gives way, loops last.
        if self.voices.len() >= MOST_VOICES {
            let oldest = self.voices.iter().position(|voice| !voice.looped);

            self.voices.remove(oldest.unwrap_or(0));
        }

        self.started += 1;
        self.voices.push(Voice {
            id: self.started,
            sound,
            source,
            position: 0.0,
            gain,
            pitch,
            looped,
            rewind: None,
        });

        Some(VoiceId(self.started))
    }

    /// `audio_sound_set_track_position` as a loop of a part: once the voice is
    /// `past` seconds into its recording it goes `back` seconds.
    pub fn rewind(&mut self, voice: VoiceId, past: f64, back: f64) {
        if let Some(held) = self.voices.iter_mut().find(|held| held.id == voice.0) {
            let rate = f64::from(held.source.rate());

            held.rewind = Some((past * rate, back * rate));
        }
    }

    pub fn stop(&mut self, voice: VoiceId) {
        self.voices.retain(|held| held.id != voice.0);
    }

    pub fn stop_sound(&mut self, sound: usize) {
        self.voices.retain(|voice| voice.sound != sound);
    }

    pub fn is_playing(&self, sound: usize) -> bool {
        self.voices.iter().any(|voice| voice.sound == sound)
    }

    pub fn set_voice(&mut self, voice: VoiceId, gain: f32) {
        if let Some(held) = self.voices.iter_mut().find(|held| held.id == voice.0) {
            held.gain = gain;
        }
    }

    /// The pitch of a sound, which every voice of it follows.
    pub fn set_pitch(&mut self, sound: usize, pitch: f32) {
        if let Some(setting) = self.settings.get_mut(sound) {
            setting.pitch = pitch;
        }
    }

    /// The gain of a sound, reached after `seconds`.
    pub fn set_gain(&mut self, sound: usize, gain: f32, seconds: f32) {
        let Some(setting) = self.settings.get_mut(sound) else {
            return;
        };

        setting.target = gain;

        if seconds > 0.0 {
            setting.slope = (gain - setting.gain).abs() / seconds;
        } else {
            setting.gain = gain;
        }
    }

    /// How many voices are playing.
    #[cfg(test)]
    pub fn voices(&self) -> usize {
        self.voices.len()
    }

    /// Fills `out`, which holds `channels` samples for each frame.
    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        out.fill(0.0);

        let frames = out.len() / channels.max(1);
        let passed = frames as f32 / self.rate as f32;

        for setting in &mut self.settings {
            if setting.gain != setting.target {
                let step = setting.slope * passed;

                setting.gain = if setting.gain < setting.target {
                    (setting.gain + step).min(setting.target)
                } else {
                    (setting.gain - step).max(setting.target)
                };
            }
        }

        let (tracks, settings, groups, rate) =
            (&self.tracks, &self.settings, &self.groups, self.rate);

        self.voices.retain_mut(|voice| {
            let track = &tracks[voice.sound];
            let setting = settings[voice.sound];
            let gain =
                track.volume * setting.gain * voice.gain * groups.get(track.group).unwrap_or(&1.0);
            let pitch = (voice.pitch * setting.pitch).clamp(0.0, MOST_PITCH);
            let step = f64::from(voice.source.rate()) / f64::from(rate) * f64::from(pitch);

            for frame in out.chunks_exact_mut(channels) {
                let Some([left, right]) = next(voice, track) else {
                    return false;
                };

                match frame {
                    [only] => *only += (left + right) * 0.5 * gain,
                    [first, second, ..] => {
                        *first += left * gain;
                        *second += right * gain;
                    }
                    [] => {}
                }

                voice.position += step;
            }

            true
        });

        for sample in out {
            *sample = sample.clamp(-1.0, 1.0);
        }
    }
}

/// The frame a voice is at, starting a looped one over at its end.
fn next(voice: &mut Voice, track: &Track) -> Option<Frame> {
    if let Some((past, back)) = voice.rewind
        && voice.position > past
    {
        // A stream only reads forward, so it is read again up to there.
        voice.source = track.recording.as_ref()?.source().ok()?;
        voice.position -= back;
    }

    let whole = voice.position as usize;
    let Some(from) = voice.source.frame(whole) else {
        if !voice.looped {
            return None;
        }

        voice.source = track.recording.as_ref()?.source().ok()?;
        voice.position = 0.0;

        return voice.source.frame(0);
    };
    let part = voice.position.fract() as f32;

    if part == 0.0 {
        return Some(from);
    }

    let to = voice.source.frame(whole + 1).unwrap_or(from);

    Some([
        from[0] + (to[0] - from[0]) * part,
        from[1] + (to[1] - from[1]) * part,
    ])
}

#[cfg(test)]
mod tests;
