//! Hearts, energy, experience and buffs, which the players share. Amounts and times
//! are those of Forager 4.1.9.

use crate::gather::Change;
use crate::gear;
use crate::stats::skill;
use crate::{PlayerId, Sfx, TICKS_PER_SECOND, World};

/// How many buffs the game knows; the save keeps a time for each.
pub const BUFFS: usize = 21;

/// The buffs, by their number in the game's list.
pub mod buff {
    /// Lightning around the player; the big receptors of a puzzle look for it.
    pub const THUNDERBOUND: usize = 0;
    pub const GLITTERY: usize = 1;
    pub const LUCKY: usize = 2;
    pub const WISE: usize = 3;
    pub const ENRAGED: usize = 4;
    pub const GREEDY: usize = 5;
    pub const VENOMOUS: usize = 6;
    pub const DRAGONHEART: usize = 7;
    pub const FORAGING: usize = 8;
    pub const LUMBERJACKING: usize = 9;
    pub const MINING: usize = 10;
    pub const CRAFTING: usize = 11;
    pub const COMBAT: usize = 12;
    pub const HOARDER: usize = 13;
    pub const INDUSTRIOUS: usize = 14;
    pub const SCHOLAR: usize = 15;
    pub const DEXTEROUS: usize = 16;
    pub const EXCAVATOR: usize = 17;
    pub const BUILDER: usize = 18;
    pub const COLONIST: usize = 19;
    pub const MERCHANT: usize = 20;
}

/// Shrine boons that count as another buff as well.
const ALIASES: [(usize, usize); 3] = [
    (buff::HOARDER, buff::LUCKY),
    (buff::INDUSTRIOUS, buff::CRAFTING),
    (buff::SCHOLAR, buff::WISE),
];
const STARTING_HEARTS: u8 = 3;
const STARTING_ENERGY: f32 = 72.0;
/// Experience is gained up to this level.
const TOP_LEVEL: u32 = 65;
/// Energy right after starving, before half of all of it comes back.
const STARVED_ENERGY: f32 = 6.0;
/// Experience the first level takes; each further one takes this much more.
const FIRST_LEVEL: f32 = 80.0;
const LEVEL_GROWTH: f32 = 1.15;
/// Energy that comes back per tick while some is on its way.
const ENERGY_PER_TICK: f32 = 0.25;
/// Every land owned makes each action this much more tiring.
const COST_PER_LAND: f32 = 0.02;
const DEXTEROUS_COST: f32 = 0.5;
const BOSS_ROOM_COST: f32 = 0.5;
const EXPERIENCE_SKILL_FACTOR: f32 = 1.2;
const GLASSES_FACTOR: f32 = 1.2;
const WISE_FACTOR: f32 = 1.8;
const GLASSES: &str = "Forager.Glasses";
const BOOK: &str = "Forager.Book";
/// What each tier of a book adds to experience.
const BOOK_STEP: f32 = 0.15;
const DODGE_SKILL: u32 = 15;
const DODGE_SHIELD: u32 = 15;
const DODGE_DRAGONHEART: u32 = 20;
const BOOTS: &str = "Forager.Boots";
const SHIELD: &str = "Forager.Shield";
/// What each tier of boots adds to the chance to dodge, in percent.
const DODGE_PER_BOOTS: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vitals {
    pub hp: u8,
    pub max_hp: u8,
    pub energy: f32,
    pub max_energy: f32,
    /// What the energy is climbing back to; zero while nothing is on its way.
    pub energy_gain: f32,
    /// Ticks left of each buff.
    pub buffs: [u16; BUFFS],
    /// Towards the next level.
    pub experience: f32,
    /// What the next level takes.
    pub next_level: f32,
    pub level: u32,
    /// Levels not yet spent on a skill.
    pub points: u32,
}

impl Default for Vitals {
    fn default() -> Self {
        Self {
            hp: STARTING_HEARTS,
            max_hp: STARTING_HEARTS,
            energy: STARTING_ENERGY,
            max_energy: STARTING_ENERGY,
            energy_gain: 0.0,
            buffs: [0; BUFFS],
            experience: 0.0,
            next_level: FIRST_LEVEL,
            level: 1,
            points: 0,
        }
    }
}

impl Vitals {
    /// Whether the buff runs, by itself or through a shrine boon that includes it.
    pub fn has(&self, id: usize) -> bool {
        let runs = |id: usize| self.buffs.get(id).is_some_and(|&ticks| ticks > 0);

        runs(id) || ALIASES.iter().any(|&(boon, also)| also == id && runs(boon))
    }

    /// Whether every value can be worked with.
    pub fn is_sound(&self) -> bool {
        [
            self.energy,
            self.max_energy,
            self.energy_gain,
            self.experience,
        ]
        .iter()
        .all(|value| value.is_finite() && *value >= 0.0)
            && self.next_level.is_finite()
            && self.next_level >= 1.0
    }

    /// One tick of buffs running out and energy coming back.
    fn pass(&mut self) {
        for ticks in &mut self.buffs {
            *ticks = ticks.saturating_sub(1);
        }

        if self.energy_gain > 0.0 {
            if self.energy < self.energy_gain {
                self.energy = (self.energy + ENERGY_PER_TICK).min(self.max_energy);
            } else {
                self.energy_gain = 0.0;
            }
        }
    }
}

impl World {
    pub const fn vitals(&self) -> &Vitals {
        &self.vitals
    }

    pub fn set_vitals(&mut self, vitals: Vitals) {
        self.vitals = vitals;

        if let Some(player) = self.players.values_mut().next() {
            player.fighter.hp = vitals.hp;
        }
    }

