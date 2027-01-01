//! Things that are pressed, or filled, in the right way for a reward. Solutions,
//! starting states and rewards are those of Forager 4.1.9.

use crate::loot;
use crate::{Change, NOTHING, Object, PlayerId, Vec2, World};

/// Pressed in the order of the number their sprite ends in.
const PILLAR: &str = "objPushDownPillar";
/// How many of those there are, and the progress of a finished puzzle.
const PILLARS: u8 = 4;
/// The frames of a pillar standing and pushed in.
const PILLAR_UP: u8 = 0;
const PILLAR_DOWN: u8 = 5;
/// Pressing one turns it and its neighbours over; all have to end up down.
const LANTERN: &str = "objVolcanoPushDownPillar";
const LANTERN_UP: u8 = 0;
/// A lantern that is down is out. Some start this way.
pub const LANTERN_DOWN: u8 = 3;
/// Neighbours are one grid step away, diagonals are further.
const NEIGHBOUR_SLACK: f32 = 1.1;
/// Shows one to five shapes.
const TERMINAL: &str = "objComputerTerminal";
const SHAPES: u8 = 5;
/// The frame each terminal has to show, from left to right: 5, 3, 4, 2, 4 shapes.
const CODE: [u8; 5] = [4, 2, 3, 1, 3];
/// A pillar that takes an item.
const SOCKET: &str = "objGemSocketPillar";
/// What the sockets want, in the order the save numbers them: left, up, right,
/// down. A filled socket shows one more than its item's place here.
const OFFERINGS: [&str; 4] = [
    "Forager.bottledwater",
    "Forager.key",
    "Forager.paper",
    "Forager.fish",
];
/// Where each socket stands, from the room's corner, in the same order.
const SOCKETS: [(f32, f32); 4] = [
    (288.0, 384.0),
    (368.0, 312.0),
    (448.0, 384.0),
    (368.0, 456.0),
];
const SPIRIT_ORB: &str = "Forager.spiritorb";
/// Small chests beside the big one of a tower.
const SMALL_CHESTS: u32 = 4;

/// The gear a tower's puzzle earns; owning it means the puzzle is done.
#[derive(Clone, Copy)]
struct Seal {
    category: &'static str,
    item: &'static str,
}

const SKULL_SEAL: Seal = Seal {
    category: "Forager.SealSix",
    item: "Forager.skullgalaxyseal",
};
const FROZEN_SEAL: Seal = Seal {
    category: "Forager.SealSeven",
    item: "Forager.frozengalaxyseal",
};
const FIRE_SEAL: Seal = Seal {
    category: "Forager.SealEight",
    item: "Forager.firegalaxyseal",
};

/// Whether using this object presses it.
pub(crate) fn is_switch(name: &str) -> bool {
    [PILLAR, LANTERN, TERMINAL, SOCKET].contains(&name)
}

/// The item a socket shows, if the object is a filled one.
pub fn offered(object: &Object) -> Option<&'static str> {
    let place = usize::from(object.frame).checked_sub(1)?;

    OFFERINGS
        .get(place)
        .copied()
        .filter(|_| object.name == SOCKET)
}

impl World {
    /// How many pillars have been pushed in, in the right order.
    pub const fn pillars(&self) -> u8 {
        self.pillars
    }

    pub const fn set_pillars(&mut self, pressed: u8) {
        self.pillars = pressed;
    }

    /// What lies in the graveyard tower's sockets, [`NOTHING`] for an empty one.
    pub fn sockets(&self) -> &[String] {
        &self.sockets
    }

    /// Fills the sockets as a save has them.
    pub fn set_sockets(&mut self, sockets: &[String]) {
        for (socket, item) in self.sockets.iter_mut().zip(sockets) {
            item.clone_into(socket);
        }

        let shown: Vec<(u32, u8)> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == SOCKET)
            .filter_map(|object| {
                let item = self.sockets.get(self.socket_of(object.position)?)?;

                Some((object.id, frame_of(item)))
            })
            .collect();

