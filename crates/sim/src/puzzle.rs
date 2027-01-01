//! Things that are pressed, filled, hit or charged in the right way for a reward.
//! Solutions, starting states and rewards are those of Forager 4.1.9.

use std::collections::{BTreeMap, BTreeSet};

use crate::Sfx;
use crate::map::Area;
use crate::{
    Change, FIRE_BRAZIER, FROZEN_SMALL, LAND_TILES, LANTERN, MIRROR, NOTHING, Object, PlayerId,
    TILE, Vec2, World,
};

pub(crate) use self::chests::FROZEN_CHEST;
pub use self::chests::{CHEST, CHEST_SMALL, ICE, weather_chest};
pub use self::offerings::{SOCKET, STATUE};
pub use self::power::{CUBE, RECEPTOR};
pub use self::sequences::{BRAZIER, LANTERN_DOWN, MUSHROOM};
pub use self::sights::{EYE, MONOLITH, RAINBOW};

mod chests;
mod offerings;
mod power;
mod sequences;
mod sights;

/// Entries of the puzzle progress the save keeps.
pub const PROGRESS: usize = 7;
/// Which entry counts what.
const FOUR_PILLARS: usize = 0;
const BRAZIERS: usize = 1;
const MUSHROOMS: usize = 2;
const BELLS: usize = 3;
const RUNIC_PILLARS: usize = 4;
/// The small chests round a tower's big one.
const SMALL_CHESTS: [(f32, f32); 4] = [(-32.0, -32.0), (32.0, -32.0), (-32.0, 32.0), (32.0, 32.0)];
/// Where the snow and graveyard towers put their chests, from the room's corner.
const SNOW_CHEST: Vec2 = Vec2::new(400.0, 496.0);
const SNOW_SMALL: [(f32, f32); 4] = [
    (368.0, 464.0),
    (432.0, 464.0),
    (384.0, 512.0),
    (416.0, 512.0),
];
const GRAVE_CHEST: Vec2 = Vec2::new(368.0, 376.0);
/// How far left of the middle of its room the volcano tower's big chest stands.
const VOLCANO_ASIDE: f32 = 32.0;
/// Pixels along the side of a land.
const LAND: f32 = LAND_TILES as f32 * TILE;

/// The gear a tower's puzzle earns, from its chest; owning it means the puzzle is
/// done.
#[derive(Clone, Copy)]
struct Seal {
    category: &'static str,
    item: &'static str,
    /// Where the tower puts its chests.
    place: Place,
}

#[derive(Clone, Copy)]
enum Place {
    /// At the feet of whoever solved it.
    Player,
    Snow,
    Graveyard,
    Volcano,
}

const SKULL_SEAL: Seal = Seal {
    category: "Forager.SealSix",
    item: "Forager.skullgalaxyseal",
    place: Place::Graveyard,
};
const FROZEN_SEAL: Seal = Seal {
    category: "Forager.SealSeven",
    item: "Forager.frozengalaxyseal",
    place: Place::Snow,
};
const FIRE_SEAL: Seal = Seal {
    category: "Forager.SealEight",
    item: "Forager.firegalaxyseal",
    place: Place::Volcano,
};
const DESERT_SEAL: Seal = Seal {
    category: "Forager.SealFive",
    item: "Forager.ancientgalaxyseal",
    place: Place::Player,
};

/// What puzzles keep besides what their objects show.
pub(crate) struct Riddles {
    pub(crate) progress: [u8; PROGRESS],
    /// What lies in the graveyard tower's sockets.
    sockets: [String; 4],
    /// Ticks each receptor stays charged by a beam.
    pub(crate) charged: BTreeMap<u32, u8>,
    /// Ticks until a lit receptor pays.
    paying: BTreeMap<u32, u16>,
    /// The speed of each cube that slides, and those that were ever moved.
    sliding: BTreeMap<u32, Vec2>,
    moved: BTreeSet<u32>,
    /// Rooms of towers whose chests have appeared.
    solved: BTreeSet<usize>,
    /// Mushrooms hit since the last time the order went wrong.
    struck: BTreeSet<u32>,
    /// Whether what appears or goes once the game runs has been seen to.
    settled: bool,
}

