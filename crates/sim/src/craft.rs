//! Furnaces, forges, sewing stations and the vaults their output goes to.
//!
//! Recipes, durations and amounts are those of Forager 4.1.9.

use glam::{Vec2, vec2};

use crate::gather::{COIN, Change};
use crate::gear::{self, Ladder};
use crate::stats::skill;
use crate::vitals::buff;
use crate::{PlayerId, REACH, TICKS_PER_SECOND, TILE, World};

/// How the save spells "no item".
pub const NOTHING: &str = ".";
/// Where a station puts what it made, from where it stands.
const OUTPUT: Vec2 = vec2(0.0, TILE);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Station {
    Furnace,
    Forge,
    Sewing,
    /// The factory's nuclear mode is not there.
    Factory,
}

impl Station {
    pub fn of(object: &str) -> Option<Self> {
        match object {
            "objFurnace" => Some(Self::Furnace),
            "objForge" => Some(Self::Forge),
            "objSewingStation" => Some(Self::Sewing),
            "objFactory" => Some(Self::Factory),
            _ => None,
        }
    }

    /// What the station offers, in the order of its menu.
    const fn entries(self) -> &'static [Entry] {
        match self {
            Self::Furnace => FURNACE,
            Self::Forge => FORGE,
            Self::Sewing => SEWING,
            Self::Factory => FACTORY,
        }
    }

    /// Anything the station can make, every tier of its gear included.
    pub fn recipe(self, item: &str) -> Option<&'static Recipe> {
        self.entries()
            .iter()
            .flat_map(|entry| match entry {
                Entry::Item(recipe) => std::slice::from_ref(recipe),
                Entry::Gear(ladder) => ladder.tiers,
            })
            .find(|recipe| recipe.item == item)
    }
}

enum Entry {
    Item(Recipe),
    /// Stands for the next tier of a piece of gear.
    Gear(&'static Ladder),
}

pub struct Recipe {
    /// The item's number in the game's list, which is its bit among the unlocks.
    pub number: u16,
    pub item: &'static str,
    pub ingredients: &'static [(&'static str, u32)],
    /// Seconds one takes without skills.
    seconds: u16,
    /// How many of the item one order makes.
    pub output: u32,
}

impl Recipe {
    /// Work one takes: a station without skills does one unit per tick.
    pub fn units(&self) -> f32 {
        f32::from(self.seconds) * TICKS_PER_SECOND
    }
}

/// A line of a station's menu.
#[derive(Clone, Copy)]
pub struct Offer {
    pub recipe: &'static Recipe,
    /// Gear is made one at a time.
    pub gear: bool,
    pub locked: bool,
}

pub(crate) const fn recipe(
    number: u16,
    item: &'static str,
    seconds: u16,
    ingredients: &'static [(&'static str, u32)],
) -> Recipe {
    Recipe {
        number,
        item,
        ingredients,
        seconds,
        output: 1,
    }
}

const fn item(
    number: u16,
    name: &'static str,
    seconds: u16,
    ingredients: &'static [(&'static str, u32)],
) -> Entry {
    Entry::Item(recipe(number, name, seconds, ingredients))
}

const COAL: &str = "Forager.coal";

const FURNACE: &[Entry] = &[
    item(4, COAL, 5, &[("Forager.wood", 2)]),
    item(23, "Forager.brick", 5, &[("Forager.stone", 2), (COAL, 1)]),
    item(
        24,
        "Forager.ironingot",
        5,
        &[("Forager.ironore", 2), (COAL, 1)],
    ),
    item(
        25,
        "Forager.goldingot",
        6,
        &[("Forager.goldore", 2), (COAL, 1)],
    ),
    item(
        28,
        "Forager.steel",
        24,
        &[
            ("Forager.ironingot", 2),
            ("Forager.goldingot", 2),
            (COAL, 2),
        ],
    ),
    item(
        39,
        "Forager.royalsteel",
        232,
        &[
            ("Forager.steel", 1),
            ("Forager.ruby", 1),
            ("Forager.emerald", 1),
            ("Forager.topaz", 1),
            ("Forager.amethyst", 1),
            (COAL, 4),
        ],
    ),
    item(30, "Forager.glass", 6, &[("Forager.sand", 2), (COAL, 2)]),
    item(69, "Forager.bread", 7, &[("Forager.flour", 1), (COAL, 1)]),
    item(
        82,
        "Forager.cookedfish",
        5,
        &[("Forager.fish", 1), (COAL, 1)],
    ),
    item(
        83,
        "Forager.cookedmeat",
        5,
        &[("Forager.meat", 1), (COAL, 1)],
    ),
];

