//! Hearts of each player: being hurt, rolling out of the way, dying and coming back.

use glam::Vec2;

use crate::vitals::buff;
use crate::{PlayerId, World, vec2};

/// Ticks nothing can hurt a player after a blow.
const SAFE_TICKS: u16 = 120;
const ROLL_SAFE_TICKS: u16 = 18;
const ROLL_TICKS: u16 = 12;
const ROLL_REST_TICKS: u16 = 48;
/// A roll is this much faster than walking.
pub(crate) const ROLL_SPEED: f32 = 4.0;
/// Ticks until a dead player is back.
const RESPAWN_TICKS: u16 = 180;
const FAIRY: &str = "Forager.bottledfairy";

/// What a mirror is told about a player's fight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FighterState {
    pub hp: u8,
    pub safe: u16,
    pub frozen: u16,
    pub dead: u16,
    pub draw: u16,
    pub riding: bool,
}

impl World {
    /// Takes over what the owner of the world says about a player of a mirror.
    pub fn mirror_fighter(&mut self, id: PlayerId, state: FighterState) {
        if let Some(player) = self.players.get_mut(&id) {
            let fighter = &mut player.fighter;

            fighter.hp = state.hp;
            fighter.safe = state.safe;
            fighter.frozen = state.frozen;
            fighter.dead = state.dead;
            fighter.draw = state.draw;
            fighter.riding = state.riding;
        }
    }

    /// Starts a roll the way the player walks or looks.
    pub fn roll(&mut self, id: PlayerId) {
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        let fighter = &mut player.fighter;

        if fighter.dead > 0 || fighter.frozen > 0 || fighter.roll_rest > 0 {
            return;
        }

        fighter.roll = ROLL_TICKS;
        fighter.roll_rest = ROLL_REST_TICKS;
        fighter.safe = fighter.safe.max(ROLL_SAFE_TICKS);
        fighter.roll_way = if fighter.heading == Vec2::ZERO {
            vec2(if player.facing_left { -1.0 } else { 1.0 }, 0.0)
        } else {
            fighter.heading
        };
    }

    /// Takes hearts from a player unless they are safe or dodge. Says whether it did.
    pub fn hurt_player(&mut self, id: PlayerId, hearts: u8) -> bool {
        let dodge = self.dodge_percent();
        let Some(fighter) = self.players.get(&id).map(|player| &player.fighter) else {
            return false;
        };

        if fighter.dead > 0 || fighter.safe > 0 || fighter.hp == 0 {
            return false;
        }

        let hp = fighter.hp;
        let dodged = self.rng.percent(dodge);

        if let Some(player) = self.players.get_mut(&id) {
            player.fighter.safe = SAFE_TICKS;
        }

        if dodged {
            return false;
        }

        let left = hp.saturating_sub(hearts);

        self.set_hp(id, left);

        if left == 0 {
            self.fall(id);
        }

        true
    }

    /// The hearts of the save are those of whoever has been here longest.
    pub(crate) fn set_hp(&mut self, id: PlayerId, hp: u8) {
        if self.players.keys().next() == Some(&id) {
            self.vitals.hp = hp;
        }

        if let Some(player) = self.players.get_mut(&id) {
            player.fighter.hp = hp;
        }
    }

    pub(crate) fn heal(&mut self, id: PlayerId, hearts: u8) {
        let Some(player) = self.players.get(&id) else {
            return;
        };

        if player.fighter.dead == 0 {
            let hp = player
                .fighter
                .hp
                .saturating_add(hearts)
                .min(self.vitals.max_hp);

            self.set_hp(id, hp);
        }
    }

    pub(super) fn chill_player(&mut self, id: PlayerId, ticks: u16) {
        if let Some(player) = self.players.get_mut(&id) {
            player.fighter.frozen = ticks;
        }
    }

    /// No hearts are left: a bottled fairy helps, else the player is out for a while.
    fn fall(&mut self, id: PlayerId) {
        if self.release_fairy(id, FAIRY) {
            return;
        }

        self.arena.deaths = self.arena.deaths.saturating_add(1);

        if let Some(player) = self.players.get_mut(&id) {
            player.fighter.dead = RESPAWN_TICKS;
            player.fighter.roll = 0;
            player.fighter.frozen = 0;
            player.fighter.draw = 0;
        }
    }

    /// Back with all hearts at the entrance of the dungeon, else at home.
    fn revive(&mut self, id: PlayerId) {
        let Some(position) = self.players.get(&id).map(|player| player.position) else {
            return;
        };
        let back = self
            .map
            .rooms()
            .iter()
            .find(|room| room.area.contains(position))
            .map(|room| room.entry)
            .or(self.arena.home);

        if let Some(back) = back {
            if self.outdoors(back) {
                self.outside.remove(&id);
            }

            self.place(id, back);
        }

        self.set_hp(id, self.vitals.max_hp);

        if let Some(player) = self.players.get_mut(&id) {
            player.fighter.safe = SAFE_TICKS;
        }
    }

    /// Timers of the players run down.
    pub(super) fn tend_players(&mut self) {
        let mut back = Vec::new();
        let quick = self.has_buff(buff::DEXTEROUS);

        for (&id, player) in &mut self.players {
            let fighter = &mut player.fighter;

            fighter.safe = fighter.safe.saturating_sub(1);
            fighter.frozen = fighter.frozen.saturating_sub(1);

            for rest in &mut fighter.rest {
                *rest = rest.saturating_sub(1 + u16::from(quick));
            }

            fighter.bow_rest = fighter.bow_rest.saturating_sub(1);

            if fighter.dead > 0 {
                fighter.dead -= 1;

                if fighter.dead == 0 {
                    back.push(id);
                }
            }
        }

        for id in back {
            self.revive(id);
        }
    }
}
