//! The game's databases: items, structures, gear categories, spawn entries and
//! skills. Numbers and ids only; their names and descriptions stay in the game's
//! files.

use std::collections::HashMap;
use std::sync::LazyLock;

pub use self::content::{Bundle, Cosmetic, Npc, Outcome, Quest, Reward, Slot, State, Unlock};
pub use self::spawns::{Cap, Cond, Spawn, Term};

mod content;
mod gear;
mod items;
mod skills;
mod spawns;
mod structures;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemType {
    Material,
    Consumable,
    Gear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subtype {
    Plain,
    Potion,
    Scroll,
    Gem,
    Structure,
    Tile,
    Seed,
    Nuclear,
}

#[derive(Debug, PartialEq)]
pub struct Item {
    pub number: u16,
    /// How saves spell it.
    pub key: &'static str,
    pub kind: ItemType,
    pub subtype: Subtype,
    /// What it is worth to a market, and what crafting it teaches.
    pub value: u32,
    pub heal: u8,
    pub energy: u8,
    /// What a pickaxe or weapon of this kind does per blow.
    pub damage: f32,
    pub unlocked: bool,
    /// The structure putting it down builds.
    pub structure: Option<u8>,
    /// The floor putting it down lays.
    pub tile: Option<u8>,
    /// The gear category it is worn in.
    pub category: Option<u8>,
    pub craftable: bool,
    /// Work one craft takes: a station without skills does one unit per tick.
    pub craft_ticks: u32,
    /// What one craft takes, by item number and count, after every discount.
    pub recipe: &'static [(u16, u32)],
    /// The skills that each take a quarter off what it costs as a building part.
    pub cost_skills: &'static [u16],
}

#[derive(Debug, PartialEq, Eq)]
pub struct Structure {
    pub number: u8,
    /// How saves spell it. Two pairs share a spelling.
    pub key: &'static str,
    /// The object that stands for it in the world; nuclear ones reuse it.
    pub object: &'static str,
    pub material: u8,
    /// Tiles along its side.
    pub size: u8,
    pub crafter: bool,
    pub unlocked: bool,
    /// The tab of the build menu.
    pub tab: Option<u8>,
    pub flag16: u8,
    pub cost: &'static [(u16, u32)],
    /// What its menu offers, in order, by item number.
    pub items: &'static [u16],
    /// Gear categories whose next tier its menu offers.
    pub gear_categories: &'static [u8],
}

#[derive(Debug, PartialEq, Eq)]
pub struct Category {
    pub number: u8,
    /// How saves spell it.
    pub key: &'static str,
    /// Whether a new character's hotbar shows it.
    pub hotbar: bool,
    /// Its items by number, lowest tier first.
    pub items: &'static [u16],
}

#[derive(Debug, PartialEq, Eq)]
pub struct Skill {
    pub number: u8,
    /// -1 locked, 1 available.
    pub initial: i8,
    pub cost: u8,
    pub neighbours: &'static [u8],
    pub unlock_items: &'static [u16],
    pub unlock_structures: &'static [u8],
}

#[expect(clippy::too_many_arguments, reason = "one line per row of the table")]
const fn item(
    number: u16,
    key: &'static str,
    kind: ItemType,
    subtype: Subtype,
    value: u32,
    (heal, energy): (u8, u8),
    damage: f32,
    unlocked: bool,
    structure: Option<u8>,
    tile: Option<u8>,
    category: Option<u8>,
    craftable: bool,
    craft_ticks: u32,
    recipe: &'static [(u16, u32)],
    cost_skills: &'static [u16],
) -> Item {
    Item {
        number,
        key,
        kind,
        subtype,
        value,
        heal,
        energy,
        damage,
        unlocked,
        structure,
        tile,
        category,
        craftable,
        craft_ticks,
        recipe,
        cost_skills,
    }
}

#[expect(clippy::too_many_arguments, reason = "one line per row of the table")]
const fn structure(
    number: u8,
    key: &'static str,
    object: &'static str,
    material: u8,
    size: u8,
    crafter: bool,
    unlocked: bool,
    tab: Option<u8>,
    flag16: u8,
    cost: &'static [(u16, u32)],
    items: &'static [u16],
    gear_categories: &'static [u8],
) -> Structure {
    Structure {
        number,
        key,
        object,
        material,
        size,
        crafter,
        unlocked,
        tab,
        flag16,
        cost,
        items,
        gear_categories,
    }
}

const fn category(number: u8, key: &'static str, hotbar: bool, items: &'static [u16]) -> Category {
    Category {
        number,
        key,
        hotbar,
        items,
    }
}

const fn skill(
    number: u8,
    initial: i8,
    cost: u8,
    neighbours: &'static [u8],
    unlock_items: &'static [u16],
    unlock_structures: &'static [u8],
) -> Skill {
    Skill {
        number,
        initial,
        cost,
        neighbours,
        unlock_items,
        unlock_structures,
    }
}

/// Items the rules name one by one.
pub(crate) mod id {
    pub(crate) const COIN: u16 = 111;
    pub(crate) const COAL: u16 = 4;
    pub(crate) const COAL_ALTERNATIVE: u16 = 5;
    pub(crate) const STEEL: u16 = 28;
    pub(crate) const STEEL_ALTERNATIVE: u16 = 29;
    pub(crate) const RUBY: u16 = 31;
    pub(crate) const EMERALD: u16 = 32;
    pub(crate) const TOPAZ: u16 = 33;
    pub(crate) const AMETHYST: u16 = 34;
    pub(crate) const TRANSMUTATION: u16 = 43;
    pub(crate) const BOTTLED_WATER: u16 = 53;
    pub(crate) const BOTTLED_FAIRY: u16 = 63;
    pub(crate) const BOTTLE: u16 = 112;
    pub(crate) const DROID: u16 = 113;
    pub(crate) const BASIC_PICKAXE: u16 = 114;
    pub(crate) const BASIC_BACKPACK: u16 = 148;
    pub(crate) const BASIC_WALLET: u16 = 154;
    pub(crate) const LANDFILL: u16 = 186;
    pub(crate) const NUCLEAR_MACHINERY: u16 = 315;
    pub(crate) const ATOMIC_BOMB: u16 = 316;

