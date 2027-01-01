//! The machinery of the dungeons: dark rooms, doors, keys, electricity, lasers,
//! carts, turrets and what is found there, after Forager 4.1.9. All of it starts over
//! with each visit, but for the chests opened and the walls broken, which the save
//! keeps.

use std::collections::{BTreeMap, BTreeSet};

use glam::{Vec2, vec2};

use self::plan::{Plan, plan};
use crate::map::Area;
use crate::{CHEST_SMALL, Change, LANTERN_DOWN, Object, PlayerId, ROOM_OBJECTS, World};

pub use self::plan::Tint;

mod doors;
mod light;
mod plan;
mod power;
mod things;
mod wires;

/// The marker of a part of a dungeon; dark until a player has been in it.
pub const ZONE: &str = "objDungeonRoom";
pub const DOOR: &str = "objDungeonDoor";
pub const WALL: &str = "objBreakableWall";
pub const VINE: &str = "objVinedWall";
pub const BARRIER: &str = "objElectricBarrier";
pub const WIRE: &str = "objElectricityConnector";
pub const DUNGEON_RECEPTOR: &str = "objReceptor";
pub const KEY: &str = "objBossKey";
pub const EMITTER: &str = "objLaserEmitter";
pub const MIRROR: &str = "objMirror";
pub const CART: &str = "objMinecart";
pub const TURRET: &str = "objFireTurret";
pub const FIRE_BRAZIER: &str = "objFireTempleBrazier";
pub const LANTERN: &str = "objDungeonLantern";
pub const FROZEN_SMALL: &str = "objTreasureChestSmallFrozen";
pub const FAIRY: &str = "objFairy";
const RUNIC: &str = "objRunicPillar";
/// The frame of a barrier that lets through.
const BARRIER_OPEN: u8 = 7;
/// Which entry of the puzzle progress counts the temple's pillars.
const TEMPLE_PILLARS: usize = 5;
const TEMPLE_COUNT: u8 = 6;
/// Where the chests of the temple's pillars appear, from the room's corner.
const PILLAR_CHESTS: [Vec2; 3] = [
    vec2(1272.0, 1024.0),
    vec2(1312.0, 1024.0),
    vec2(1352.0, 1024.0),
];
const TOMB: &str = "rmAncientTomb";
const SKULL_MAZE: &str = "rmSkullMaze";
const CAVE: &str = "rmCrystalCave";
const TEMPLE: &str = "rmFireTemple";
const LOCKED_SPRITE: &str = "sprTreasureChestBLue";
const LASER_CART_SPRITE: &str = "sprMinecartLaser";

/// What of the dungeons the save keeps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Finds {
    /// The instance ids of the small chests opened.
    pub chests: Vec<i32>,
    /// The instance ids of the walls broken.
    pub secrets: Vec<i32>,
    pub chests_opened: u8,
}

#[derive(Default)]
pub(crate) struct Dungeons {
    /// What the dungeon rooms hold on entering.
    template: Vec<Object>,
    finds: Finds,
    /// Who each boss key follows.
    carried: BTreeMap<u32, PlayerId>,
    carts: BTreeMap<u32, things::Ride>,
    turrets: BTreeMap<u32, things::Gun>,
    /// Ticks each enemy door has been free to open.
    opening: BTreeMap<u32, u16>,
    /// Ticks a mirror cannot turn again.
    turned: BTreeMap<u32, u8>,
}

