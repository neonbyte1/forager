//! What can be eaten, drunk or read from the hotbar, and what that does. Values are
//! those of Forager 4.1.9.

use crate::map::Area;
use crate::stats::{Character, skill};
use crate::vitals::{Vitals, buff};
use crate::{PlayerId, TILE, Vec2, World, vec2};

/// What a potion's buff lasts.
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
    ("Forager.ana'sdelight", buff::GLITTERY),
    ("Forager.liquidluck", buff::LUCKY),
    ("Forager.wisdomdraught", buff::WISE),
    ("Forager.mandragora", buff::VENOMOUS),
    ("Forager.bloodfurycocktail", buff::ENRAGED),
    ("Forager.dragonphiltre", buff::DRAGONHEART),
    ("Forager.greedymixture", buff::GREEDY),
];

/// A fairy gives back half of all hearts, rounded up.
const FAIRY: &str = "Forager.bottledfairy";

/// Something that fills hearts or energy.
struct Food {
    item: &'static str,
    heal: u8,
    energy: u8,
    /// Food the gluttony skill gives experience for.
    meal: bool,
}

const fn meal(item: &'static str, heal: u8, energy: u8) -> Food {
    Food {
        item,
        heal,
        energy,
        meal: true,
    }
}

const FOODS: [Food; 31] = [
    meal("Forager.berry", 0, 5),
    meal("Forager.citrus", 0, 5),
    meal("Forager.seaweed", 0, 5),
    meal("Forager.sugar", 1, 30),
    meal("Forager.mayo", 1, 30),
    meal("Forager.bottledmilk", 1, 30),
    meal("Forager.beet", 0, 10),
    meal("Forager.egg", 0, 10),
    meal("Forager.meat", 0, 10),
    meal("Forager.cactusfruit", 0, 10),
    meal("Forager.fish", 0, 10),
    meal("Forager.cheese", 2, 75),
    meal("Forager.hotpepper", 0, 15),
    meal("Forager.bread", 1, 35),
    meal("Forager.pumpkin", 0, 20),
    meal("Forager.pizza", 3, 110),
    meal("Forager.cookedfish", 1, 20),
    meal("Forager.cookedmeat", 1, 20),
    meal("Forager.sushi", 1, 20),
    meal("Forager.cookies", 2, 65),
    meal("Forager.soup", 3, 105),
    meal("Forager.icecream", 3, 105),
    meal("Forager.sandwich", 4, 140),
    meal("Forager.fruitsalad", 1, 40),
    meal("Forager.meatskewer", 2, 50),
    meal("Forager.dinoegg", 5, 250),
    meal("Forager.skeletonfish", 5, 250),
    meal("Forager.frozensquid", 5, 250),
    meal("Forager.lavaeel", 5, 250),
    Food {
        item: "Forager.healingpotion",
        heal: 4,
        energy: 230,
        meal: false,
    },
    Food {
        item: FAIRY,
        heal: 0,
        energy: 90,
        meal: false,
    },
];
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

#[derive(Clone, Copy)]
enum Effect {
    /// Hearts, energy, and whether it counts as a meal.
    Eat(u8, u8, bool),
    Drink(usize),
    Read(Scroll),
}

fn effect(item: &str) -> Option<Effect> {
    let food = FOODS
        .iter()
        .find(|food| food.item == item)
        .map(|food| Effect::Eat(food.heal, food.energy, food.meal));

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
            Some(Effect::Read(_)) => self.outdoors(player.position),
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
            None => {}
        }

        if BOTTLED.contains(&item) && !self.stow(BOTTLE, 1) {
            self.drop_item(BOTTLE.to_owned(), 1, at);
        }

        self.report_inventory();
    }

    fn eat(&mut self, id: PlayerId, heal: u8, energy: u8, meal: bool) {
        self.heal(id, heal);

        let gluttony = self.character.has(skill::GLUTTONY);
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

        if gluttony && meal {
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
