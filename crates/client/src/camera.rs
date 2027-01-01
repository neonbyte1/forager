//! The view of the world as Forager 4.1.9 moves it: eased towards a snapped target
//! between the players and what they look at, zoomed by what is open.

use forager_sim::Map;
use macroquad::prelude::*;

use crate::gui;

/// World pixels the original's view spans at a zoom factor of one, per screen unit.
const UNITS_PER_PIXEL: f32 = 1280.0 / 365.714_3;
/// The factors of the zoom option's 0, 25, 50, 75 and 100.
const ZOOMS: [f32; 5] = [1.75, 1.35, 1.0, 0.85, 0.65];
const ZOOM_STEP: f64 = 25.0;

/// The factor of a zoom setting.
pub fn zoom_of(setting: f64) -> f32 {
    let place = (setting.max(0.0) / ZOOM_STEP) as usize;

    ZOOMS[place.min(ZOOMS.len() - 1)]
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

/// Inside buildings.
pub const ROOM_ZOOM: f32 = 1.0;
/// The targets are rounded to this many world pixels.
const SNAP: f32 = 6.0;
/// Shares of the way covered each tick.
const FOLLOW: f32 = 0.1;
const ZOOMING: f32 = 0.08;
const TICKS_PER_SECOND: f32 = 60.0;

#[derive(Default)]
pub struct Camera {
    /// Where it looks, once it has looked anywhere, and in which place.
    at: Option<(Vec2, Vec2)>,
    factor: Option<f32>,
}

/// What to look at.
pub struct Sight {
    /// The players of this machine that are in one place.
    pub player: Vec2,
    /// What else draws the eye: a ghost, a chest, a land to buy.
    pub other: Option<Vec2>,
    pub mouse: Option<Vec2>,
    pub zoom: f32,
}

impl Camera {
    /// The part of the world on screen and screen pixels per world pixel.
    pub fn follow(&mut self, sight: &Sight, map: &Map, elapsed: f32) -> (Rect, f32) {
        let ticks = elapsed * TICKS_PER_SECOND;
        let share = |each: f32| 1.0 - (1.0 - each).powf(ticks);
        let factor = self.factor.map_or(sight.zoom, |factor| {
            factor + (sight.zoom - factor) * share(ZOOMING)
        });

        self.factor = Some(factor);

        let scale = gui::unit() * UNITS_PER_PIXEL / factor;
        let size = vec2(screen_width(), screen_height()) / scale;
        let region = map.region(sight.player);
        let other = sight.other.unwrap_or(sight.player);
        let mut sum = sight.player + other * 3.0;
        let mut count = 4.0;

        if let Some(mouse) = sight.mouse {
            sum += mouse;
            count += 1.0;
        }

        let target = (sum / count / SNAP).round() * SNAP;
        let at = match self.at {
            // Another place is not slid to.
            Some((at, place)) if place == region.min => at.lerp(target, share(FOLLOW)),
            _ => target,
        };

        self.at = Some((at, region.min));

        let room = region.max - region.min - size;
        // A place smaller than the window is centred.
        let clamped = |at: f32, low: f32, room: f32| {
            if room > 0.0 {
                at.clamp(low, low + room)
            } else {
                low + room * 0.5
            }
        };
        let corner = at - size * 0.5;
        let corner = vec2(
            clamped(corner.x, region.min.x, room.x),
            clamped(corner.y, region.min.y, room.y),
        );
        // Whole screen pixels, so that tiles never drift apart.
        let corner = (corner * scale).round() / scale;

        (Rect::new(corner.x, corner.y, size.x, size.y), scale)
    }
}
