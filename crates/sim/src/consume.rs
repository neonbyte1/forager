//! What can be eaten, drunk or read from the hotbar, and what that does. Values are
//! those of Forager 4.1.9.

use crate::combat::Species;
use crate::map::Area;
use crate::registry::{self, Subtype};
use crate::stats::{Character, skill};
use crate::story::feat;
use crate::vitals::{Vitals, buff};
use crate::{PlayerId, Sfx, TILE, Vec2, World, vec2};

/// What a potion's buff lasts.
/// Eating one of these earns the feat for an unusual diet.
const UNUSUAL_FOOD: [u16; 5] = [31, 32, 33, 34, 213];
const POTION_SECONDS: u16 = 300;
/// Experience a potion gives with the spellbind skill.
const POTION_EXPERIENCE: f32 = 10.0;
const GLUTTONY_FACTOR: f32 = 1.2;
/// Boosted energy per point of experience gluttony gives.
const GLUTTONY_EXPERIENCE: f32 = 3.0;
const BOTTLE: &str = "Forager.bottle";
/// Using these leaves the bottle.
const BOTTLED: [&str; 2] = ["Forager.bottledmilk", "Forager.bottledfairy"];
/// Potions and the buff each starts.
const POTIONS: [(&str, usize); 8] = [
    ("Forager.thunderstrike", buff::THUNDERBOUND),
    ("Forager.anasdelight", buff::GLITTERY),
    ("Forager.liquidluck", buff::LUCKY),
    ("Forager.wisdomdraught", buff::WISE),
    ("Forager.mandragora", buff::VENOMOUS),
    ("Forager.bloodfurycocktail", buff::ENRAGED),
    ("Forager.dragonphiltre", buff::DRAGONHEART),
    ("Forager.greedymixture", buff::GREEDY),
];

/// A fairy gives back half of all hearts, rounded up.
const FAIRY: &str = "Forager.bottledfairy";

/// Minerals and the energy they give somebody who can digest them.
const MINERALS: [(&str, u8); 13] = [
    ("Forager.stone", 5),
    ("Forager.ironore", 5),
    ("Forager.goldore", 10),
    ("Forager.coal", 10),
    ("Forager.crystal", 25),
    ("Forager.ruby", 250),
    ("Forager.emerald", 250),
    ("Forager.topaz", 250),
    ("Forager.amethyst", 250),
    ("Forager.obsidian", 40),
    ("Forager.starfragment", 250),
    ("Forager.voidstone", 60),
    ("Forager.legendarygem", 250),
];

#[derive(Clone, Copy)]
pub(crate) enum Scroll {
    Sage,
    Builder,
    Druid,
    Wizard,
    Miner,
    Star,
    Demon,
}

const SCROLLS: [(&str, Scroll); 7] = [
    ("Forager.sagescroll", Scroll::Sage),
    ("Forager.builderscroll", Scroll::Builder),
    ("Forager.druidscroll", Scroll::Druid),
    ("Forager.wizardscroll", Scroll::Wizard),
    ("Forager.minerscroll", Scroll::Miner),
    ("Forager.starscroll", Scroll::Star),
    ("Forager.demonscroll", Scroll::Demon),
];

/// The sigils and the boss each calls.
const SIGILS: [(u16, Species); 4] = [
    (237, Species::SlimeKing),
    (238, Species::SkeletonKing),
    (240, Species::DarkBeet),
    (317, Species::ToxicGuardian),
];

#[derive(Clone, Copy)]
enum Effect {
    /// Hearts, energy, and whether it counts as a meal.
    Eat(u8, u8, bool),
    Drink(usize),
    Read(Scroll),
    Summon(Species),
}

fn effect(item: &str) -> Option<Effect> {
    // Food is whatever the game's list says fills something; gluttony only counts
    // what is no potion.
    let food = registry::item_of(item)
        .filter(|food| food.heal > 0 || food.energy > 0)
        .map(|food| {
            let meal = food.subtype == Subtype::Plain && item != FAIRY;

            Effect::Eat(food.heal, food.energy, meal)
        });

    food.or_else(|| {
        POTIONS
            .iter()
            .find(|&&(potion, _)| potion == item)
            .map(|&(_, id)| Effect::Drink(id))
    })
    .or_else(|| {
        SCROLLS
            .iter()
            .find(|&&(scroll, _)| scroll == item)
            .map(|&(_, scroll)| Effect::Read(scroll))
    })
    .or_else(|| {
        MINERALS
            .iter()
            .find(|&&(mineral, _)| mineral == item)
            .map(|&(_, energy)| Effect::Eat(0, energy, false))
    })
    .or_else(|| {
        SIGILS
            .iter()
            .find(|&&(sigil, _)| registry::key(sigil) == item)
            .map(|&(_, boss)| Effect::Summon(boss))
    })
}

fn is_mineral(item: &str) -> bool {
    MINERALS.iter().any(|&(mineral, _)| mineral == item)
}

/// Whether the item in hand is used up rather than swung.
pub(crate) fn is_consumable(item: &str, character: &Character) -> bool {
    effect(item).is_some() && (!is_mineral(item) || character.has(skill::EDIBLE_MINERALS))
}

