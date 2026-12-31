//! Breaking resources, what falls out of them and where it goes.
//!
//! **The numbers here are guesses.** The game keeps damage, speed, reach and yields in
//! its code; they are to be replaced by what is observed in the original.

use glam::Vec2;

use crate::map::{Kind, Object};

/// Health a swing takes. Trees and rocks in real saves have 8 to 10.
pub const DAMAGE: f32 = 3.0;
/// Seconds between swings while the button is held.
pub const SWING_SECONDS: f32 = 0.35;
/// How far from a player something can be hit.
pub const REACH: f32 = 24.0;
/// How far from what is aimed at a swing still counts.
pub const AIM_SLACK: f32 = 16.0;
/// Items this close to a player are picked up.
pub const PICKUP_RADIUS: f32 = 20.0;
/// The item that is money and takes no slot.
pub const COIN: &str = "Forager.coin";

/// What a resource leaves behind, by object name. Objects not listed cannot be broken.
const YIELDS: [(&str, &str, u32); 16] = [
    ("objTree", "Forager.wood", 3),
    ("objRock", "Forager.stone", 3),
    ("objDesertRock", "Forager.sand", 3),
    ("objVolcanoRock", "Forager.coal", 3),
    ("objCrystal", "Forager.crystal", 2),
    ("objGrave", "Forager.bone", 2),
    ("objCactus", "Forager.cactusfruit", 1),
    ("objFlower", "Forager.flower", 1),
    ("objCotton", "Forager.fiber", 1),
    ("objBush", "Forager.berry", 1),
    ("objHotPepper", "Forager.hotpepper", 1),
    ("objPumpkin", "Forager.pumpkin", 1),
    ("objWheat", "Forager.wheat", 1),
    ("objBeet", "Forager.beet", 1),
    ("objNightshade", "Forager.nightshade", 1),
    ("objLavender", "Forager.lavender", 1),
];

pub fn yield_of(object: &str) -> Option<(&'static str, u32)> {
    YIELDS
        .iter()
        .find(|(name, ..)| *name == object)
        .map(|&(_, item, count)| (item, count))
}

/// Something lying on the ground.
#[derive(Clone, Debug, PartialEq)]
pub struct Drop {
    pub id: u32,
    pub item: String,
    pub count: u32,
    pub position: Vec2,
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
    /// An object was struck and still stands.
    Struck(u32),
    Removed(u32),
    Dropped(Drop),
    Taken(u32),
    Inventory(Inventory),
}

/// The object a swing from `player` towards `aim` strikes.
pub(crate) fn target(objects: &[Object], player: Vec2, aim: Vec2) -> Option<usize> {
    objects
        .iter()
        .enumerate()
        .filter(|(_, object)| object.kind != Kind::Other && yield_of(&object.name).is_some())
        .filter(|(_, object)| object.area().distance(player) <= REACH)
        .map(|(index, object)| (index, object.area().distance(aim)))
        .filter(|&(_, distance)| distance <= AIM_SLACK)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}
