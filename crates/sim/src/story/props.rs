//! Props that the obliterator breaks: bookcases and signposts.

use super::BOOKCASE;
use super::rooms::SIGNPOST;
use crate::map::Area;
use crate::{Sfx, World};

const OBLITERATOR: u16 = 194;

impl World {
    /// Takes the bookcases and signposts a hit of the obliterator's owner reaches,
    /// the islands' own signposts included. Says whether any went.
    pub(crate) fn obliterate_props(&mut self, reached: impl Fn(Area) -> bool) -> bool {
        if !self.wears_item(OBLITERATOR) {
            return false;
        }

        let gone: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| [BOOKCASE, SIGNPOST].contains(&object.name.as_str()))
            .filter(|object| reached(object.area()))
            .map(|object| object.id)
            .collect();

        for &id in &gone {
            self.buildings.remove(&id);
            self.remove_object(id);
            self.sound(Sfx::HitWood);
        }

        !gone.is_empty()
    }
}