const FORGE: &[Entry] = &[
    Entry::Item(Recipe {
        output: 8,
        ..recipe(111, "Forager.coin", 5, &[("Forager.goldingot", 1)])
    }),
    item(
        110,
        "Forager.key",
        28,
        &[("Forager.ironingot", 4), ("Forager.goldingot", 2)],
    ),
    item(
        84,
        "Forager.arrow",
        5,
        &[("Forager.wood", 1), ("Forager.stone", 1)],
    ),
    Entry::Gear(&gear::SHOVELS),
    Entry::Gear(&gear::HAMMERS),
    Entry::Gear(&gear::FISHING_RODS),
    Entry::Gear(&gear::PICKAXES),
    item(
        112,
        "Forager.bottle",
        14,
        &[("Forager.glass", 2), ("Forager.thread", 1)],
    ),
    Entry::Gear(&gear::SWORDS),
    Entry::Gear(&gear::BOWS),
    Entry::Gear(&gear::AMULETS),
    item(
        234,
        "Forager.spiketrap",
        15,
        &[("Forager.steel", 2), ("Forager.greatskull", 1)],
    ),
];

const SEWING: &[Entry] = &[
    item(20, "Forager.thread", 5, &[("Forager.fiber", 2)]),
    item(
        27,
        "Forager.leather",
        8,
        &[("Forager.hide", 2), ("Forager.thread", 2)],
    ),
    item(
        40,
        "Forager.royalclothing",
        224,
        &[
            ("Forager.leather", 2),
            ("Forager.ruby", 1),
            ("Forager.emerald", 1),
            ("Forager.topaz", 1),
            ("Forager.amethyst", 1),
            ("Forager.thread", 4),
        ],
    ),
    Entry::Gear(&gear::GLOVE_PAIRS),
    Entry::Gear(&gear::BOOT_PAIRS),
    Entry::Gear(&gear::BACKPACKS),
    Entry::Gear(&gear::WALLETS),
];

const ELECTRONICS: &str = "Forager.electronics";
const FIBERGLASS: &str = "Forager.fiberglass";
/// A droid follows its maker instead of lying on the ground.
pub(crate) const DROID: &str = "Forager.droid";
/// Droids cost this many of each part, plus the square of how many there are.
const DROID_PARTS: u32 = 2;
/// The obliterator is missing: it is a weapon.
const FACTORY: &[Entry] = &[
    item(
        38,
        "Forager.plastic",
        284,
        &[
            ("Forager.royalclothing", 1),
            ("Forager.bottledoil", 1),
            (COAL, 20),
        ],
    ),
    item(
        41,
        FIBERGLASS,
        598,
        &[("Forager.glass", 5), ("Forager.plastic", 2)],
    ),
    item(
        42,
        ELECTRONICS,
        529,
        &[
            ("Forager.royalsteel", 2),
            ("Forager.obsidian", 5),
            ("Forager.crystal", 5),
        ],
    ),
    item(
        232,
        "Forager.repairkit",
        52,
        &[("Forager.steel", 1), ("Forager.key", 1)],
    ),
    item(113, DROID, 600, &[(ELECTRONICS, 2), (FIBERGLASS, 2)]),
    item(
        86,
        "Forager.empgrenade",
        565,
        &[("Forager.bomb", 1), (ELECTRONICS, 1)],
    ),
    item(
        316,
        "Forager.atomicbomb",
        600,
        &[("Forager.empgrenade", 1), ("Forager.nuclearfuelcell", 1)],
    ),
    item(
        235,
        "Forager.railroad",
        29,
        &[("Forager.steel", 1), ("Forager.wood", 5)],
    ),
    item(
        236,
        "Forager.locomotive",
        272,
        &[("Forager.royalsteel", 1), ("Forager.obsidian", 5)],
    ),
    item(
        315,
        "Forager.nuclearmachinery",
        600,
        &[
            ("Forager.cosmicsteel", 1),
            ("Forager.nuclearfuelcell", 1),
            ("Forager.onyxrelic", 1),
        ],
    ),
    item(
        314,
        "Forager.nuclearfuelcell",
        600,
        &[("Forager.uranium", 10), ("Forager.toxicsludge", 10)],
    ),
];
/// What the game's list says each of these is worth, by item number, which is what
/// crafting one teaches while the crafting obelisk's buff runs. Gear is worth
/// nothing there.
const PRICES: [(u16, u16); 31] = [
    (4, 2),
    (20, 2),
    (23, 4),
    (24, 4),
    (25, 6),
    (27, 8),
    (28, 24),
    (30, 6),
    (38, 284),
    (39, 232),
    (40, 224),
    (41, 598),
    (42, 529),
    (69, 7),
    (82, 4),
    (83, 4),
    (84, 2),
    (86, 565),
    (110, 28),
    (111, 1),
    (112, 14),
    (113, 4508),
    (232, 52),
    (234, 72),
    (235, 29),
    (236, 272),
    (314, 1300),
    (315, 4676),
    (316, 1865),
    (279, 0),
    (280, 0),
];
/// Coins one order more gives with the minting skill.
const MINTED: u32 = 4;
/// What a boosted station adds to its work per tick, and a droid.
const BOOSTED_WORK: f32 = 8.0;
const DROID_WORK: f32 = 1.0;