/// Something of a dungeon, as the machinery sees it in a step.
#[derive(Clone, Copy)]
struct Piece {
    id: u32,
    instance: u32,
    position: Vec2,
    area: Area,
    frame: u8,
    /// Still under ice.
    frozen: bool,
    thing: Thing,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Thing {
    Zone,
    Door,
    Wall,
    Vine,
    Barrier,
    Wire,
    Receptor,
    Cube,
    Key,
    Emitter,
    Mirror,
    Cart,
    Turret,
    Brazier,
    Lantern,
    FrozenChest,
}

fn thing_of(name: &str) -> Option<Thing> {
    Some(match name {
        ZONE => Thing::Zone,
        DOOR => Thing::Door,
        WALL => Thing::Wall,
        VINE => Thing::Vine,
        BARRIER => Thing::Barrier,
        WIRE => Thing::Wire,
        DUNGEON_RECEPTOR => Thing::Receptor,
        crate::CUBE => Thing::Cube,
        KEY => Thing::Key,
        EMITTER => Thing::Emitter,
        MIRROR => Thing::Mirror,
        CART => Thing::Cart,
        TURRET => Thing::Turret,
        FIRE_BRAZIER => Thing::Brazier,
        LANTERN => Thing::Lantern,
        FROZEN_SMALL => Thing::FrozenChest,
        _ => return None,
    })
}

/// Whether using the object does something here.
pub(crate) fn is_usable(name: &str) -> bool {
    [KEY, CART, FAIRY, FROZEN_SMALL].contains(&name)
}

/// Whether a guest who joins has to be told how the object stands.
fn is_stateful(name: &str) -> bool {
    thing_of(name).is_some() || name == RUNIC
}

/// Sets what the room's creation code makes of an object it places. `quarter` is how
/// many quarter turns counterclockwise the room turns it, `mirrored` whether it
/// flips it.
pub fn dress(object: &mut Object, instance: u32, room: &str, quarter: u8, mirrored: bool) {
    let sprite = match (object.name.as_str(), room) {
        (WALL, TOMB) => Some("sprAncientTombCrackedWall"),
        (WALL, SKULL_MAZE) => Some("sprSkullMazeCrackedWall"),
        (WALL, CAVE) => Some("sprCrystalCaveCrackedWall"),
        (WALL, TEMPLE) => Some("sprFireTempleCrackedWall"),
        (DOOR, TOMB) => Some("sprAncientTombDoor"),
        (DOOR, CAVE) => Some("sprCrystalCaveDoor"),
        (DOOR, TEMPLE) => Some("sprFireTempleDoor"),
        _ => None,
    };

    if let Some(sprite) = sprite {
        object.sprite = Some(sprite.to_owned());
    }

    match object.name.as_str() {
        // The mirrored emitter shoots the other way.
        EMITTER | MIRROR => object.frame = if mirrored { 2 } else { quarter },
        BARRIER => object.solid = true,
        _ => {}
    }

    match plan(instance) {
        Some(Plan::EnemyDoor { frame, .. } | Plan::IceDoor { frame }) => object.frame = frame,
        Some(Plan::KeyDoor { tint, boss, frame }) => {
            let sprite = match (room, boss, tint) {
                (TOMB, true, _) => "sprAncientTombDoorBoss",
                (CAVE, true, _) => "sprCrystalCaveDoorBoss",
                (_, true, _) => "sprFireTempleDoorBoss",
                (_, _, Tint::Red) => "sprFireTempleDoorRed",
                (_, _, Tint::Green) => "sprFireTempleDoorGreen",
                _ => "sprFireTempleDoorBlue",
            };

            object.sprite = Some(sprite.to_owned());
            object.frame = frame;
        }
        Some(Plan::Key { tint, frozen }) => {
            object.frame = tint as u8;
            object.riddle.thawed = if frozen { 0.0 } else { crate::ICE };
        }
        Some(Plan::Turret(direction)) => object.frame = direction,
        Some(Plan::Cart { laser: true, .. }) => {
            object.sprite = Some(LASER_CART_SPRITE.to_owned());
        }
        Some(Plan::Reward { .. }) => object.sprite = Some(LOCKED_SPRITE.to_owned()),
        _ => {}
    }
}

/// Whether the object is a big chest that takes a key.
pub(crate) fn takes_key(object: &Object) -> bool {
    object.sprite.as_deref() == Some(LOCKED_SPRITE)
}

/// Keeps what follows from the frame of an object in step with it.
pub(crate) fn reframed(object: &mut Object) {
    if object.name == BARRIER {
        object.solid = object.frame != BARRIER_OPEN;
    }
}

/// Whether the zone is a boss's.
pub fn is_boss_zone(instance: u32) -> bool {
    matches!(plan(instance), Some(Plan::Zone { boss: true, .. }))
}

const TUNNEL: &str = "objTunnel";
/// The sprite of a chest that opens without a key.
pub(crate) const FREE_SPRITE: &str = "sprTreasureChestBLue";

/// Whether shots and beams pass the object: a tunnel walls off walkers alone.
pub(crate) fn lets_through(object: &Object) -> bool {
    object.name == TUNNEL
}

impl World {
    /// The number `data.win` gives an object of a room.
    pub fn instance_of(&self, id: u32) -> Option<u32> {
        self.map
            .rooms()
            .iter()
            .find_map(|room| room.instances.get(&id).copied())
    }

