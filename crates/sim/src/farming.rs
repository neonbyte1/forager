//! Seeds, watering, sprinklers and the dirt that goes away again, as in Forager
//! 4.1.9.

use glam::{IVec2, Vec2};

use crate::gather::Change;
use crate::map::{Dirt, Kind, Object, TILE, cell};
use crate::registry::{self, Item};
use crate::{TICKS_PER_SECOND, World};

/// How far from a player a seed can be put into the ground.
pub const SEED_REACH: f32 = 40.0;
/// Items that are planted and what grows from each.
const SEEDS: [(u16, &str); 8] = [
    (103, "objTreeSapling"),
    (104, "objCotton"),
    (105, "objBeet"),
    (106, "objWheat"),
    (107, "objHotPepper"),
    (108, "objPumpkin"),
    (233, "objBush"),
    (318, "objFlower"),
];
const SPRINKLER: &str = "objSprinkler";
/// Nothing may stand this close to where a seed goes.
const SEED_CLEARANCE: f32 = 2.0;
/// Ticks dry or wet dirt lasts without a plant on it.
const DIRT_LIFE: u16 = 120 * TICKS_PER_SECOND as u16;
/// Ticks between two rounds of dirt and machines.
const PERIOD: u16 = 20;
/// A new sprinkler's first wait, and the wait between two waterings.
const SPRINKLER_FIRST: u16 = TICKS_PER_SECOND as u16 / 2;
const SPRINKLER_PERIOD: u16 = TICKS_PER_SECOND as u16;

/// The plant a seed grows into.
pub fn plant_of(item: &str) -> Option<&'static str> {
    let item: &Item = registry::item_of(item)?;

    SEEDS
        .iter()
        .find(|&&(seed, _)| seed == item.number)
        .map(|&(_, plant)| plant)
}

impl World {
    /// Whether a seed can go into a tile: dirt with nothing on it.
    pub fn can_plant(&self, at: IVec2) -> bool {
        if self.map.dirt_at(at).is_none() {
            return false;
        }

        let centre = (at.as_vec2() + 0.5) * TILE;

        !self.map.objects().iter().any(|object| {
            if object.kind == Kind::Plant {
                object.area().distance(centre) <= SEED_CLEARANCE
            } else {
                object.shape().contains(centre)
            }
        })
    }

    fn watered(&mut self, at: IVec2, dirt: Dirt) {
        let wet = Dirt {
            irrigated: true,
            ..dirt
        };

        self.map.set_dirt(at, wet);
        self.changes.push(Change::Dug(at, wet));
    }

    /// One tick of dirt drying up and sprinklers watering.
    pub(crate) fn tend_fields(&mut self) {
        if !self.ticks.is_multiple_of(u32::from(PERIOD)) {
            return;
        }

        self.fade_dirt();
        self.run_sprinklers();
    }

    fn fade_dirt(&mut self) {
        let planted: Vec<IVec2> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.kind == Kind::Plant)
            .map(|object| cell(object.position))
            .collect();
        let dirt: Vec<IVec2> = self.map.dirt().map(|(at, _)| at).collect();

        for at in dirt {
            let key: (i32, i32) = at.into();

            if planted.contains(&at) {
                self.dirt_timers.remove(&key);

                continue;
            }

            let left = self.dirt_timers.entry(key).or_insert(DIRT_LIFE);

            if *left > 0 {
                *left = left.saturating_sub(PERIOD);

                continue;
            }

            self.dirt_timers.remove(&key);
            self.map.remove_dirt(at);
            self.changes.push(Change::Undug(at));
        }
    }

    fn run_sprinklers(&mut self) {
        let sprinklers: Vec<(u32, Vec2)> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == SPRINKLER)
            .map(|object: &Object| (object.id, object.position))
            .collect();

        for (id, position) in sprinklers {
            let wait = self.sprinklers.entry(id).or_insert(SPRINKLER_FIRST);

            if *wait > 0 {
                *wait = wait.saturating_sub(PERIOD);

                continue;
            }

            *wait = SPRINKLER_PERIOD;

            let middle = cell(position);

            for down in -1..=1 {
                for across in -1..=1 {
                    let at = middle + IVec2::new(across, down);

                    if let Some(dirt) = self.map.dirt_at(at).filter(|dirt| !dirt.irrigated) {
                        self.watered(at, dirt);
                    }
                }
            }
        }
    }
}
