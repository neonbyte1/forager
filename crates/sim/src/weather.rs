//! Snow, dust, rain and smoke: each counts down to a spell over its own part of the
//! world, as `WeatherControl` of Forager 4.1.9 has it. Rain brings lightning, which
//! only shows and thunders.

use glam::Vec2;

use crate::map::{LAND_TILES, TILE};
use crate::{TICKS_PER_SECOND, World, vec2};

/// The kinds, which also number the arrays below.
pub const SNOW: usize = 0;
pub const DUST: usize = 1;
pub const RAIN: usize = 2;
pub const SMOKE: usize = 3;
pub const WEATHERS: usize = 4;

const MINUTE: u32 = 60 * TICKS_PER_SECOND as u32;
/// Ticks until the first spell of a new game, at most.
const FIRST_WITHIN: u32 = 30 * MINUTE;
/// Ticks a spell lasts, and until the next one.
const LASTS: (u32, u32) = (2 * MINUTE, 6 * MINUTE);
const BETWEEN: (u32, u32) = (15 * MINUTE, 30 * MINUTE);
/// How much of full strength a spell gains each tick.
const FADE: f32 = 0.0003;
/// The rate of each kind: below zero, one particle in that many ticks.
const RATES: [(f32, f32); WEATHERS] = [(-10.0, -5.0), (-4.0, -6.0), (-3.0, -5.0), (-6.0, -4.0)];
/// The strength from which rain throws lightning.
const STORMY: f32 = 0.35;
/// Ticks before the end of a spell of rain at which the first lightning comes, and
/// between two.
const FIRST_BOLT: (f32, f32) = (600.0, 1200.0);
const BOLT_GAP: (u32, u32) = (450, 900);
const BOLT_LASTS: (u32, u32) = (20, 40);
/// How far below a player's lightning may strike: half the view and a margin.
const BOLT_BELOW: f32 = 118.0;
/// Width of the strips the weathers lie in: two lands.
const STRIP: f32 = 2.0 * LAND_TILES as f32 * TILE;

/// A spell over its part of the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spell {
    /// Ticks it still lasts.
    pub left: u32,
    /// From nothing to full.
    pub strength: f32,
    /// `1 / -rate` particles a tick at full strength.
    pub rate: f32,
}

/// A lightning strike on its way out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bolt {
    pub at: Vec2,
    pub left: u8,
}

/// What is kept about one kind of weather.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sky {
    /// Ticks until the next spell, while none is on.
    pub timers: [f32; WEATHERS],
    pub spells: [Option<Spell>; WEATHERS],
    /// Ticks of the rain left at which the next lightning comes.
    next_bolt: u32,
}

/// Where a kind of weather falls on an overworld of this size.
pub fn region(kind: usize, size: Vec2) -> (Vec2, Vec2) {
    match kind {
        SNOW => (Vec2::ZERO, vec2(size.x, STRIP)),
        DUST => (vec2(size.x - STRIP, STRIP), vec2(size.x, size.y - STRIP)),
        RAIN => (vec2(0.0, STRIP), vec2(size.x - STRIP, size.y - STRIP)),
        _ => (vec2(0.0, size.y - STRIP), size),
    }
}

impl World {
    /// The countdowns as the save keeps them.
    pub const fn weather_timers(&self) -> [f32; WEATHERS] {
        self.sky.timers
    }

    pub fn set_weather_timers(&mut self, timers: [f32; WEATHERS]) {
        self.sky = Sky {
            timers: timers.map(|timer| {
                if timer.is_finite() {
                    timer.max(0.0)
                } else {
                    0.0
                }
            }),
            ..Sky::default()
        };
    }

    /// A new game waits a while for each kind.
    pub(crate) fn fresh_weather(&mut self) {
        for kind in 0..WEATHERS {
            self.sky.timers[kind] = self.sky_rng.range(0, FIRST_WITHIN) as f32;
        }
    }

    /// One tick of the weather. In the Void the countdowns run on but spells neither
    /// pass nor are seen.
    pub(crate) fn run_weather(&mut self) {
        let void = self.in_void();

        self.run_bolts();

        for kind in 0..WEATHERS {
            let Some(mut spell) = self.sky.spells[kind] else {
                if self.sky.timers[kind] > 0.0 {
                    self.sky.timers[kind] = (self.sky.timers[kind] - 1.0).max(0.0);
                }

                if self.sky.timers[kind] <= 0.0 {
                    self.break_out(kind);
                }

                continue;
            };

            if void {
                continue;
            }

            spell.left = spell.left.saturating_sub(1);

            if spell.left == 0 {
                self.sky.spells[kind] = None;
                self.sky.timers[kind] = self.sky_rng.range(BETWEEN.0, BETWEEN.1) as f32;

                continue;
            }

            let target = if spell.left <= 1 { 0.0 } else { 1.0 };

            spell.strength += (target - spell.strength).clamp(-FADE, FADE);
            self.sky.spells[kind] = Some(spell);

            if kind == RAIN && spell.left <= self.sky.next_bolt && spell.strength > STORMY {
                self.strike_lightning(spell.left);
            }
        }

        let scene = &mut self.arena.scene;

        scene.weather = self.sky.spells.map(|spell| {
            spell
                .filter(|_| !void)
                .map(|spell| (spell.strength, spell.rate))
        });
    }

    fn break_out(&mut self, kind: usize) {
        let rate = self.sky_rng.between(RATES[kind].0, RATES[kind].1);
        let left = self.sky_rng.range(LASTS.0, LASTS.1);

        self.sky.spells[kind] = Some(Spell {
            left,
            strength: 0.0,
            rate,
        });

        if kind == RAIN {
            let before = self.sky_rng.between(FIRST_BOLT.0, FIRST_BOLT.1) as u32;

            self.sky.next_bolt = left.saturating_sub(before);
        }
    }

    fn strike_lightning(&mut self, left: u32) {
        let (low, high) = region(RAIN, self.map.overworld_size());
        let bottom = self
            .players
            .values()
            .next()
            .map_or(high.y, |player| player.position.y + BOLT_BELOW);
        let at = vec2(
            self.sky_rng.between(low.x, high.x),
            self.sky_rng.between(low.y, bottom.max(low.y)),
        );
        let lasts = self.sky_rng.range(BOLT_LASTS.0, BOLT_LASTS.1) as u8;

        self.arena.scene.bolts.push(Bolt { at, left: lasts });
        self.sky.next_bolt = left.saturating_sub(self.sky_rng.range(BOLT_GAP.0, BOLT_GAP.1));
    }

    fn run_bolts(&mut self) {
        self.arena.scene.bolts.retain_mut(|bolt| {
            bolt.left = bolt.left.saturating_sub(1);

            bolt.left > 0
        });
    }
}

#[cfg(test)]
mod tests;
