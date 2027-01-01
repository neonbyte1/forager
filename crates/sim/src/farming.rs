//! Seeds, watering, sprinklers and the dirt that goes away again, as in Forager
//! 4.1.9.

use crate::story::feat;
use glam::{IVec2, Vec2};

use crate::Sfx;
use crate::gather::{Change, pointed};
use crate::map::{Dirt, Kind, Object, TILE, cell};
use crate::registry::{self, Item, id};
use crate::{PlayerId, TICKS_PER_SECOND, World};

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
const SAPLING: &str = "objTreeSapling";
const SPRINKLER: &str = "objSprinkler";
const BOTTLE: u16 = id::BOTTLE;
/// Nothing may stand this close to where a seed goes.
const SEED_CLEARANCE: f32 = 2.0;
/// The swing's cooldown planting starts.
const PLANT_TICKS: f32 = 15.0;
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

    /// Puts the seed in hand into the dirt pointed at.
    pub(crate) fn plant_seed(&mut self, player: PlayerId, from: Vec2, aim: Vec2, item: &str) {
        let Some(plant) = plant_of(item) else {
            return;
        };
        let at = cell(aim);

        if (from + self.middle).distance(aim) > SEED_REACH
            || !self.can_plant(at)
            || !self.use_up(item)
        {
            return;
        }

        let position = (at.as_vec2() + 0.5) * TILE;
        let frame = if plant == SAPLING {
            crate::creation::biome_number(crate::map::Biome::at(position))
        } else {
            0
        };

        // The seed itself is what is heard, not a plant turning up.
        if let Some(id) = self.unheard(|world| world.spawn_with(plant, position, frame, |_| {})) {
            self.sprout(id);
        }

        self.sound(Sfx::Plant);
        self.feat_add(feat::PLANTING, 1.0);

        if self.map.dirt_at(at).is_some_and(|dirt| dirt.irrigated) {
            self.feat_add(feat::WATERING, 1.0);
        }

        self.planted(player);
        self.report_inventory();

        if let Some(player) = self.players.get_mut(&player) {
            player.swing.left = PLANT_TICKS / TICKS_PER_SECOND;
        }
    }

    fn watered(&mut self, at: IVec2, dirt: Dirt) {
        let wet = Dirt {
            irrigated: true,
            ..dirt
        };

        self.map.set_dirt(at, wet);
        self.changes.push(Change::Dug(at, wet));
    }

    /// Water from a bottle on dry dirt or a burning chest. `false` if it does
    /// nothing there.
    pub(crate) fn pour_water(&mut self, from: Vec2, aim: Vec2) -> bool {
        let centre = from + self.middle;
        let chest = self
            .map
            .objects()
            .iter()
            .find(|object| object.riddle.burn > 0 && pointed(object.area(), centre, aim))
            .map(|object| object.id);

        if let Some(chest) = chest {
            let Some(object) = self.map.object_by_id(chest) else {
                return false;
            };

            object.riddle.burn = 0;

            let riddle = object.riddle.clone();

            self.changes.push(Change::Riddle(chest, riddle));
            self.sound(Sfx::Water);

            return true;
        }

        let at = cell(aim);

        if centre.distance(aim) > crate::gather::REACH {
            return false;
        }

        let Some(dirt) = self.map.dirt_at(at).filter(|dirt| !dirt.irrigated) else {
            return false;
        };

        self.watered(at, dirt);
        self.dirt_timers.remove(&at.into());

        let herb = self
            .map
            .objects()
            .iter()
            .any(|object| object.kind == Kind::Plant && cell(object.position) == at);

        if herb {
            self.feat_add(feat::WATERING, 1.0);
        }

        self.sound(Sfx::Water);

        true
    }

    /// Bottled water in hand: waters, puts out, and gives the bottle back.
    pub(crate) fn use_water(&mut self, from: Vec2, aim: Vec2, item: &str) -> bool {
        if !self.pour_water(from, aim) || !self.use_up(item) {
            return false;
        }

        self.give(BOTTLE, from);

        true
    }

    /// Puts an item into the inventory or on the ground at a player's feet.
    pub(crate) fn give(&mut self, item: u16, at: Vec2) {
        let key = registry::key(item);

        if self.stow(key, 1) {
            self.sound_gain(key);
        } else {
            self.drop_item(key.to_owned(), 1, at);
        }

        self.report_inventory();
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
