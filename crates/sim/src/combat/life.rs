//! Hearts of each player: being hurt, rolling out of the way, dying and coming back.

use crate::story::feat;
use crate::{PlayerId, Sfx, Vec2, World};

/// Ticks nothing can hurt a player after a blow.
const DODGE_WORTH: f64 = 10.0;
const DEATH_WORTH: f64 = 10.0;
const SAFE_TICKS: u16 = 120;
const ROLL_SAFE_TICKS: u16 = 18;
const ROLL_REST_TICKS: u16 = 48;
/// Ticks of safety a blow that cannot land in a minecart gives.
const RIDING_SAFE_TICKS: u16 = 30;
/// A roll starts this much faster than walking; friction does the rest.
pub(crate) const ROLL_SPEED: f32 = 4.0;
/// The direction of a roll from standing, in degrees above east or west.
pub(crate) const ROLL_TILT: f32 = 2.0;
/// Ticks until a dead player is back.
const RESPAWN_TICKS: u16 = 180;
/// Ticks the game over screen waits before it leaves by itself.
pub const GAME_OVER_TICKS: u16 = 360;
/// A lone player's screen leaves this many ticks before the world would bring
/// them back.
pub const GAME_OVER_LEAD: u16 = 30;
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
    pub sleeping: bool,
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
            // Where the bed is matters to the owner alone.
            fighter.sleep = state.sleeping.then(Default::default);
        }
    }

    /// Starts a roll the way of `toward`, which a controller's right stick gives, else
    /// the way the player walks or looks.
    pub fn roll(&mut self, id: PlayerId, toward: Option<Vec2>) {
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        let fighter = &mut player.fighter;

        if fighter.sleep.is_some()
            || fighter.dead > 0
            || fighter.frozen > 0
            || fighter.roll_rest > 0
            || fighter.draw > 0
        {
            return;
        }

        fighter.rolling = true;
        // A guest's word: nothing but a direction comes of it.
        fighter.roll_way = toward.and_then(Vec2::try_normalize);
        fighter.roll_rest = ROLL_REST_TICKS;
        fighter.safe = fighter.safe.saturating_add(ROLL_SAFE_TICKS);
        self.sound(Sfx::Roll);
    }

    /// Takes hearts from a player unless they are safe or dodge. Says whether it did.
    /// A dodge gives no safety.
    pub fn hurt_player(&mut self, id: PlayerId, hearts: u8) -> bool {
        self.wound(id, hearts, true)
    }

    /// As [`World::hurt_player`], for what may or may not be dodged.
    pub(crate) fn wound(&mut self, id: PlayerId, hearts: u8, dodgeable: bool) -> bool {
        let dodge = self.dodge_percent();
        let Some(fighter) = self.players.get_mut(&id).map(|player| &mut player.fighter) else {
            return false;
        };

        if fighter.dead > 0 || fighter.safe > 0 || fighter.hp == 0 {
            return false;
        }

        if fighter.riding {
            fighter.safe = RIDING_SAFE_TICKS;

            return false;
        }

        let hp = fighter.hp;

        if dodgeable && dodge > 0 && self.rng.between(0.0, 100.0) <= dodge as f32 {
            self.feat_add(feat::DODGES, DODGE_WORTH);

            if hearts >= hp {
                self.feat_done(feat::CLOSE_CALL);
            }

            self.sound(Sfx::Dodge);

            return false;
        }

        if let Some(player) = self.players.get_mut(&id) {
            player.fighter.safe = SAFE_TICKS;
        }

        self.scar();
        self.sound(Sfx::Hurt);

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
            self.sound(Sfx::FairyHeal);

            return;
        }

        self.arena.deaths = self.arena.deaths.saturating_add(1);
        self.feat_add(feat::DEATHS, DEATH_WORTH);

        // A lone player's game is over for as long as `objGameOver` stays.
        let out = if self.players.len() == 1 && !self.in_void() {
            GAME_OVER_TICKS + GAME_OVER_LEAD
        } else {
            RESPAWN_TICKS
        };

        if let Some(player) = self.players.get_mut(&id) {
            player.fighter.dead = out;
            player.fighter.rolling = false;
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
            .or(self.arena.home)
            // In the Void somebody comes round where they fell.
            .filter(|_| !self.in_void());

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
        // Those who fell stay down once their run in the Void is over.
        let stay_down = self.void_view().is_some_and(|run| run.over);
        let mut back = Vec::new();

        for (&id, player) in &mut self.players {
            let fighter = &mut player.fighter;

            fighter.safe = fighter.safe.saturating_sub(1);
            fighter.frozen = fighter.frozen.saturating_sub(1);

            if fighter.dead > 0 && !stay_down {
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