        for (id, frame) in shown {
            self.apply(Change::Switched(id, frame));
        }
    }

    /// The switches of rooms as they are, for someone who joins.
    pub fn turned_switches(&self) -> impl Iterator<Item = Change> {
        self.map
            .objects()
            .iter()
            .filter(|object| object.id >= crate::ROOM_OBJECTS && is_switch(&object.name))
            .map(|object| Change::Switched(object.id, object.frame))
    }

    pub(crate) fn press(&mut self, player: PlayerId, switch: &Object) {
        match switch.name.as_str() {
            PILLAR => self.press_pillar(switch),
            LANTERN => self.press_lantern(player, switch),
            TERMINAL => self.press_terminal(player, switch),
            SOCKET => self.fill_socket(player, switch),
            _ => {}
        }
    }

    fn press_pillar(&mut self, pillar: &Object) {
        let number = pillar
            .sprite
            .as_deref()
            .and_then(|sprite| sprite.chars().last()?.to_digit(10));

        if self.pillars >= PILLARS || pillar.frame == PILLAR_DOWN {
            return;
        }

        if number == Some(u32::from(self.pillars) + 1) {
            self.pillars += 1;
            self.switch(pillar.id, PILLAR_DOWN);

            if self.pillars == PILLARS {
                self.open_big_chest(pillar.position);
            }
        } else {
            self.pillars = 0;

            for (id, ..) in self.switches(PILLAR, pillar.position) {
                self.switch(id, PILLAR_UP);
            }
        }
    }

    fn press_lantern(&mut self, player: PlayerId, pressed: &Object) {
        if self.owns(FIRE_SEAL.category) {
            return;
        }

        let lanterns = self.switches(LANTERN, pressed.position);
        let step = lanterns
            .iter()
            .map(|&(_, position, _)| position.distance(pressed.position))
            .filter(|&distance| distance > 0.0)
            .fold(f32::MAX, f32::min);

        for &(id, position, frame) in &lanterns {
            if position.distance(pressed.position) <= step * NEIGHBOUR_SLACK {
                let turned = if frame == LANTERN_UP {
                    LANTERN_DOWN
                } else {
                    LANTERN_UP
                };

                self.switch(id, turned);
            }
        }

        let dark = self
            .switches(LANTERN, pressed.position)
            .iter()
            .all(|&(.., frame)| frame == LANTERN_DOWN);

        if dark {
            self.solve(FIRE_SEAL, player);
        }
    }

    fn press_terminal(&mut self, player: PlayerId, pressed: &Object) {
        if self.owns(FROZEN_SEAL.category) {
            return;
        }

        self.switch(pressed.id, (pressed.frame + 1) % SHAPES);

        let mut terminals = self.switches(TERMINAL, pressed.position);

        terminals.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));

        if terminals.iter().map(|&(.., frame)| frame).eq(CODE) {
            self.solve(FROZEN_SEAL, player);
        }
    }

    /// Takes back what the socket holds and puts in the next offering the players
    /// have, going through them in order and then leaving it empty.
    fn fill_socket(&mut self, player: PlayerId, pillar: &Object) {
        if self.owns(SKULL_SEAL.category) {
            return;
        }

        let Some(socket) = self.socket_of(pillar.position) else {
            return;
        };
        let held = usize::from(frame_of(&self.sockets[socket]));

        if held > 0 {
            let item = std::mem::replace(&mut self.sockets[socket], NOTHING.to_owned());

            if !self.stow(&item, 1) {
                self.drop_item(item, 1, pillar.position);
            }
        }

        let next = OFFERINGS[held..].iter().find(|&&item| self.stock(item) > 0);

        if let Some(&item) = next {
            self.take(item, 1);
            item.clone_into(&mut self.sockets[socket]);
            self.changes.push(Change::Inventory(self.inventory.clone()));
        }

        self.switch(pillar.id, frame_of(&self.sockets[socket]));

        if self.sockets.iter().eq(OFFERINGS) {
            self.solve(SKULL_SEAL, player);
        }
    }

    /// The number of the socket at a position.
    fn socket_of(&self, position: Vec2) -> Option<usize> {
        let from_corner = position - self.map.region(position).min;

        SOCKETS
            .iter()
            .position(|&socket| from_corner == Vec2::from(socket))
    }

    /// Id, position and frame of every switch of a kind in the same place.
    fn switches(&self, name: &str, near: Vec2) -> Vec<(u32, Vec2, u8)> {
        let region = self.map.region(near);

        self.map
            .objects()
            .iter()
            .filter(|object| object.name == name && region.contains(object.position))
            .map(|object| (object.id, object.position, object.frame))
            .collect()
    }

    /// Grants the seal and lays out the tower's chests at the player's feet.
    fn solve(&mut self, seal: Seal, player: PlayerId) {
        let Some(at) = self.players.get(&player).map(|player| player.position) else {
            return;
        };

        self.set_gear(seal.category, seal.item);
        self.open_big_chest(at);

        for _ in 0..SMALL_CHESTS {
            let (item, count) = loot::small_chest(self.character.lands);

            self.drop_item(item.to_owned(), count, at);
        }
    }

    fn open_big_chest(&mut self, at: Vec2) {
        let mut rng = self.rng;
        let found = loot::big_chest(
            |category| self.owns(category),
            |name| self.map.objects().iter().any(|object| object.name == name),
            self.character.lands,
            &mut rng,
        );

        self.rng = rng;

        match found {
            Some((category, item)) => self.set_gear(category, item),
            None => self.drop_item(SPIRIT_ORB.to_owned(), 1, at),
        }
    }

    fn switch(&mut self, id: u32, frame: u8) {
        let change = Change::Switched(id, frame);

        self.apply(change.clone());
        self.changes.push(change);
    }
}

/// What a socket holding `item` shows.
fn frame_of(item: &str) -> u8 {
    OFFERINGS
        .iter()
        .position(|&offering| offering == item)
        .map_or(0, |place| place as u8 + 1)
}