    /// Where the room of a position starts.
    fn corner_of(&self, position: Vec2) -> Vec2 {
        self.map.region(position).min
    }

    /// The parts of dungeons, whose objects come back with each visit.
    fn in_dungeon(&self, position: Vec2) -> bool {
        self.map
            .rooms()
            .iter()
            .any(|room| !room.zones.is_empty() && room.area.contains(position))
    }

    /// Notes what the dungeons hold before anybody has touched it.
    pub(crate) fn survey_dungeons(&mut self) {
        self.dungeon.template = self
            .map
            .objects()
            .iter()
            .filter(|object| object.id >= ROOM_OBJECTS && self.in_dungeon(object.position))
            .cloned()
            .collect();
    }

    /// What the save keeps of the dungeons.
    pub const fn finds(&self) -> &Finds {
        &self.dungeon.finds
    }

    /// Takes what was found before out of the rooms.
    pub fn set_finds(&mut self, finds: Finds) {
        self.dungeon.finds = finds;

        let gone: Vec<u32> = self
            .map
            .rooms()
            .iter()
            .flat_map(|room| &room.instances)
            .filter(|&(_, &instance)| self.found(instance))
            .map(|(&id, _)| id)
            .collect();

        for id in gone {
            self.map.remove(id);
        }

        for (id, frame) in self.pillar_frames(None) {
            self.switch(id, frame);
        }

        // Loading is not something that happened in the game.
        self.changes.clear();
    }

    fn found(&self, instance: u32) -> bool {
        i32::try_from(instance).is_ok_and(|instance| {
            let finds = &self.dungeon.finds;

            finds.chests.contains(&instance) || finds.secrets.contains(&instance)
        })
    }

    /// The temple's pillars that stay down, as the progress says.
    fn pillar_frames(&self, area: Option<Area>) -> Vec<(u32, u8)> {
        let progress = self.riddles.progress[TEMPLE_PILLARS];

        self.map
            .objects()
            .iter()
            .filter(|object| {
                object.name == RUNIC && area.is_none_or(|area| area.contains(object.position))
            })
            .filter_map(|object| {
                let Some(Plan::Pillar(number)) = plan(self.instance_of(object.id)?) else {
                    return None;
                };

                Some((object.id, if number <= progress { LANTERN_DOWN } else { 0 }))
            })
            .collect()
    }

