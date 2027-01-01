//! What the player's character says to themselves.

use super::Line;
use crate::{PlayerId, Vec2, World};

/// Ticks after the first closing of the player menu before the first remark.
const WELCOME_DELAY: u16 = 60;
/// Of the energy's most, below which hunger is remarked on.
const HUNGRY_SHARE: f32 = 0.2;
const HUNGRY_PERCENT: f32 = 0.25;
const EXHAUSTED_PERCENT: f32 = 30.0;
const HUNGRY_LINES: [u8; 4] = [1, 2, 3, 4];
const RICH_COINS: f64 = 35.0;
const SKILLED_LEVEL: u32 = 3;
const SKILLED_POINTS: u32 = 2;
/// The remark about a full bag is made this near what is left, and not every tick.
const FULL_REACH: f32 = 24.0;
const FULL_PERIOD: u32 = 30;
/// The shovel from which planting is not explained.
const GOOD_SHOVEL: u16 = 187;

const WELCOME: u8 = 0;
const PLANTED: u8 = 5;
pub(crate) const FULL: u8 = 6;
const RICH: u8 = 7;
pub(crate) const LOCKED: u8 = 8;
const SKILLED: u8 = 10;
/// Which of `Puzzles` remembers which.
const RICH_HINT: usize = 0;
const WELCOME_HINT: usize = 1;
const PLANT_HINT: usize = 2;
const SKILL_HINT: usize = 3;

#[derive(Default)]
pub(crate) struct Barks {
    /// Ticks until the welcome, once the menu was closed.
    welcome: Option<u16>,
}

impl World {
    /// Which first remarks were made.
    pub const fn hints(&self) -> [bool; 4] {
        self.story.hints
    }

    pub const fn set_hints(&mut self, hints: [bool; 4]) {
        self.story.hints = hints;
    }

    pub(crate) fn bark(&mut self, player: PlayerId, line: u8) {
        self.say(
            player,
            None,
            vec![Line::Key(format!("dialoguePlayer{line}"))],
            None,
        );
    }

    /// The first player is the one whose remarks the save remembers.
    fn host(&self) -> Option<PlayerId> {
        self.players.keys().next().copied()
    }

    /// Something lies at the feet of somebody whose inventory has no room for it.
    pub(crate) fn bark_full(&mut self, at: Vec2) {
        let near = self
            .players
            .iter()
            .find(|(_, player)| player.position.distance(at) <= FULL_REACH)
            .map(|(&id, _)| id);

        if let Some(player) = near
            && self.ticks.is_multiple_of(FULL_PERIOD)
        {
            self.bark(player, FULL);
        }
    }

    /// A chest at `at` stayed shut for want of a key.
    pub(crate) fn bark_locked(&mut self, at: Vec2) {
        let nearest = self
            .players
            .iter()
            .min_by(|(_, a), (_, b)| a.position.distance(at).total_cmp(&b.position.distance(at)))
            .map(|(&id, _)| id);

        if let Some(player) = nearest {
            self.bark(player, LOCKED);
        }
    }

    /// The player menu was closed.
    pub fn menu_closed(&mut self, player: PlayerId) {
        if !self.story.hints[WELCOME_HINT] && self.host() == Some(player) {
            self.story.barks.welcome = Some(WELCOME_DELAY);
        }
    }

    pub(crate) fn planted(&mut self, player: PlayerId) {
        let shovel = self
            .worn(crate::SHOVEL)
            .and_then(crate::registry::item_of)
            .map_or(0, |item| item.number);

        if !self.story.hints[PLANT_HINT] && shovel < GOOD_SHOVEL {
            self.story.hints[PLANT_HINT] = true;
            self.bark(player, PLANTED);
        }
    }

    /// Energy just went into something.
    pub(crate) fn exhaustion(&mut self, player: PlayerId) {
        if self.hungry() && self.rng.between(0.0, 100.0) <= EXHAUSTED_PERCENT {
            self.complain(player);
        }
    }

    fn hungry(&self) -> bool {
        self.vitals.energy <= self.vitals.max_energy * HUNGRY_SHARE
    }

    fn complain(&mut self, player: PlayerId) {
        if let Some(line) = self.rng.pick(&HUNGRY_LINES) {
            self.bark(player, line);
        }
    }

    pub(super) fn run_barks(&mut self) {
        let Some(host) = self.host() else {
            return;
        };

        if let Some(left) = self.story.barks.welcome {
            let left = left.saturating_sub(1);

            self.story.barks.welcome = (left > 0).then_some(left);

            if left == 0 && !self.story.hints[WELCOME_HINT] {
                self.story.hints[WELCOME_HINT] = true;
                self.bark(host, WELCOME);
            }
        }

        if self.hungry() && self.rng.between(0.0, 100.0) <= HUNGRY_PERCENT {
            self.complain(host);
        }

        if !self.story.hints[RICH_HINT]
            && self.inventory.coins >= RICH_COINS
            && self.character.lands == 1
            && !self.character.is_single_island()
        {
            self.story.hints[RICH_HINT] = true;
            self.bark(host, RICH);
        }

        if !self.story.hints[SKILL_HINT]
            && self.vitals.level >= SKILLED_LEVEL
            && self.vitals.points >= SKILLED_POINTS
        {
            self.story.hints[SKILL_HINT] = true;
            self.bark(host, SKILLED);
        }
    }
}
