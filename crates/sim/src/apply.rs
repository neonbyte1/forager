//! Items used on what is pointed at, and what using things that stand about does.
//! Amounts are those of Forager 4.1.9.

use glam::Vec2;

use crate::World;
use crate::map::Object;
use crate::registry::{self};

const DUMMY: &str = "objDummy";
const LURE: &str = "objLure";

impl World {
    /// A dummy is taken down and becomes its item again.
    pub(crate) fn take_dummy(&mut self, target: u32) -> bool {
        let Some(object) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == target && object.name == DUMMY)
        else {
            return false;
        };
        let at = object.position;
        let Some(item) = object.structure.and_then(|number| {
            registry::items()
                .iter()
                .find(|item| item.structure == Some(number))
        }) else {
            return false;
        };

        self.remove_object(target);
        self.buildings.remove(&target);
        self.drop_item(item.key.to_owned(), 1, at);

        true
    }

    /// Whether E does something with this thing, beyond doors and switches.
    pub fn handles(object: &Object) -> bool {
        crate::husbandry::can_collect(object)
            || object.name == "objFishTrap" && object.upkeep.catch.is_some()
            || object.name == DUMMY
            || object.name == crate::fences::GATE
    }

    /// What E does with such a thing.
    pub(crate) fn operate(&mut self, target: u32) -> bool {
        let Some(name) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == target)
            .map(|object| object.name.clone())
        else {
            return false;
        };

        match name.as_str() {
            DUMMY => self.take_dummy(target),
            crate::fences::GATE => self.toggle_gate(target),
            _ => self.collect_from(target),
        }
    }

    /// What a lure put down does at once.
    pub(crate) fn placed(&mut self, name: &str, at: Vec2) {
        if name == LURE {
            self.call_creatures(at);
        }
    }
}