    /// Puts a dungeon back to how it is on entering, but for what the save keeps.
    pub(crate) fn restore_room(&mut self, area: Area) {
        let Some(number) = self
            .map
            .rooms()
            .iter()
            .position(|room| room.area == area && !room.zones.is_empty())
        else {
            return;
        };
        let Ok(room) = u32::try_from(number) else {
            return;
        };
        let ids: BTreeSet<u32> = self.map.rooms()[number].instances.keys().copied().collect();

        self.dungeon.carried.retain(|id, _| !ids.contains(id));
        self.dungeon.carts.retain(|id, _| !ids.contains(id));
        self.dungeon.turrets.retain(|id, _| !ids.contains(id));
        self.dungeon.opening.retain(|id, _| !ids.contains(id));
        self.dungeon.turned.retain(|id, _| !ids.contains(id));

        let change = Change::Reset(room);

        self.apply(change.clone());
        self.changes.push(change);

        let gone: Vec<u32> = self.map.rooms()[number]
            .instances
            .iter()
            .filter(|&(_, &instance)| self.found(instance))
            .map(|(&id, _)| id)
            .collect();

        for id in gone {
            self.remove_object(id);
        }

        for (id, frame) in self.pillar_frames(Some(area)) {
            self.switch(id, frame);
        }
    }

    /// Replaces what stands in a room by what stood there at first.
    pub(crate) fn refill_room(&mut self, number: u32) {
        let Some(area) = usize::try_from(number)
            .ok()
            .and_then(|number| self.map.rooms().get(number))
            .map(|room| room.area)
        else {
            return;
        };
        let there: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| area.contains(object.position))
            .map(|object| object.id)
            .collect();

        for id in there {
            self.map.remove(id);
        }

        for object in &self.dungeon.template {
            if area.contains(object.position) {
                self.map.add_object(object.clone());
            }
        }
    }

    /// What a mirror that just built the dungeons has to be told: how their machines
    /// stand and what is gone.
    pub(crate) fn dungeon_state(&self) -> Vec<Change> {
        let mut changes = Vec::new();
        let present: BTreeSet<u32> = self.map.objects().iter().map(|object| object.id).collect();

        for object in &self.dungeon.template {
            if !present.contains(&object.id) {
                changes.push(Change::Removed(object.id));
            }
        }

        for object in self.map.objects() {
            if object.id >= ROOM_OBJECTS && is_stateful(&object.name) {
                changes.push(Change::Switched(object.id, object.frame));
                changes.push(Change::Riddle(object.id, object.riddle.clone()));
                changes.push(Change::Moved(object.id, object.position));
            }
        }

        changes
    }

    pub(crate) fn remove_object(&mut self, id: u32) {
        self.map.remove(id);
        self.changes.push(Change::Removed(id));
    }

    fn move_object(&mut self, id: u32, to: Vec2) {
        let change = Change::Moved(id, to);

        self.apply(change.clone());
        self.changes.push(change);
    }

    /// Notes a chest of a room as opened, for the save.
    pub(crate) fn record_chest(&mut self, id: u32) {
        let Some(instance) = self
            .instance_of(id)
            .and_then(|instance| i32::try_from(instance).ok())
        else {
            return;
        };
        let finds = &mut self.dungeon.finds;

        if !finds.chests.contains(&instance) {
            finds.chests.push(instance);
            finds.chests_opened = finds.chests_opened.saturating_add(1);
        }
    }

    /// The gear the big chest of a room was set to hold.
    pub(crate) fn reward_of(&self, id: u32) -> Option<(&'static str, &'static str)> {
        match plan(self.instance_of(id)?)? {
            Plan::Reward { category, item } => Some((category, item)),
            _ => None,
        }
    }

    /// Three small chests, placed from the room's corner.
    fn chest_row(&mut self, corner: Vec2, places: [Vec2; 3]) {
        for place in places {
            self.spawn(CHEST_SMALL, corner + place, 0);
        }

        self.changes.push(Change::Solved(corner + places[1]));
    }

    /// The temple's six pillars pay three small chests.
    pub(crate) fn press_temple_pillar(&mut self, pillar: &Object) {
        let number = match self.instance_of(pillar.id).and_then(plan) {
            Some(Plan::Pillar(number)) => Some(u32::from(number)),
            _ => None,
        };

        if self.sink(
            pillar,
            number,
            TEMPLE_PILLARS,
            TEMPLE_COUNT,
            (0, LANTERN_DOWN),
        ) {
            let corner = self.corner_of(pillar.position);

            self.chest_row(corner, PILLAR_CHESTS);
        }
    }

