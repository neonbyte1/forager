//! The time of day, which the overworld goes by.

use crate::{TICKS_PER_SECOND, Vec2, World};

const SECOND: u32 = TICKS_PER_SECOND as u32;
/// Ticks of dawn, day, dusk and night, in the order the save numbers them.
const LENGTHS: [u32; 4] = [60 * SECOND, 180 * SECOND, 60 * SECOND, 120 * SECOND];
const DAWN: u8 = 0;
const DAY: u8 = 1;
const DUSK: u8 = 2;
const NIGHT: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    /// Dawn, day, dusk and night are 0 to 3.
    state: u8,
    /// Ticks into it.
    timer: u32,
}

impl Default for Clock {
    /// A new game starts in daylight.
    fn default() -> Self {
        Self {
            state: DAY,
            timer: 0,
        }
    }
}

impl Clock {
    /// `None` for a state the game does not have.
    pub fn new(state: u8, timer: u32) -> Option<Self> {
        (usize::from(state) < LENGTHS.len()).then_some(Self { state, timer })
    }

    pub const fn state(self) -> u8 {
        self.state
    }

    pub const fn timer(self) -> u32 {
        self.timer
    }

    pub(crate) fn tick(&mut self) {
        self.timer = self.timer.saturating_add(1);

        if self.timer >= LENGTHS[usize::from(self.state)] {
            self.timer = 0;
            self.state = (self.state + 1) % LENGTHS.len() as u8;
        }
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

    /// From 0 in daylight to 1 in the night, changing through dusk and dawn.
    pub fn darkness(self) -> f32 {
        let share = self.timer as f32 / LENGTHS[usize::from(self.state)] as f32;

        match self.state {
            NIGHT => 1.0,
            DUSK => share.min(1.0),
            DAWN => (1.0 - share).max(0.0),
            _ => 0.0,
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
