//! Precise collision masks of `data.win`. Whatever the original tests with `prec`
//! set, its collision events and `place_meeting` go by these; the box alone serves
//! selections, grids and distances.

use std::sync::Arc;

use glam::{Vec2, vec2};

use crate::map::Area;

/// The sprites enemies are shown with whose shape matters: the precise ones, and
/// the boxes of the others a boar changes between, which differ from its idle one.
pub const ENEMY_SPRITES: [&str; 8] = [
    "sprBoarIdle",
    "sprBoarWalk",
    "sprBoarCharge",
    "sprUndeadBoarIdle",
    "sprUndeadBoarWalk",
    "sprUndeadBoarCharge",
    "sprThunderSpirirtBoss",
    "sprIceWizardBoss",
];

/// The pixels of a sprite's box that collide, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mask {
    width: usize,
    height: usize,
    pixels: Vec<bool>,
}

impl Mask {
    /// `None` unless there is one value for every pixel of a box with some.
    pub fn new(width: usize, height: usize, pixels: Vec<bool>) -> Option<Self> {
        (width > 0 && height > 0 && width.checked_mul(height) == Some(pixels.len())).then_some(
            Self {
                width,
                height,
                pixels,
            },
        )
    }

    /// Whether the pixel under `point` collides, with the mask stretched over `area`.
    fn at(&self, area: Area, point: Vec2) -> bool {
        if !area.contains(point) {
            return false;
        }

        let share = (point - area.min) / (area.max - area.min);
        let column = ((share.x * self.width as f32) as usize).min(self.width - 1);
        let row = ((share.y * self.height as f32) as usize).min(self.height - 1);

        self.pixels[row * self.width + column]
    }
}

/// What `data.win` says of the collisions of a sprite.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Silhouette {
    /// The sprite's box around its origin.
    pub extent: Area,
    /// One mask for every picture of a precise sprite, or one for all of them;
    /// none where the box is the shape.
    pub masks: Vec<Mask>,
}

impl Silhouette {
    pub fn shape(&self, area: Area, frame: u8) -> Shape<'_> {
        let mask = match self.masks.len() {
            0 => None,
            count => self.masks.get(usize::from(frame) % count),
        };

        Shape { area, mask }
    }
}

/// The silhouette of an object, which every copy of it shares.
pub type Outline = Option<Arc<Silhouette>>;

/// Where something is and which of its box collides.
#[derive(Clone, Copy, Debug)]
pub struct Shape<'a> {
    pub area: Area,
    mask: Option<&'a Mask>,
}

impl<'a> Shape<'a> {
    /// A box with nothing cut out of it.
    pub const fn solid(area: Area) -> Self {
        Self { area, mask: None }
    }

    pub fn of(outline: Option<&'a Silhouette>, area: Area, frame: u8) -> Self {
        outline.map_or(Self::solid(area), |outline| outline.shape(area, frame))
    }

    pub fn contains(self, point: Vec2) -> bool {
        self.mask.map_or_else(
            || self.area.contains(point),
            |mask| mask.at(self.area, point),
        )
    }

    /// Whether a pixel of it whose middle lies in `region` passes `test`.
    pub(crate) fn any(self, region: Area, test: impl Fn(Vec2) -> bool) -> bool {
        let min = self.area.min.max(region.min);
        let max = self.area.max.min(region.max);
        let first = (min - 0.5).ceil();
        let count = (max - 0.5 - first).ceil().max(Vec2::ZERO);

        (0..count.y as u32).any(|row| {
            (0..count.x as u32).any(|column| {
                let point = first + vec2(column as f32, row as f32) + 0.5;

                self.contains(point) && test(point)
            })
        })
    }

    pub fn overlaps(self, other: Area) -> bool {
        self.area.overlaps(other) && (self.mask.is_none() || self.any(other, |_| true))
    }

    /// Whether two shapes share a pixel.
    pub fn meets(self, other: Shape<'_>) -> bool {
        match (self.mask, other.mask) {
            (None, None) => self.area.overlaps(other.area),
            (Some(_), None) => self.overlaps(other.area),
            (None, Some(_)) => other.overlaps(self.area),
            (Some(_), Some(_)) => {
                self.area.overlaps(other.area)
                    && self.any(other.area, |point| other.contains(point))
            }
        }
    }

    /// Whether it comes as near as `reach` to a point.
    pub fn within(self, point: Vec2, reach: f32) -> bool {
        if self.area.distance(point) > reach {
            return false;
        }

        // A pixel counts by its nearest corner or side.
        let around = Area {
            min: point - (reach + 1.0),
            max: point + (reach + 1.0),
        };

        self.mask.is_none()
            || self.any(around, |middle| {
                let pixel = Area {
                    min: middle - 0.5,
                    max: middle + 0.5,
                };

                pixel.distance(point) <= reach
            })
    }

    /// Whether a line from `from` to `to` passes over it.
    pub fn crosses(self, from: Vec2, to: Vec2) -> bool {
        if !crate::combat::crosses(self.area, from, to) {
            return false;
        }

        if self.mask.is_none() {
            return true;
        }

        let steps = from.distance(to).ceil().max(1.0) as u32;

        (0..=steps).any(|step| self.contains(from.lerp(to, step as f32 / steps as f32)))
    }
}

#[cfg(test)]
mod tests;