impl Default for Riddles {
    fn default() -> Self {
        Self {
            progress: [0; PROGRESS],
            sockets: std::array::from_fn(|_| NOTHING.to_owned()),
            charged: BTreeMap::new(),
            paying: BTreeMap::new(),
            sliding: BTreeMap::new(),
            moved: BTreeSet::new(),
            solved: BTreeSet::new(),
            struck: BTreeSet::new(),
            settled: false,
        }
    }
}

/// Whether using this object does something to its puzzle, or opens it.
pub(crate) fn is_switch(name: &str) -> bool {
    sequences::PRESSED.contains(&name)
        || [SOCKET, STATUE, CUBE, CHEST, CHEST_SMALL].contains(&name)
        || crate::dungeon::is_usable(name)
}

/// Whether a swing at this object reaches its puzzle.
pub(crate) fn hittable(name: &str) -> bool {
    [MUSHROOM, CUBE, FROZEN_CHEST, MIRROR, LANTERN, FIRE_BRAZIER].contains(&name)
}

/// Whether the object's picture shows the state of a puzzle.
pub fn shows_state(name: &str) -> bool {
    is_switch(name) || [EYE, MONOLITH, RECEPTOR, FROZEN_CHEST, MUSHROOM].contains(&name)
}

/// The item lying in a socket or statue.
pub fn offered(object: &Object) -> Option<&str> {
    object.riddle.socket.as_deref()
}

/// The middle of the land a position is on.
fn land_centre(position: Vec2) -> Vec2 {
    (position / LAND).floor() * LAND + Vec2::splat(LAND * 0.5)
}

impl World {
    /// The progress of the puzzles, as the save keeps it.
    pub const fn puzzles(&self) -> [u8; PROGRESS] {
        self.riddles.progress
    }

    pub const fn set_puzzles(&mut self, progress: [u8; PROGRESS]) {
        self.riddles.progress = progress;
    }

    /// What lies in the graveyard tower's sockets, [`NOTHING`] for an empty one.
    pub fn sockets(&self) -> &[String] {
        &self.riddles.sockets
    }

    /// What a mirror cannot know from its own game files: the state of the switches,
    /// cubes and machines of rooms, and what is gone from them.
    pub fn room_state(&self) -> impl Iterator<Item = Change> {
        self.map
            .objects()
            .iter()
            .filter(|object| object.id >= crate::ROOM_OBJECTS && shows_state(&object.name))
            .flat_map(|object| {
                [
                    Change::Switched(object.id, object.frame),
                    Change::Riddle(object.id, object.riddle.clone()),
                    Change::Moved(object.id, object.position),
                ]
            })
            .chain(self.dungeon_state())
    }

    /// Does what using a switch does.
    pub(crate) fn press(&mut self, player: PlayerId, switch: &Object) {
        match switch.name.as_str() {
            SOCKET | STATUE => self.take_back(switch),
            CUBE => self.pull(player, switch),
            CHEST | CHEST_SMALL | FROZEN_SMALL => self.open_chest(switch),
            name if crate::dungeon::is_usable(name) => self.use_dungeon(player, switch),
            _ => self.press_sequence(player, switch),
        }
    }

    /// Lets everything that struck in this step reach the puzzles, and moves what
    /// takes time.
    pub(crate) fn run_puzzles(&mut self) {
        if !self.riddles.settled {
            self.riddles.settled = true;
            self.settle_mushrooms();
            self.drown_rune_tablets();
        }

        self.react();
        self.slide_cubes();
        self.charge_receptors();
        self.burn_chests();
    }

