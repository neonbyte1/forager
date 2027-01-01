//! The card that announces a boss, moving as Forager 4.1.9's does.

use std::collections::BTreeSet;

use forager_sim::{Enemy, Species};
use macroquad::prelude::*;

use crate::font::Font;

const TICKS_PER_SECOND: f32 = 60.0;
/// Where the card starts above the window and the height it comes to.
const START: f32 = -32.0;
const REST: f32 = 128.0;
const GROWN: f32 = 3.0;
/// Ticks the growing takes.
const GROWING: f32 = 72.0;
const SHOWN: f32 = 480.0;
const FADE: f32 = 0.05;
const BAND_ABOVE: f32 = 16.0;
const BAND_BELOW: f32 = 16.0;
const NAME_ASIDE: f32 = 9.0;
const NAME_BELOW: f32 = 20.0;
/// The share of a growth the elastic's swing lasts, and where it starts.
const PERIOD: f32 = 0.3;

/// The names the game gives its bosses.
pub const fn title(species: Species) -> Option<&'static str> {
    match species {
        Species::ThunderBoss => Some("thunder elemental"),
        Species::WizrobBoss => Some("ice wizard"),
        Species::DemonBoss => Some("great demon"),
        Species::SlimeKing => Some("slime king"),
        Species::SkeletonKing => Some("skeleton king"),
        Species::DarkBeet => Some("dark beet"),
        Species::ToxicGuardian => Some("toxic guardian"),
        _ => None,
    }
}

struct Card {
    name: &'static str,
    ticks: f32,
    y: f32,
    alpha: f32,
}

#[derive(Default)]
pub struct Intro {
    card: Option<Card>,
    /// The bosses of sigils already announced.
    seen: BTreeSet<u32>,
}

/// Overshoots and settles, from nothing to [`GROWN`].
fn elastic(ticks: f32) -> f32 {
    let share = ticks / GROWING;

    if share >= 1.0 {
        return GROWN;
    }

    if share <= 0.0 {
        return 0.0;
    }

    let turn = (share - PERIOD / 4.0) * std::f32::consts::TAU / PERIOD;

    GROWN * (2.0_f32.powf(-10.0 * share) * turn.sin() + 1.0)
}

impl Intro {
    pub fn announce(&mut self, name: &'static str) {
        self.card = Some(Card {
            name,
            ticks: 0.0,
            y: START,
            alpha: 1.0,
        });
    }

    /// Announces the bosses of sigils as they appear.
    pub fn watch(&mut self, enemies: &[Enemy]) {
        for enemy in enemies.iter().filter(|enemy| enemy.species.is_overlord()) {
            if self.seen.insert(enemy.id)
                && let Some(name) = title(enemy.species)
            {
                self.announce(name);
            }
        }
    }

    pub fn draw(&mut self, font: &Font, elapsed: f32) {
        let Some(card) = &mut self.card else {
            return;
        };
        let steps = elapsed * TICKS_PER_SECOND;

        card.ticks += steps;

        let scale = elastic(card.ticks);

        card.y = (card.y + scale * steps).min(REST);

        if card.ticks > SHOWN {
            card.alpha -= FADE * steps;
        }

        if card.alpha <= 0.0 {
            self.card = None;

            return;
        }

        let top = card.y - BAND_ABOVE * scale;

        draw_rectangle(
            0.0,
            top,
            screen_width(),
            card.y + BAND_BELOW - top,
            Color::new(0.0, 0.0, 0.0, card.alpha * 0.5),
        );
        font.draw(
            card.name,
            vec2(
                screen_width() * 0.5 + NAME_ASIDE * scale,
                card.y + NAME_BELOW,
            ),
            scale,
            Color::new(1.0, 1.0, 1.0, card.alpha),
        );
    }
}
