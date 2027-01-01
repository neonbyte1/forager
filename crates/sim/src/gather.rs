//! Reach, damage, and where what is picked up goes.

use glam::{IVec2, Vec2};

use crate::PlayerId;
use crate::craft::{Job, Storage};
use crate::map::{Area, Dirt, Kind, Object, Riddle, Tile, Upkeep};
use crate::progress::Progress;
use crate::registry;
use crate::stats::{Character, skill};
use crate::story::{BundleState, Feats, Outfit, Person, Speech};

/// The secret in the ground.
pub const DIG_SPOT: &str = "objDigSpot";
/// What objects other than plants stand in the world by.
const STRUCTURE_RANK: u8 = 1;
const PLANT_RANK: u8 = 2;

/// Health one swing takes with `tool` as pickaxe.
pub fn damage(tool: &str, character: &Character) -> f32 {
    let pickaxe = registry::item_of(tool)
        .filter(|item| item.category == Some(0))
        .map_or(1.0, |item| item.damage);
    let strength = if character.has(skill::STRENGTH) {
        1.0
    } else {
        0.0
    };

    pickaxe + character.wrath + strength
}

/// How far from a player's middle the pointer can be for a swing to count.
pub const REACH: f32 = 28.0;
/// Half the side of the square around the pointer that picks out an object.
pub const POINTER: f32 = 5.0;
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
    /// A training dummy took a blow of this much, which leaves it as it was.
    Harmed(u32, f32),
    Removed(u32),
    Dropped(Drop),
    Taken(u32),
    /// A drop took in others of its item and now holds this many.
    Stacked(u32, u32),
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
    Spawned(Box<Object>),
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
    /// The players went to another zone, whose world a mirror is given anew.
    Zone,
    /// Tiles of the overworld changed, by column times 84 plus row.
    Tiles(Vec<(u16, Tile)>),
    /// A floor was laid, or taken up.
    Floor(IVec2, Option<u8>),
    /// A bridge was built, or broke.
    Bridge(IVec2, bool),
    /// What was bought and learned changed.
    Progress(Box<Progress>),
    /// The items that cannot be crafted yet.
    Unlocked(Vec<u16>),
    /// The pinned recipe.
    Pin(Option<crate::Pin>),
    /// The gear categories of the hotbar, and what a locked one holds.
    Bar(Vec<String>, Option<Vec<String>>),
    /// An item takes a place of the hotbar while carried, or not any more.
    Flagged(String, bool),
    /// Dirt went away.
    Undug(IVec2),
    /// The kind of pet a game got.
    PetType(u8),
    /// An object looks different now.
    Dressed(u32, String),
    /// What a market offers: item number, count and price.
    Stock(u32, Vec<(u16, u32, u32)>),
    /// What each slot of a vault is kept for.
    Locks(u32, Vec<Option<String>>),
    /// A person's quest or talk moved on.
    Person(u32, Person),
    /// A dialogue box for one player.
    Speech(Speech),
    /// A player is to write on this blank signpost.
    Prompt(PlayerId, u32),
    /// A feat was unlocked.
    Feat(u8),
    /// The counters of the feats moved.
    Feats(Box<Feats>),
    /// What is worn, or found, changed.
    Outfit(Box<Outfit>),
    Bundle(u8, BundleState),
    /// The bookcases that can be read.
    Books(Vec<u32>),
}

/// Whether [`World::use_object`](crate::World::use_object) does something with it.
pub fn usable(object: &Object) -> bool {
    object.door.is_some()
        || crate::World::handles(object)
        || crate::puzzle::is_switch(&object.name)
        || crate::story::interactive(&object.name)
        || [
            crate::boon::OBELISK,
            crate::boon::SHRINE,
            crate::altar::ALTAR,
            crate::sleep::BED,
            crate::altar::SLIME_PORTAL,
            crate::void::VOID_PORTAL,
            crate::void::VOID_CHEST,
        ]
        .contains(&object.name.as_str())
}

/// Whether pointing at `aim` picks out `area` for somebody whose middle is `centre`.
pub(crate) fn pointed(area: Area, centre: Vec2, aim: Vec2) -> bool {
    let pointer = Area {
        min: aim - Vec2::splat(POINTER),
        max: aim + Vec2::splat(POINTER),
    };

    centre.distance(aim) <= REACH && area.overlaps(pointer)
}

/// The object somebody whose middle is at `centre` means by pointing at `aim`:
/// something to break or to use. Objects go before structures, those before plants.
pub(crate) fn target(objects: &[Object], centre: Vec2, aim: Vec2) -> Option<usize> {
    let rank = |object: &Object| {
        if object.kind == Kind::Plant {
            PLANT_RANK
        } else if object.structure.is_some() {
            STRUCTURE_RANK
        } else {
            0
        }
    };

    objects
        .iter()
        .enumerate()
        .filter(|(_, object)| {
            breakable(object)
                || object.job.is_some()
                || usable(object)
                || crate::puzzle::hittable(&object.name)
        })
        .filter(|(_, object)| pointed(object.area(), centre, aim))
        .min_by(|a, b| {
            rank(a.1).cmp(&rank(b.1)).then_with(|| {
                a.1.area()
                    .distance(aim)
                    .total_cmp(&b.1.area().distance(aim))
            })
        })
        .map(|(index, _)| index)
}

pub(crate) fn breakable(object: &Object) -> bool {
    object.kind != Kind::Other && crate::loot::breaks(&object.name) || object.structure.is_some()
}