    /// Using one of the dungeon's own things.
    pub(crate) fn use_dungeon(&mut self, player: PlayerId, object: &Object) {
        match object.name.as_str() {
            KEY => self.take_key(player, object),
            CART => self.ride(player, object),
            FAIRY => self.touch_fairy(player, object),
            _ => {}
        }
    }

    /// The part of a dungeon a position is in.
    pub(crate) fn zone_of(&self, position: Vec2) -> Option<Area> {
        self.map
            .rooms()
            .iter()
            .flat_map(|room| &room.zones)
            .find(|zone| zone.contains(position))
            .copied()
    }

    /// Whether a part of a dungeon is its boss's.
    pub(crate) fn in_boss_area(&self, zone: Area) -> bool {
        self.map.objects().iter().any(|object| {
            object.name == ZONE
                && zone.contains(object.position)
                && self.instance_of(object.id).is_some_and(is_boss_zone)
        })
    }

    pub fn in_boss_room(&self, position: Vec2) -> bool {
        self.zone_of(position)
            .is_some_and(|zone| self.in_boss_area(zone))
    }

    /// Whether a position is in the ancient tomb, whose instances `data.win`
    /// numbers first.
    pub(crate) fn in_tomb(&self, position: Vec2) -> bool {
        const TOMB_INSTANCES: std::ops::Range<u32> = 100_000..100_400;

        self.map
            .rooms()
            .iter()
            .find(|room| room.area.contains(position))
            .is_some_and(|room| {
                room.instances
                    .values()
                    .any(|instance| TOMB_INSTANCES.contains(instance))
            })
    }

    /// The rooms somebody is in.
    fn occupied(&self) -> Vec<Area> {
        self.map
            .rooms()
            .iter()
            .map(|room| room.area)
            .filter(|area| {
                self.players
                    .values()
                    .any(|player| area.contains(player.position))
            })
            .collect()
    }

    fn pieces(&self, area: Area) -> Vec<Piece> {
        let Some(room) = self.map.rooms().iter().find(|room| room.area == area) else {
            return Vec::new();
        };

        self.map
            .objects()
            .iter()
            .filter(|object| object.id >= ROOM_OBJECTS && area.contains(object.position))
            .filter_map(|object| {
                Some(Piece {
                    id: object.id,
                    instance: room.instances.get(&object.id).copied().unwrap_or_default(),
                    position: object.position,
                    area: object.area(),
                    frame: object.frame,
                    frozen: object.riddle.thawed < crate::ICE,
                    thing: thing_of(&object.name)?,
                })
            })
            .collect()
    }

    /// One step of every dungeon somebody is in.
    pub(crate) fn run_dungeons(&mut self) {
        self.move_carts();

        for area in self.occupied() {
            let pieces = self.pieces(area);

            if pieces.is_empty() {
                continue;
            }

            self.break_walls(&pieces);
            self.reveal(&pieces);
            self.burn_vines(&pieces);
            self.light_braziers(&pieces);
            self.conduct(&pieces);
            self.shine(area, &pieces);
            self.melt(&pieces);
            self.open_doors(area, &pieces);
            self.follow_keys(area, &pieces);
            self.fire_turrets(&pieces);
        }
    }

    /// Lights up the parts players are in.
    fn reveal(&mut self, pieces: &[Piece]) {
        for zone in pieces.iter().filter(|piece| piece.thing == Thing::Zone) {
            if zone.frame != 0
                || !self
                    .players
                    .values()
                    .any(|player| zone.area.contains(player.position))
            {
                continue;
            }

            let hidden = matches!(
                plan(zone.instance),
                Some(Plan::Zone { wall: Some(wall), .. })
                    if pieces.iter().any(|piece| piece.instance == wall)
            );

            if !hidden {
                self.switch(zone.id, 1);
            }
        }
    }
}