/// What a station is doing.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    /// What is being made, or [`NOTHING`].
    pub item: String,
    /// What was made last, which the game offers again.
    pub last: String,
    /// Items still to be finished.
    pub remaining: u32,
    /// Work done on the current one.
    pub progress: f32,
}

impl Default for Job {
    fn default() -> Self {
        Self {
            item: NOTHING.to_owned(),
            last: NOTHING.to_owned(),
            remaining: 0,
            progress: 0.0,
        }
    }
}

impl Job {
    /// The work the current item takes at `station`, if it is something known.
    pub fn units(&self, station: Station) -> Option<f32> {
        station.recipe(&self.item).map(Recipe::units)
    }
}

/// The slots of a vault; an empty one holds nothing.
pub type Storage = Vec<Option<(String, u32)>>;

impl World {
    /// The menu of a station. Gear that is at its best or already on its way has no
    /// line.
    pub fn offers(&self, station: Station) -> Vec<Offer> {
        station
            .entries()
            .iter()
            .filter_map(|entry| {
                let (recipe, gear) = match entry {
                    Entry::Item(recipe) => (recipe, false),
                    Entry::Gear(ladder) => (self.upgrade(ladder)?, true),
                };

                Some(Offer {
                    recipe,
                    gear,
                    locked: self.character.locked.contains(&recipe.number),
                })
            })
            .collect()
    }

    /// The next tier, unless a station is making it or it still lies on the ground.
    fn upgrade(&self, ladder: &Ladder) -> Option<&'static Recipe> {
        let next = ladder.next(self.worn(ladder.category).unwrap_or(NOTHING))?;
        let making = self.map.objects().iter().any(|object| {
            object
                .job
                .as_ref()
                .is_some_and(|job| job.remaining > 0 && job.item == next.item)
        });
        let lying = self.drops.iter().any(|drop| drop.item == next.item);

