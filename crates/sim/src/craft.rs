//! Furnaces, forges and the vaults their output goes to.
//!
//! Recipes, durations and amounts are those of Forager 4.1.9. Gear made at the forge
//! is not included.

use crate::TICKS_PER_SECOND;

/// How the save spells "no item".
pub const NOTHING: &str = ".";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Station {
    Furnace,
    Forge,
}

impl Station {
    pub fn of(object: &str) -> Option<Self> {
        match object {
            "objFurnace" => Some(Self::Furnace),
            "objForge" => Some(Self::Forge),
            _ => None,
        }
    }

    pub const fn recipes(self) -> &'static [Recipe] {
        match self {
            Self::Furnace => FURNACE,
            Self::Forge => FORGE,
        }
    }

    pub fn recipe(self, item: &str) -> Option<&'static Recipe> {
        self.recipes().iter().find(|recipe| recipe.item == item)
    }
}

pub struct Recipe {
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

const fn recipe(
    item: &'static str,
    seconds: u16,
    ingredients: &'static [(&'static str, u32)],
) -> Recipe {
    Recipe {
        item,
        ingredients,
        seconds,
        output: 1,
    }
}

const COAL: &str = "Forager.coal";

const FURNACE: &[Recipe] = &[
    recipe(COAL, 5, &[("Forager.wood", 2)]),
    recipe("Forager.brick", 5, &[("Forager.stone", 2), (COAL, 1)]),
    recipe("Forager.ironingot", 5, &[("Forager.ironore", 2), (COAL, 1)]),
    recipe("Forager.goldingot", 6, &[("Forager.goldore", 2), (COAL, 1)]),
    recipe(
        "Forager.steel",
        24,
        &[
            ("Forager.ironingot", 2),
            ("Forager.goldingot", 2),
            (COAL, 2),
        ],
    ),
    recipe(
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
    recipe("Forager.glass", 6, &[("Forager.sand", 2), (COAL, 2)]),
    recipe("Forager.bread", 7, &[("Forager.flour", 1), (COAL, 1)]),
    recipe("Forager.cookedfish", 5, &[("Forager.fish", 1), (COAL, 1)]),
    recipe("Forager.cookedmeat", 5, &[("Forager.meat", 1), (COAL, 1)]),
];

const FORGE: &[Recipe] = &[
    Recipe {
        output: 8,
        ..recipe("Forager.coin", 5, &[("Forager.goldingot", 1)])
    },
    recipe(
        "Forager.key",
        28,
        &[("Forager.ironingot", 4), ("Forager.goldingot", 2)],
    ),
    recipe(
        "Forager.arrow",
        5,
        &[("Forager.wood", 1), ("Forager.stone", 1)],
    ),
    recipe(
        "Forager.bottle",
        14,
        &[("Forager.glass", 2), ("Forager.thread", 1)],
    ),
    recipe(
        "Forager.spiketrap",
        15,
        &[("Forager.steel", 2), ("Forager.greatskull", 1)],
    ),
];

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
