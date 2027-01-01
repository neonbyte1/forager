//! The time of day, which the overworld goes by.

use crate::{TICKS_PER_SECOND, Vec2, World};

const SECOND: u32 = TICKS_PER_SECOND as u32;
/// Ticks of dawn, day, dusk and night, in the order the save numbers them.
const LENGTHS: [u32; 4] = [60 * SECOND, 180 * SECOND, 60 * SECOND, 120 * SECOND];
const DAWN: u8 = 0;
pub(crate) const DAY: u8 = 1;
const DUSK: u8 = 2;
pub(crate) const NIGHT: u8 = 3;
/// Ticks a slept tick counts for.
const HURRY: u32 = 35;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    /// Dawn, day, dusk and night are 0 to 3.
    state: u8,
    /// Ticks into it.
    timer: u32,
    /// Ticks the game has run, which the timed modes show.
    run: u32,
    /// Whether the run of a timed mode is over, which stops its time.
    finished: bool,
    /// Set while a night is slept through, until day comes.
    hurried: bool,
}

impl Default for Clock {
    /// A new game starts in daylight.
    fn default() -> Self {
        Self {
            state: DAY,
            timer: 0,
            run: 0,
            finished: false,
            hurried: false,
        }
    }
}

impl Clock {
    /// `None` for a state the game does not have.
    pub fn new(state: u8, timer: u32) -> Option<Self> {
        (usize::from(state) < LENGTHS.len()).then_some(Self {
            state,
            timer,
            run: 0,
            finished: false,
            hurried: false,
        })
    }

    /// The same time of day in a game that has run for `run` ticks.
    pub const fn with_run(mut self, run: u32, finished: bool) -> Self {
        self.run = run;
        self.finished = finished;

        self
    }

    pub const fn run(self) -> u32 {
        self.run
    }

    pub const fn finished(self) -> bool {
        self.finished
    }

    pub const fn state(self) -> u8 {
        self.state
    }

    pub const fn timer(self) -> u32 {
        self.timer
    }

    pub(crate) fn tick(&mut self) {
        self.timer = self
            .timer
            .saturating_add(if self.hurried { HURRY } else { 1 });

        if !self.finished {
            self.run = self.run.saturating_add(1);
        }

        if self.timer >= LENGTHS[usize::from(self.state)] {
            self.timer = 0;
            self.state = (self.state + 1) % LENGTHS.len() as u8;
            self.hurried &= self.state != DAY;
        }
    }

    /// Lets a night slept through pass fast.
    pub(crate) fn hurry(&mut self) {
        self.hurried = true;
    }

    /// It is always night in the Void.
    pub(crate) fn hold_night(&mut self) {
        self.state = NIGHT;
    }

    /// How far the present part of the day has gone, from 0 to 1.
    pub fn share(self) -> f32 {
        (self.timer as f32 / LENGTHS[usize::from(self.state)] as f32).min(1.0)
    }

    /// The later half of dusk, the night and the earlier half of dawn.
    pub fn is_night(self) -> bool {
        let half = LENGTHS[usize::from(self.state)] / 2;

        match self.state {
            NIGHT => true,
            DUSK => self.timer > half,
            DAWN => self.timer <= half,
            _ => false,
        }
    }
}

impl World {
    pub const fn clock(&self) -> Clock {
        self.clock
    }

    pub const fn set_clock(&mut self, clock: Clock) {
        self.clock = clock;
    }

    /// Whether it is night where `position` is; indoors it never is.
    pub fn is_night(&self, position: Vec2) -> bool {
        self.outdoors(position) && self.clock.is_night()
    }
}
