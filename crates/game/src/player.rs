//! State of one player, independent of the window and of where input comes from.

use macroquad::math::Vec2;

/// World pixels per second.
pub const SPEED: f32 = 60.0;

pub struct Player {
    /// Position of the sprite origin, in world pixels.
    pub position: Vec2,
    pub facing_left: bool,
    pub walking: bool,
}

impl Player {
    pub const fn new(position: Vec2) -> Self {
        Self {
            position,
            facing_left: false,
            walking: false,
        }
    }

    /// Moves towards `input`, staying between the origin and `bounds`.
    pub fn update(&mut self, input: Vec2, dt: f32, bounds: Vec2) {
        let direction = input.normalize_or_zero();

        self.walking = direction != Vec2::ZERO;

        if direction.x != 0.0 {
            self.facing_left = direction.x < 0.0;
        }

        self.position = (self.position + direction * SPEED * dt).clamp(Vec2::ZERO, bounds);
    }
}

#[cfg(test)]
mod tests;
