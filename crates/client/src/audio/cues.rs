//! Which recording each thing that is heard plays, and how: the original's play sites,
//! with their pitches. Numbers are those of the sounds in `data.win`.

/// Numbers of sounds the client plays or stops by itself.
pub mod sound {
    pub const THUNDER: u16 = 198;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pitch {
    /// Whatever the sound was last given, as the original leaves it.
    Kept,
    /// Given to the sound, which keeps it.
    Sound(f32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Play,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    /// One of these, picked at random.
    pub sounds: &'static [u16],
    pub pitch: Pitch,
    pub mode: Mode,
}

const fn cue(sounds: &'static [u16], pitch: Pitch, mode: Mode) -> Cue {
    Cue {
        sounds,
        pitch,
        mode,
    }
}

const fn kept(sounds: &'static [u16]) -> Cue {
    cue(sounds, Pitch::Kept, Mode::Play)
}

const fn tuned(sounds: &'static [u16], low: f32, high: f32) -> Cue {
    cue(sounds, Pitch::Sound(low, high), Mode::Play)
}

/// The original's usual spread of pitches.
const fn varied(sounds: &'static [u16]) -> Cue {
    tuned(sounds, 0.9, 1.1)
}

/// The sounds of menus and prompts.
pub mod ui {
    use super::{Cue, kept, tuned, varied};

    /// A pointer moving over something, in the menus built of the original's parts.
    pub const HOVER: Cue = varied(&[163]);
    /// The same in the other menus.
    pub const MOVE: Cue = tuned(&[163], 0.85, 1.15);
    pub const CANCEL: Cue = varied(&[168]);
    pub const SCROLL: Cue = tuned(&[169], 0.85, 1.15);
    /// `sndUiScroll` as the wardrobe turns a garment over.
    pub const TURN: Cue = varied(&[169]);
    pub const TRANSFER: Cue = kept(&[169]);
    pub const SELECT: Cue = varied(&[170]);
    pub const CONFIRM: Cue = varied(&[171]);
    pub const CHOOSE_SKILL: Cue = kept(&[173]);
    pub const SKILL_VIEW: Cue = varied(&[176]);
    pub const BUILD_OPEN: Cue = tuned(&[178], 1.0, 1.0);
    pub const BUILD_CLOSE: Cue = tuned(&[179], 1.0, 1.0);
    pub const BUILD_HOVER: Cue = varied(&[180]);
    pub const CATEGORY_HOVER: Cue = varied(&[181]);
    pub const CHEST_JINGLE: Cue = kept(&[139]);
    pub const ITEM_GET: Cue = kept(&[140]);
    pub const ITEM_GET_ECHO: Cue = kept(&[141]);
    pub const DIALOGUE: Cue = tuned(&[163], 0.85, 1.15);

    /// `sndUiScroll` as a bundle takes an item.
    pub const fn donation(pitch: f32) -> Cue {
        super::tuned(&[169], pitch, pitch)
    }

    /// `sndTriviaAnswer`.
    pub const TRIVIA_ANSWER: Cue = tuned(&[53], 0.85, 1.15);
    /// `sndDialogue` as the dialogue box types.
    pub const TYPING: Cue = tuned(&[163], 0.9, 1.1);
}
