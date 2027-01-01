//! Puzzles that want items put in: the sleeping statue, the gem pillars of the
//! overworld and the sockets of the graveyard tower.

use crate::Sfx;
use glam::Vec2;

use super::{SKULL_SEAL, land_centre};
use crate::{Change, NOTHING, Object, PlayerId, REACH, World};

/// A pillar that takes an item.
pub const SOCKET: &str = "objGemSocketPillar";
/// The stone princess.
pub const STATUE: &str = "objSleepingStatue";
/// The flower that glows in the dark.
const AWAKENS: &str = "Forager.cinderbloom";
const AWAKE: u8 = 1;
const STATUE_CHEST: Vec2 = Vec2::new(0.0, 32.0);
/// What an overworld pillar wants, by the frame it shows.
const GEMS: [&str; 4] = [
    "Forager.ruby",
    "Forager.emerald",
    "Forager.topaz",
    "Forager.amethyst",
];
/// What the tower's sockets want, in the order the save numbers them: left, up,
/// right, down. A filled socket shows one more than its item's place here.
const OFFERINGS: [&str; 4] = [
    "Forager.bottledwater",
    "Forager.key",
    "Forager.paper",
    "Forager.fish",
];
/// Where each of the tower's sockets stands, from the room's corner, in that order.
const SOCKETS: [(f32, f32); 4] = [
    (288.0, 384.0),
    (368.0, 312.0),
    (448.0, 384.0),
    (368.0, 456.0),
];

/// What a tower socket holding `item` shows.
fn frame_of(item: &str) -> u8 {
    OFFERINGS
        .iter()
        .position(|&offering| offering == item)
        .map_or(0, |place| place as u8 + 1)
}

impl World {
    /// Fills the tower's sockets as a save has them.
    pub fn set_sockets(&mut self, sockets: &[String]) {
        for (socket, item) in self.riddles.sockets.iter_mut().zip(sockets) {
            item.clone_into(socket);
        }

        let shown: Vec<(u32, String)> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == SOCKET)
            .filter_map(|object| {
                let item = self.riddles.sockets.get(self.socket_of(object.position)?)?;

                Some((object.id, item.clone()))
            })
            .collect();

        for (id, item) in shown {
            let frame = frame_of(&item);

            self.apply(Change::Switched(id, frame));

            if let Some(object) = self.map.object_by_id(id) {
                object.riddle.socket = Some(item).filter(|item| item != NOTHING);
            }
        }
    }

    /// Whether an item can be put into the object now.
    pub fn takes_offering(&self, object: &Object) -> bool {
        (object.name == SOCKET || object.name == STATUE)
            && !object.riddle.solved
            && object.riddle.socket.is_none()
            && !(self.socket_of(object.position).is_some() && self.owns(SKULL_SEAL.category))
    }

    /// Puts one of `item` into a socket or statue in reach.
    pub fn offer(&mut self, player: PlayerId, object: u32, item: &str) -> bool {
        let Some(from) = self.players.get(&player).map(|player| player.position) else {
            return false;
        };
        let Some(target) = self
            .object_at(object)
            .filter(|target| target.area().distance(from) <= REACH)
            .filter(|target| self.takes_offering(target))
            .cloned()
        else {
            return false;
        };

        if item == NOTHING || self.stock(item) == 0 {
            return false;
        }

        self.take(item, 1);
        self.changes.push(Change::Inventory(self.inventory.clone()));
        self.remember(target.id, |riddle| riddle.socket = Some(item.to_owned()));

        if target.name == STATUE {
            self.wake(&target, item);
        } else if let Some(socket) = self.socket_of(target.position) {
            item.clone_into(&mut self.riddles.sockets[socket]);
            self.switch(target.id, frame_of(item));

            if self.riddles.sockets.iter().eq(OFFERINGS) {
                self.solve(SKULL_SEAL, player);
            }
        } else if self.outdoors(target.position) {
            self.set_gem(&target, item);
        }

        true
    }

    /// Gives back what lies in a socket that has not paid yet.
    pub(super) fn take_back(&mut self, object: &Object) {
        let tower = self.socket_of(object.position);

        if object.riddle.solved || (tower.is_some() && self.owns(SKULL_SEAL.category)) {
            return;
        }

        let Some(item) = &object.riddle.socket else {
            return;
        };

        if !self.stow(item, 1) {
            self.drop_item(item.clone(), 1, object.position);
        }

        self.sound(Sfx::UseStructure);
        self.remember(object.id, |riddle| riddle.socket = None);

        if let Some(socket) = tower {
            NOTHING.clone_into(&mut self.riddles.sockets[socket]);
            self.switch(object.id, 0);
        }
    }

    fn wake(&mut self, statue: &Object, item: &str) {
        if item != AWAKENS {
            return;
        }

        self.remember(statue.id, |riddle| riddle.solved = true);
        self.switch(statue.id, AWAKE);
        self.reward(statue.position + STATUE_CHEST);
    }

    /// An overworld pillar: it is done with its gem, and all four pay.
    fn set_gem(&mut self, pillar: &Object, item: &str) {
        if GEMS.get(usize::from(pillar.frame)) != Some(&item) {
            return;
        }

        self.remember(pillar.id, |riddle| riddle.solved = true);

        let all = self.group(SOCKET, pillar.position).iter().all(|&(id, ..)| {
            self.object_at(id)
                .is_some_and(|object| object.riddle.solved)
        });

        if all {
            self.reward(land_centre(pillar.position));
        }
    }

    /// The number of the tower socket at a position.
    fn socket_of(&self, position: Vec2) -> Option<usize> {
        if self.outdoors(position) {
            return None;
        }

        let from_corner = position - self.map.region(position).min;

        SOCKETS
            .iter()
            .position(|&socket| from_corner == Vec2::from(socket))
    }
}