/// Whether food would do any good.
fn wanted(vitals: &Vitals, hp: u8, heal: u8, energy: u8) -> bool {
    (heal > 0 && hp < vitals.max_hp)
        || (energy > 0
            && vitals.energy < vitals.max_energy
            && vitals.energy_gain < vitals.max_energy)
}

impl World {
    /// Whether using the item would do something now.
    pub(crate) fn can_consume(&self, id: PlayerId, item: &str) -> bool {
        let Some(player) = self.players.get(&id) else {
            return false;
        };

        match effect(item) {
            Some(Effect::Eat(heal, energy, _)) => {
                let heal = self.hearts_of(item, heal);

                is_consumable(item, &self.character)
                    && wanted(&self.vitals, player.fighter.hp, heal, energy)
            }
            Some(
                Effect::Read(Scroll::Sage | Scroll::Builder | Scroll::Demon) | Effect::Drink(_),
            ) => true,
            // The rest turn up things on the ground of the overworld.
            Some(Effect::Read(_) | Effect::Summon(_)) => self.outdoors(player.position),
            None => false,
        }
    }

    /// Hearts an item of food gives, which for a fairy depends on how many there are.
    fn hearts_of(&self, item: &str, heal: u8) -> u8 {
        if item == FAIRY {
            self.vitals.max_hp.div_ceil(2)
        } else {
            heal
        }
    }

    /// Uses up one of the item the player has in hand, if that does anything.
    pub(crate) fn consume(&mut self, id: PlayerId, item: &str) {
        let Some(at) = self.players.get(&id).map(|player| player.position) else {
            return;
        };

        if !self.can_consume(id, item) || !self.use_up(item) {
            return;
        }

        match effect(item) {
            Some(Effect::Eat(..)) if item == FAIRY => self.sound(Sfx::FairyHeal),
            Some(Effect::Eat(..)) => self.sound(Sfx::Eat),
            Some(Effect::Drink(_)) => {
                self.sound(Sfx::Drink);
                self.sound(Sfx::NewBuff);
            }
            Some(Effect::Read(_)) => self.sound(Sfx::Scroll),
            Some(Effect::Summon(_)) => self.sound(Sfx::Sigil),
            None => {}
        }

        if self.character.has(skill::EDIBLE_MINERALS)
            && registry::item_of(item).is_some_and(|item| UNUSUAL_FOOD.contains(&item.number))
        {
            self.feat_done(feat::EDIBLE);
        }

        match effect(item) {
            Some(Effect::Eat(heal, energy, meal)) => {
                self.eat(id, self.hearts_of(item, heal), energy, meal);
            }
            Some(Effect::Drink(id)) => {
                self.grant(id, POTION_SECONDS);

                if self.character.has(skill::SPELLBIND) {
                    self.gain_experience(POTION_EXPERIENCE);
                }
            }
            Some(Effect::Read(scroll)) => self.read_scroll(scroll, at),
            Some(Effect::Summon(boss)) => {
                self.summon_overlord(boss, at);
            }
            None => {}
        }

        if BOTTLED.contains(&item) && !self.stow(BOTTLE, 1) {
            self.drop_item(BOTTLE.to_owned(), 1, at);
        }

        self.report_inventory();
    }

    fn eat(&mut self, id: PlayerId, heal: u8, energy: u8, meal: bool) {
        self.heal(id, heal);

        let gluttony = meal && self.character.has(skill::GLUTTONY);
        let mut energy = f32::from(energy);

        if gluttony {
            energy *= GLUTTONY_FACTOR;
        }

        let vitals = &mut self.vitals;

        if energy > 0.0 {
            let from = if vitals.energy_gain > 0.0 {
                vitals.energy_gain
            } else {
                vitals.energy
            };

            vitals.energy_gain = (from + energy).min(vitals.max_energy);
        }

        if gluttony {
            self.gain_experience((energy / GLUTTONY_EXPERIENCE).ceil());
        }
    }

    /// Takes one of the item from the inventory.
    pub(crate) fn use_up(&mut self, item: &str) -> bool {
        let mut needed = 1;

        crate::take_from(&mut self.inventory.slots, item, &mut needed)
    }

    /// The fairy in a bottle gets out on its own when the last heart would go.
    pub(crate) fn release_fairy(&mut self, id: PlayerId, fairy: &str) -> bool {
        let Some(Effect::Eat(heal, energy, meal)) = effect(fairy) else {
            return false;
        };

        if !self.use_up(fairy) {
            return false;
        }

        self.eat(id, self.hearts_of(fairy, heal), energy, meal);

        if !self.stow(BOTTLE, 1)
            && let Some(at) = self.players.get(&id).map(|player| player.position)
        {
            self.drop_item(BOTTLE.to_owned(), 1, at);
        }

        self.report_inventory();

        true
    }
}

/// The square `tiles` wide around a position.
pub(crate) fn around(position: Vec2, tiles: f32) -> Area {
    let half = vec2(tiles, tiles) * TILE * 0.5;

    Area {
        min: position - half,
        max: position + half,
    }
}