    pub(crate) const GEMS: [u16; 4] = [RUBY, EMERALD, TOPAZ, AMETHYST];
}

static BY_KEY: LazyLock<HashMap<&str, &Item>> =
    LazyLock::new(|| items::ITEMS.iter().map(|item| (item.key, item)).collect());

pub fn items() -> &'static [Item] {
    &items::ITEMS
}

pub fn structures() -> &'static [Structure] {
    &structures::STRUCTURES
}

pub fn categories() -> &'static [Category] {
    &gear::CATEGORIES
}

pub fn skills() -> &'static [Skill] {
    &skills::SKILLS
}

pub fn spawns() -> &'static [Spawn] {
    &spawns::SPAWNS
}

/// The item a save spells this way.
pub fn item_of(key: &str) -> Option<&'static Item> {
    BY_KEY.get(key).copied()
}

pub fn item_number(number: u16) -> Option<&'static Item> {
    items::ITEMS.get(usize::from(number))
}

/// The id of an item the game's list is known to hold.
pub(crate) fn key(number: u16) -> &'static str {
    items::ITEMS[usize::from(number)].key
}

pub fn category_of(key: &str) -> Option<&'static Category> {
    gear::CATEGORIES.iter().find(|category| category.key == key)
}

pub fn category_number(number: u8) -> Option<&'static Category> {
    gear::CATEGORIES.get(usize::from(number))
}

/// The category an item is worn in, if it is gear.
pub fn category_of_item(item: &Item) -> Option<&'static Category> {
    item.category.and_then(category_number)
}

pub fn structure_number(number: u8) -> Option<&'static Structure> {
    structures::STRUCTURES.get(usize::from(number))
}

/// The ordinary structure an object stands for.
pub fn structure_of_object(object: &str) -> Option<&'static Structure> {
    structures::STRUCTURES
        .iter()
        .find(|structure| structure.object == object)
}

/// The structure a save's `Structure` field names. Of two with one spelling the
/// later one wins, as in the original's map.
pub fn structure_of_key(key: &str) -> Option<&'static Structure> {
    structures::STRUCTURES
        .iter()
        .rev()
        .find(|structure| structure.key == key)
}

#[cfg(test)]
mod tests;
