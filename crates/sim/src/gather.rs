//! Reach, damage, and where what is picked up goes.

use glam::{IVec2, Vec2};

use crate::craft::{Job, Storage};
use crate::map::{Dirt, Kind, Object, Riddle, Upkeep};
use crate::stats::{Character, skill};

/// What the better pickaxes do per swing; any other does one damage.
const PICKAXES: [(&str, f32); 8] = [
    ("Forager.slimepickaxe", 1.5),
    ("Forager.goldenpickaxe", 2.0),
    ("Forager.skullpickaxe", 2.5),
    ("Forager.crystalpickaxe", 3.0),
    ("Forager.demonpickaxe", 3.5),
    ("Forager.voidpickaxe", 4.0),
    ("Forager.cosmicpickaxe", 4.5),
    ("Forager.nuclearpickaxe", 5.0),
];
/// The secret in the ground.
pub const DIG_SPOT: &str = "objDigSpot";

/// Health one swing takes with `tool` as pickaxe.
pub fn damage(tool: &str, character: &Character) -> f32 {
    let pickaxe = PICKAXES
        .iter()
        .find(|(name, _)| *name == tool)
        .map_or(1.0, |&(_, damage)| damage);
    let strength = if character.has(skill::STRENGTH) {
        1.0
    } else {
        0.0
    };

    pickaxe + character.wrath + strength
}

/// How far from a player something can be hit or used.
pub const REACH: f32 = 28.0;
/// How far from what is aimed at a swing still counts.
pub const AIM_SLACK: f32 = 16.0;
/// Items this close to a player are picked up: where the original starts to pull
/// them in.
pub const PICKUP_RADIUS: f32 = 35.0;
/// The item that is money and takes no slot.
pub const COIN: &str = "Forager.coin";

/// Something lying on the ground.
#[derive(Clone, Debug, PartialEq)]
pub struct Drop {
    pub id: u32,
    pub item: String,
    pub count: u32,
    pub position: Vec2,
    /// Comes to the players by itself after a moment.
    pub collect: bool,
}

/// What the players own together. Slots keep their places, as in the original.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inventory {
    pub slots: Vec<Option<(String, u32)>>,
    /// The original counts fractions of coins.
    pub coins: f64,
}

impl Inventory {
    pub fn empty(slots: usize) -> Self {
        Self {
            slots: vec![None; slots],
            coins: 0.0,
        }
    }

    /// Stacks onto the same item, else takes the first free slot. `false` if there
    /// is no room, in which case nothing changed.
    pub fn add(&mut self, item: &str, count: u32) -> bool {
        if item == COIN {
            self.coins += f64::from(count);

            return true;
        }

        let same = self
            .slots
            .iter()
            .position(|slot| slot.as_ref().is_some_and(|(held, _)| held == item));

        if let Some(Some((_, held))) = same.map(|index| &mut self.slots[index]) {
            *held = held.saturating_add(count);

            return true;
        }

        let Some(free) = self.slots.iter_mut().find(|slot| slot.is_none()) else {
            return false;
        };

        *free = Some((item.to_owned(), count));

        true
    }
}

/// What gathering changed, for those who only see the world.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// A switch shows another frame.
    Switched(u32, u8),
    /// An object was struck and still stands.
    Struck(u32),
    Removed(u32),
    Dropped(Drop),
    Taken(u32),
    Inventory(Inventory),
    /// A station's job was ordered or moved on.
    Station(u32, Job),
    /// A vault's content changed.
    Storage(u32, Storage),
    /// A tile was dug up.
    Dug(IVec2, Dirt),
    /// A piece of gear was put on, by category and item.
    Equipped(String, String),
    /// Something new turned up.
    Spawned(Object),
    /// A structure's droid, boost, rest or offer changed.
    Upkeep(u32, Upkeep),
    /// A puzzle object remembers something else.
    Riddle(u32, Riddle),
    /// A pushed cube slid on.
    Moved(u32, Vec2),
    /// A puzzle paid out here.
    Solved(Vec2),
    /// The dungeon room of this number is as on entering again.
    Reset(u32),
    /// The gear categories of the hotbar, and what a locked one holds.
    Bar(Vec<String>, Option<Vec<String>>),
    /// An item takes a place of the hotbar while carried, or not any more.
    Flagged(String, bool),
}

/// Whether [`World::use_object`](crate::World::use_object) does something with it.
pub fn usable(object: &Object) -> bool {
    object.door.is_some()
        || crate::puzzle::is_switch(&object.name)
        || [crate::boon::OBELISK, crate::boon::SHRINE].contains(&object.name.as_str())
}

/// The object a player at `player` means by `aim`: something to break or to use.
pub(crate) fn target(objects: &[Object], player: Vec2, aim: Vec2) -> Option<usize> {
    objects
        .iter()
        .enumerate()
        .filter(|(_, object)| {
            breakable(object)
                || object.job.is_some()
                || usable(object)
                || crate::puzzle::hittable(&object.name)
        })
        .filter(|(_, object)| object.area().distance(player) <= REACH)
        .map(|(index, object)| (index, object.area().distance(aim)))
        .filter(|&(_, distance)| distance <= AIM_SLACK)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}

pub(crate) fn breakable(object: &Object) -> bool {
    object.kind != Kind::Other && crate::loot::breaks(&object.name)
}
