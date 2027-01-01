//! State of one player, independent of the window and of where input comes from.

use glam::Vec2;

use crate::combat::Fighter;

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
    /// Position of the sprite origin, in world pixels.
    pub position: Vec2,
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
            position,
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

    /// Moves one tick towards `input` at `speed` pixels per tick, staying between the
    /// origin and `bounds`.
    pub fn update(&mut self, input: Vec2, speed: f32, bounds: Vec2) {
        let direction = input.normalize_or_zero();

        self.walking = direction != Vec2::ZERO;

        if direction.x != 0.0 {
            self.facing_left = direction.x < 0.0;
        }

        self.position = (self.position + direction * speed).clamp(Vec2::ZERO, bounds);
    }
}

#[cfg(test)]
mod tests;