        (!making && !lying).then_some(next)
    }

    /// What one order of a recipe asks for. Each droid makes the next one dearer.
    pub fn cost(&self, recipe: &'static Recipe) -> impl Iterator<Item = (&'static str, u32)> {
        let droid = (recipe.item == DROID).then(|| {
            let owned = self.owned_droids();

            owned.saturating_mul(owned).saturating_add(DROID_PARTS)
        });

        recipe
            .ingredients
            .iter()
            .map(move |&(ingredient, each)| (ingredient, droid.unwrap_or(each)))
    }

    /// Orders `amount` of an item at a station the player stands by. The ingredients
    /// are taken at once. `false` if that cannot be done, with nothing changed.
    pub fn order(&mut self, player: PlayerId, station: u32, item: &str, amount: u32) -> bool {
        let Some(from) = self.players.get(&player).map(|player| player.position) else {
            return false;
        };
        let Some(object) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == station)
        else {
            return false;
        };
        let Some(kind) = Station::of(&object.name) else {
            return false;
        };
        let Some(recipe) = kind.recipe(item) else {
            return false;
        };
        let Some(job) = &object.job else {
            return false;
        };
        // A station makes one kind of thing at a time.
        let busy = job.remaining > 0 && job.item != item;
        let allowed = !self.character.locked.contains(&recipe.number)
            && gear::ladder_of(item).is_none_or(|ladder| {
                amount == 1
                    && self
                        .upgrade(ladder)
                        .is_some_and(|next| next.item == recipe.item)
            });
        let cost: Vec<(&str, u32)> = self.cost(recipe).collect();
        let affordable = cost.iter().all(|&(ingredient, each)| {
            each.checked_mul(amount)
                .is_some_and(|needed| self.stock(ingredient) >= needed)
        });
        // One droid at a time, as each changes what the next costs.
        let second_droid = recipe.item == DROID
            && (amount != 1
                || self.map.objects().iter().any(|object| {
                    object
                        .job
                        .as_ref()
                        .is_some_and(|job| job.remaining > 0 && job.item == DROID)
                }));

        if amount == 0
            || busy
            || second_droid
            || !allowed
            || !affordable
            || object.area().distance(from) > REACH
        {
            return false;
        }

        for (ingredient, each) in cost {
            self.take(ingredient, each * amount);
        }

        let Some(object) = self.map.object_by_id(station) else {
            return false;
        };
        let Some(job) = &mut object.job else {
            return false;
        };

        if job.remaining == 0 {
            job.progress = 0.0;
        }

        job.item = recipe.item.to_owned();
        job.last = recipe.item.to_owned();
        job.remaining = job.remaining.saturating_add(amount);

        let change = Change::Station(station, job.clone());

        self.changes.push(change);
        self.changes.push(Change::Inventory(self.inventory.clone()));

        true
    }

    /// Moves stations on by one tick's work.
    pub(crate) fn work_stations(&mut self) {
        let industrious = self.has_buff(buff::INDUSTRIOUS);

        for object in self.map.objects_mut() {
            let Some(job) = object.job.as_mut().filter(|job| job.remaining > 0) else {
                continue;
            };

            if let Some(station) = Station::of(&object.name)
                && let Some(units) = job.units(station)
            {
                let mut work = self.character.craft_speed(station);

                if industrious || object.upkeep.boost > 0 {
                    work += BOOSTED_WORK;
                }

                if object.upkeep.droid.is_some() {
                    work += DROID_WORK;
                }

                job.progress = (job.progress + work).min(units);
            }
        }
    }

    pub(crate) fn finish_items(&mut self) {
        let mut finished = Vec::new();

        for object in self.map.objects_mut() {
            let station = Station::of(&object.name);
            let Some(job) = &mut object.job else {
                continue;
            };
            let Some(recipe) = station.and_then(|station| station.recipe(&job.item)) else {
                continue;
            };

            if job.remaining == 0 || job.progress < recipe.units() {
                continue;
            }

            finished.push((recipe, object.position + OUTPUT));
            job.remaining -= 1;
            job.progress = 0.0;

            if job.remaining == 0 {
                NOTHING.clone_into(&mut job.item);
            }

            self.changes.push(Change::Station(object.id, job.clone()));
        }

        let collect = self.character.has(skill::AUTOMATION);

        for (recipe, position) in finished {
            if self.has_buff(buff::CRAFTING) {
                let price = PRICES
                    .iter()
                    .find(|&&(number, _)| number == recipe.number)
                    .map_or(0, |&(_, price)| price);

                if price > 0 {
                    self.gain_experience((f32::from(price) * 0.5).ceil());
                }
            }

            if recipe.item == DROID {
                self.build_droid(position);

                continue;
            }

            let mut count = recipe.output;

            if recipe.item == COIN && self.character.has(skill::MINTING) {
                count += MINTED;
            }

            if gear::ladder_of(recipe.item).is_none()
                && self.character.has(skill::DOUBLE_CRAFT)
                && self.rng.percent(10)
            {
                count *= 2;
            }

            self.lay(recipe.item.to_owned(), count, position, collect);
        }
    }
}