    pub fn has_buff(&self, id: usize) -> bool {
        self.vitals.has(id)
    }

    /// Time passing for the shared character, in the world that owns the game.
    pub(crate) fn live(&mut self) {
        // Checked before energy comes back, as the game does.
        if self.vitals.energy <= 0.0
            && let Some(id) = self.starving()
            && self
                .players
                .get(&id)
                .is_some_and(|player| player.fighter.hp > 0)
        {
            self.vitals.energy = STARVED_ENERGY.min(self.vitals.max_energy);
            self.vitals.energy_gain = self.vitals.max_energy * 0.5;
            self.wound(id, 1, false);
        }

        self.vitals.pass();
    }

    pub(crate) fn dodge_percent(&self) -> u32 {
        let mut percent = 0;

        if self.character.has(skill::DODGE) {
            percent += DODGE_SKILL;
        }

        percent += DODGE_PER_BOOTS * u32::from(self.worn(BOOTS).map_or(0, gear::tier));

        if self.worn(SHIELD).is_some() {
            percent += DODGE_SHIELD;
        }

        if self.has_buff(buff::DRAGONHEART) {
            percent += DODGE_DRAGONHEART;
        }

        percent
    }

    /// Who pays for energy that ran out: the one who spent some last.
    fn starving(&self) -> Option<PlayerId> {
        self.arena
            .tired
            .filter(|id| self.players.contains_key(id))
            .or_else(|| self.players.keys().next().copied())
    }

    /// The energy an action of `cost` takes of a player. It costs half in the room
    /// of a dungeon's boss, and half while dexterous.
    pub(crate) fn tire_of(&mut self, id: PlayerId, cost: f32) {
        self.arena.tired = Some(id);

        let mut cost = cost + COST_PER_LAND * self.character.lands as f32;
        let before_boss = self
            .players
            .get(&id)
            .is_some_and(|player| self.in_boss_room(player.position));

        if before_boss {
            cost *= BOSS_ROOM_COST;
        }

        if self.has_buff(buff::DEXTEROUS) {
            cost *= DEXTEROUS_COST;
        }

        self.spend(cost);
        self.exhaustion(id);
    }

    /// Takes energy for what lasts: straight from what there is, whatever it costs
    /// otherwise.
    pub(crate) fn drain(&mut self, id: PlayerId, amount: f32) {
        self.arena.tired = Some(id);
        self.vitals.energy = (self.vitals.energy - amount).max(0.0);
    }

    fn spend(&mut self, cost: f32) {
        let vitals = &mut self.vitals;
        // What is still coming is spent first.
        let pool = if vitals.energy_gain > 0.0 {
            &mut vitals.energy_gain
        } else {
            &mut vitals.energy
        };

        *pool = (*pool - cost).max(0.0);
    }

    /// Adds experience, with what books, skills, glasses and buffs add to it, and
    /// levels up as often as that reaches, up to the top level.
    pub fn gain_experience(&mut self, amount: f32) {
        if self.vitals.level >= TOP_LEVEL {
            return;
        }

        let book = self.worn(BOOK).map_or(0, gear::tier);
        let mut gained = amount * (1.0 + BOOK_STEP * f32::from(book));

        if self.character.has(skill::EXPERIENCE) {
            gained *= EXPERIENCE_SKILL_FACTOR;
        }

        if self.worn(GLASSES).is_some() {
            gained *= GLASSES_FACTOR;
        }

        // Only the potion's own buff: the scholar boon does not add experience.
        let wise = self.vitals.buffs[buff::WISE] > 0;

        if wise {
            gained *= WISE_FACTOR;
        }

        let mut refilled = false;
        let before = self.vitals.level;
        let vitals = &mut self.vitals;

        vitals.experience += gained.round_ties_even();

        while vitals.level < TOP_LEVEL
            && vitals.next_level >= 1.0
            && vitals.experience >= vitals.next_level
        {
            vitals.experience -= vitals.next_level;
            vitals.next_level = (vitals.next_level * LEVEL_GROWTH).ceil();
            vitals.level = vitals.level.saturating_add(1);
            vitals.points = vitals.points.saturating_add(1);

            if wise {
                refilled = true;
                vitals.energy = vitals.max_energy;
                vitals.energy_gain = 0.0;
            }
        }

        if self.vitals.level > before {
            self.sound(Sfx::LevelUp);
        }

        if refilled {
            let everybody: Vec<PlayerId> = self.players.keys().copied().collect();

            for id in everybody {
                self.heal(id, u8::MAX);
            }
        }
    }

    /// Starts a buff, or starts it over: times do not add up.
    pub(crate) fn grant(&mut self, id: usize, seconds: u16) {
        let ticks = self.buff_ticks(seconds);

        if let Some(left) = self.vitals.buffs.get_mut(id) {
            *left = u16::try_from(ticks).unwrap_or(u16::MAX);
        }
    }

    /// How long something that lasts `seconds` does, with the spellbind skill.
    pub(crate) fn buff_ticks(&self, seconds: u16) -> u32 {
        let ticks = u32::from(seconds) * TICKS_PER_SECOND as u32;

        if self.character.has(skill::SPELLBIND) {
            ticks + ticks / 2
        } else {
            ticks
        }
    }

    /// The gear and inventory changes of anything that consumed something.
    pub(crate) fn report_inventory(&mut self) {
        self.changes.push(Change::Inventory(self.inventory.clone()));
    }
}
