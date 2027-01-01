//! What music plays when: `PlayMusic` fades a second out and a second in, and the
//! places, the time of day and bosses ask for tracks.

/// Seconds one way of a fade.
const FADE_SECONDS: f32 = 1.0;

pub mod track {
    pub const DAY: [u16; 4] = [199, 200, 201, 202];
    pub const MENU: [u16; 6] = [199, 200, 201, 202, 203, 204];
    pub const NEW_GAME: u16 = 199;
    pub const NIGHT: u16 = 205;
    pub const HOP_FROG: u16 = 207;
    pub const ANCIENT_TOMB: u16 = 206;
    pub const CRYSTAL_CAVE: u16 = 208;
    pub const FIRE_TEMPLE: u16 = 209;
    pub const SPACE_TOWER: u16 = 210;
    pub const SKULL_MAZE: u16 = 211;
    pub const BOSS: u16 = 212;
    pub const MUSEUM: u16 = 213;
    pub const DRUID_TREE: u16 = 214;
    pub const CREDITS: u16 = 215;
    pub const VOID: u16 = 217;
}

/// What the music is to do with a voice after a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Start this track, looped.
    Start(u16),
    /// Stop the track that plays.
    Stop,
    Nothing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    #[default]
    Idle,
    In,
    Playing,
    Out,
}

#[derive(Debug, Default)]
pub struct Director {
    state: State,
    current: Option<u16>,
    next: Option<u16>,
    fade: f32,
}

impl Director {
    /// The track asked for last, or the one playing.
    pub const fn track(&self) -> Option<u16> {
        match self.next {
            Some(next) => Some(next),
            None => self.current,
        }
    }

    /// `PlayMusic`: nothing if it is the track that is on.
    pub fn play(&mut self, track: u16) -> Step {
        if self.current == Some(track) {
            return Step::Nothing;
        }

        self.next = Some(track);

        if self.state == State::Idle {
            self.state = State::In;

            return Step::Start(track);
        }

        self.state = State::Out;

        Step::Nothing
    }

    /// Fades on by `seconds`.
    pub fn advance(&mut self, seconds: f32) -> Step {
        match self.state {
            State::Idle => {
                self.fade = 0.0;
            }
            State::Playing => self.fade = 1.0,
            State::In => {
                self.fade += seconds / FADE_SECONDS;

                if self.fade >= 1.0 {
                    self.fade = 1.0;
                    self.state = State::Playing;
                    self.current = self.next;
                }
            }
            State::Out => {
                self.fade -= seconds / FADE_SECONDS;

                if self.fade <= 0.0 {
                    self.fade = 0.0;

                    let Some(next) = self.next else {
                        self.state = State::Idle;

                        return Step::Stop;
                    };

                    self.current = Some(next);
                    self.state = State::In;

                    return Step::Start(next);
                }
            }
        }

        Step::Nothing
    }

    /// How far in the track is, from 0 to 1.
    pub const fn fade(&self) -> f32 {
        self.fade
    }
}

#[cfg(test)]
mod tests;
