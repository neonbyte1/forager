//! State of one player, independent of the window and of where input comes from.

use glam::Vec2;

use crate::combat::Fighter;

/// How far a player is moved aside to get past a corner.
const CORNER: f32 = 8.0;
/// What the game ignores when it compares numbers.
const TOLERANCE: f32 = 1e-5;

/// A pickaxe swing that is under way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swing {
    /// Seconds until it is over and the next one can start.
    pub left: f32,
    /// The direction swung in, in radians from the east, clockwise on screen.
    pub angle: f32,
    /// Whether it started in the last step, which is when it strikes.
    pub started: bool,
}

pub struct Player {
    /// Ticks until a walking player's next step is heard.
    pub(crate) step_rest: u8,
    /// Whether a driver's horn button was down.
    pub(crate) honking: bool,
    /// Position of the sprite origin, in world pixels.
    pub position: Vec2,
    /// Pixels per tick on each axis.
    pub velocity: Vec2,
    pub facing_left: bool,
    pub walking: bool,
    pub swing: Swing,
    /// The place in the hotbar of what is in hand.
    pub selected: u8,
    /// Whether the button was held in the last step.
    pub pressing: bool,
    pub fighter: Fighter,
}

impl Player {
    pub fn new(position: Vec2) -> Self {
        Self {
            step_rest: 0,
            honking: false,
            position,
            velocity: Vec2::ZERO,
            facing_left: false,
            walking: false,
            selected: 0,
            pressing: false,
            fighter: Fighter::default(),
            swing: Swing {
                left: 0.0,
                angle: 0.0,
                started: false,
            },
        }
    }

    /// Starts a swing towards `aim` once the last one is over.
    pub fn swing_towards(&mut self, aim: Option<Vec2>, seconds: f32, dt: f32) {
        self.swing.left = (self.swing.left - dt).max(0.0);
        self.swing.started = false;

        let Some(aim) = aim else {
            return;
        };

        if self.swing.left > 0.0 {
            return;
        }

        let towards = aim - self.position;

        self.swing = Swing {
            left: seconds,
            angle: towards.y.atan2(towards.x),
            started: true,
        };
        self.facing_left = towards.x < 0.0;
    }

    /// Speeds up or slows down for one tick of holding `input`.
    pub fn accelerate(&mut self, input: Vec2, pace: Pace) {
        self.walking = input != Vec2::ZERO;

        if input.x != 0.0 {
            self.facing_left = input.x < 0.0;
        }

        self.velocity.x = pace.along(self.velocity.x, input.x);
        self.velocity.y = pace.along(self.velocity.y, input.y);
    }

    /// Moves one tick at the current speed, a whole pixel at a time: any started
    /// pixel counts. Where `free` forbids a pixel the player slips round a corner
    /// of up to [`CORNER`] pixels, else stops on that axis.
    pub fn travel(&mut self, free: impl Fn(Vec2, Vec2) -> bool) {
        for axis in [Vec2::X, Vec2::Y] {
            let speed = self.velocity.dot(axis);
            let step = axis * speed.signum();
            let aside = Vec2::ONE - axis;
            let mut moved = 0.0;

            while moved < speed.abs() - TOLERANCE {
                let from = self.position;

                if free(from, from + step) {
                    self.position += step;
                    moved += 1.0;

                    continue;
                }

                if free(from, from + step - aside * CORNER) {
                    self.position -= aside;
                } else if free(from, from + step + aside * CORNER) {
                    self.position += aside;
                }

                self.velocity *= aside;

                break;
            }
        }
    }
}

/// How fast a player can walk and change speed, in pixels per tick.
#[derive(Clone, Copy, Debug)]
pub struct Pace {
    pub max_speed: f32,
    pub acceleration: f32,
    pub friction: f32,
}

impl Pace {
    /// The speed on one axis after a tick of holding `input` along it.
    fn along(self, speed: f32, input: f32) -> f32 {
        if input == 0.0 {
            return approach(speed, 0.0, self.friction);
        }

        let goal = self.max_speed.copysign(input);
        let turned = if speed * input < 0.0 {
            approach(speed, 0.0, self.friction)
        } else {
            speed
        };

        approach(turned, goal, self.acceleration)
    }
}

/// `from` moved towards `to` by at most `step`.
pub(crate) fn approach(from: f32, to: f32, step: f32) -> f32 {
    if from < to {
        (from + step).min(to)
    } else {
        (from - step).max(to)
    }
}

#[cfg(test)]
mod tests;
