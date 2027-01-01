//! What part of the world is on screen.

use forager_sim::Map;
use macroquad::prelude::*;

use crate::gui;
use crate::session::Shown;

/// Screen pixels per world pixel.
pub const SCALE: f32 = 4.0;

/// The part of the world on screen: centred between this machine's players while they
/// are in the same place, else on the first, and inside that place.
pub fn view(players: &[Shown], map: &Map) -> Rect {
    let size = vec2(screen_width(), screen_height()) / SCALE;
    let mut local = players.iter().filter(|player| player.local);
    let first = local.next().map_or(Vec2::ZERO, |player| player.position);
    let region = map.region(first);
    let together: Vec<Vec2> = std::iter::once(first)
        .chain(local.map(|player| player.position))
        .filter(|&position| region.contains(position))
        .collect();
    let middle = together.iter().sum::<Vec2>() / together.len() as f32;
    // A place smaller than the window is centred.
    let room = region.max - region.min - size;
    let corner = vec2(
        if room.x > 0.0 {
            (middle.x - size.x * 0.5).clamp(region.min.x, region.min.x + room.x)
        } else {
            region.min.x + room.x * 0.5
        },
        if room.y > 0.0 {
            (middle.y - size.y * 0.5).clamp(region.min.y, region.min.y + room.y)
        } else {
            region.min.y + room.y * 0.5
        },
    );
    // Whole screen pixels, so that tiles never drift apart.
    let corner = (corner * SCALE).round() / SCALE;

    Rect::new(corner.x, corner.y, size.x, size.y)
}

/// Where world positions fall on the screen.
#[derive(Clone, Copy)]
pub struct Lens {
    pub view: Rect,
    /// Screen pixels per world pixel.
    pub scale: f32,
}

impl Lens {
    /// Screen units per world pixel.
    pub fn zoom(self) -> f32 {
        self.scale / gui::unit()
    }

    pub fn on_screen(self, at: Vec2) -> Vec2 {
        (at - self.view.point()) * self.zoom()
    }

    pub fn in_world(self, mouse: Vec2) -> Vec2 {
        mouse / self.zoom() + self.view.point()
    }
}