    /// Id, position and frame of every object of a kind that belongs to the same
    /// puzzle: in the same room, or on the same land.
    fn group(&self, name: &str, near: Vec2) -> Vec<(u32, Vec2, u8)> {
        let region = self.map.region(near);
        let outdoors = self.outdoors(near);
        let land = land_centre(near);

        self.map
            .objects()
            .iter()
            .filter(|object| {
                object.name == name
                    && region.contains(object.position)
                    && (!outdoors || land_centre(object.position) == land)
            })
            .map(|object| (object.id, object.position, object.frame))
            .collect()
    }

    fn object_at(&self, id: u32) -> Option<&Object> {
        self.map.objects().iter().find(|object| object.id == id)
    }

    pub(crate) fn switch(&mut self, id: u32, frame: u8) {
        if self
            .object_at(id)
            .is_none_or(|object| object.frame == frame)
        {
            return;
        }

        let change = Change::Switched(id, frame);

        self.apply(change.clone());
        self.changes.push(change);
    }

    /// Changes what a puzzle object remembers and says so.
    pub(crate) fn remember(&mut self, id: u32, change: impl FnOnce(&mut crate::Riddle)) {
        let Some(object) = self.map.object_by_id(id) else {
            return;
        };

        change(&mut object.riddle);

        let riddle = object.riddle.clone();

        self.changes.push(Change::Riddle(id, riddle));
    }

    /// Feedback for a hit that changed nothing to look at.
    pub(crate) fn twitch(&mut self, id: u32) {
        self.changes.push(Change::Struck(id));
    }

    /// A puzzle paid out: a big chest appears, which takes a key to open.
    fn reward(&mut self, at: Vec2) {
        self.spawn(CHEST, at, 0);
        self.changes.push(Change::Solved(at));
        self.sound(Sfx::Secret);
    }

    /// A chest that opens freely and holds a piece of gear. None comes for gear
    /// that is already owned.
    pub(crate) fn reward_chest(&mut self, at: Vec2, item: &str) {
        let owned = crate::registry::item_of(item)
            .and_then(crate::registry::category_of_item)
            .is_some_and(|category| self.owns(category.key));

        if !owned {
            self.spawn_with(CHEST, at, 0, |chest| {
                chest.sprite = Some(crate::dungeon::FREE_SPRITE.to_owned());
                chest.riddle.socket = Some(item.to_owned());
            });
            self.changes.push(Change::Solved(at));
            self.sound(Sfx::Secret);
        }
    }

    /// Lays out the tower's chests, once; the big one holds the seal.
    fn solve(&mut self, seal: Seal, player: PlayerId) {
        let Some(at) = self.players.get(&player).map(|player| player.position) else {
            return;
        };
        let Some((number, room)) = self
            .map
            .rooms()
            .iter()
            .enumerate()
            .find(|(_, room)| room.area.contains(at))
            .map(|(number, room)| (number, room.area))
        else {
            return;
        };

        if self.owns(seal.category) || !self.riddles.solved.insert(number) {
            return;
        }

        let around = |big: Vec2| (big, SMALL_CHESTS.map(|(x, y)| big + Vec2::new(x, y)));
        let (big, small) = match seal.place {
            Place::Player => around(at),
            Place::Snow => (
                room.min + SNOW_CHEST,
                SNOW_SMALL.map(|(x, y)| room.min + Vec2::new(x, y)),
            ),
            Place::Graveyard => around(room.min + GRAVE_CHEST),
            Place::Volcano => around((room.min + room.max) * 0.5 - Vec2::new(VOLCANO_ASIDE, 0.0)),
        };

        for place in small {
            self.spawn(CHEST_SMALL, place, 0);
        }

        self.reward_chest(big, seal.item);
    }

    /// The area of a player's body.
    pub(crate) fn body_of(&self, player: PlayerId) -> Option<Area> {
        self.players
            .get(&player)
            .map(|player| self.body.at(player.position))
    }
}
