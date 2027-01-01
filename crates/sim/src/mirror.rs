//! How a mirror takes over what happened to the world it follows.

use crate::gather::Change;
use crate::map::MAP_TILES;
use crate::{World, dungeon, fences};

impl World {
    /// Takes over a change made to the world this one mirrors.
    pub fn apply(&mut self, change: Change) {
        match change {
            // The owner of the mirror is handed the new zone's world besides.
            Change::Zone | Change::Harmed(..) => {}
            Change::Pin(pin) => self.set_pin(pin),
            Change::Bar(gear, locked) => {
                let mut toolbar = self.toolbar().clone();

                toolbar.gear = gear;
                self.set_toolbar(toolbar);
                self.set_locked_bar(locked);
            }
            Change::Struck(_)
            | Change::Solved(_)
            | Change::Speech(_)
            | Change::Prompt(..)
            | Change::Feat(_) => {}
            Change::Person(id, person) => self.set_person(id, person),
            Change::Feats(feats) => self.set_feats(*feats),
            Change::Outfit(outfit) => self.set_outfit(*outfit),
            Change::Bundle(number, state) => self.set_bundle(number, state),
            Change::Books(books) => self.set_books(books),
            Change::Flagged(item, flagged) => {
                self.flag_item(&item, flagged);
                // A mirror has nobody to tell.
                self.changes
                    .pop_if(|change| matches!(change, Change::Flagged(..)));
            }
            Change::Reset(room) => self.refill_room(room),
            Change::Moved(id, position) => {
                if let Some(object) = self.map.object_by_id(id) {
                    object.position = position;
                }
            }
            Change::Riddle(id, riddle) => {
                if let Some(object) = self.map.object_by_id(id) {
                    object.riddle = riddle;
                }
            }
            Change::Switched(id, frame) => {
                if let Some(object) = self.map.object_by_id(id) {
                    object.frame = frame;

                    if object.name == fences::GATE {
                        object.solid = frame & 1 == 0;
                    }

                    dungeon::reframed(object);
                }
            }
            Change::Undug(at) => self.map.remove_dirt(at),
            Change::PetType(kind) => self.pet_type = kind,
            Change::Dressed(id, sprite) => {
                if let Some(object) = self.map.object_by_id(id) {
                    object.sprite = Some(sprite);
                }
            }
            Change::Stock(id, stock) => self.buildings.entry(id).or_default().stock = stock,
            Change::Locks(id, locks) => {
                if let Some(object) = self.map.object_by_id(id) {
                    object.locks = locks;
                }
            }
            Change::Removed(id) => {
                self.map.remove(id);
                self.sprouts.remove(&id);
                self.buildings.remove(&id);
            }
            Change::Tiles(tiles) => {
                for (index, tile) in tiles {
                    let index = i32::from(index);
                    let side = MAP_TILES as i32;

                    self.map.set_tile((index / side, index % side).into(), tile);
                }
            }
            Change::Floor(at, kind) => self.map.set_floor(at, kind),
            Change::Bridge(at, built) => self.map.set_bridge(at, built),
            Change::Progress(progress) => self.set_progress(*progress),
            Change::Unlocked(locked) => self.character.locked = locked.into_iter().collect(),
            Change::Dropped(drop) => self.drops.push(drop),
            Change::Taken(id) => self.drops.retain(|drop| drop.id != id),
            Change::Stacked(id, count) => {
                if let Some(drop) = self.drops.iter_mut().find(|drop| drop.id == id) {
                    drop.count = count;
                }
            }
            Change::Inventory(inventory) => self.inventory = inventory,
            Change::Station(id, job) => {
                if let Some(object) = self.map.object_by_id(id) {
                    object.job = Some(job);
                }
            }
            Change::Storage(id, storage) => {
                if let Some(object) = self.map.object_by_id(id) {
                    object.storage = storage;
                }
            }
            Change::Dug(at, dirt) => self.map.set_dirt(at, dirt),
            Change::Equipped(category, item) => self.wear(&category, &item),
            Change::Spawned(object) => self.take_over(*object),
            Change::Upkeep(id, upkeep) => {
                if let Some(object) = self.map.object_by_id(id) {
                    object.upkeep = upkeep;
                }
            }
        }
    }
}
