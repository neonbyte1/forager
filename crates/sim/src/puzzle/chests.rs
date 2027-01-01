//! The chests puzzles leave, the frozen one that has to be thawed, and what the
//! obliterator does to puzzle objects.

use super::{BRAZIER, EYE, MONOLITH, RECEPTOR, SOCKET, STATUE, land_centre};
use crate::Sfx;
use crate::map::{Area, Biome};
use crate::{Change, DIG_SPOT, FROZEN_SMALL, Object, Vec2, World, dungeon, loot};

pub const CHEST: &str = "objTreasureChest";
pub const CHEST_SMALL: &str = "objTreasureChestSmall";
/// The small chest with a skull on it, which holds an orb instead of coins.
pub(crate) const SKULL_SPRITE: &str = "sprTreasureChestSkull";
const SPIRIT_ORB: &str = "Forager.spiritorb";
pub(crate) const FROZEN_CHEST: &str = "objFrozenChest";
const KEY_ITEM: &str = "Forager.key";
const SKELETON_KEY: &str = "Forager.SkeletonKey";
/// Ice on a frozen chest that nothing has thawed.
pub const ICE: f32 = 180.0;
const THAW_PER_TICK: f32 = 0.33;
const BURN_TICKS: u16 = 300;
/// Ice an explosion takes off, and how much less far it reaches for that.
const BLAST_THAW: f32 = 90.0;
const BLAST_SLACK: f32 = 10.0;
/// Guests are told of the thaw in steps of this much ice.
const THAW_STEP: f32 = 18.0;
/// From the middle of the land to the chest of its hidden dig spots.
const SPOTS_CHEST: Vec2 = Vec2::new(48.0, -62.0);
/// What the obliterator leaves nothing of.
const DESTROYED: [&str; 10] = [
    EYE,
    MONOLITH,
    BRAZIER,
    "objPushDownPillar",
    "objVolcanoPushDownPillar",
    "objRunicPillar",
    "objBell",
    RECEPTOR,
    "objRunicHint",
    crate::ALTAR,
];

/// What the ground does to a small chest of the overworld: in the desert it holds
/// an orb, on a volcano it burns until ice puts it out.
pub fn weather_chest(chest: &mut Object, overworld: Vec2) {
    let position = chest.position;

    if chest.name != CHEST_SMALL || position.cmpge(overworld).any() {
        return;
    }

    let land = (position / (crate::LAND_TILES as f32 * crate::TILE)).as_uvec2();

    match Biome::of_land(land.x as usize, land.y as usize) {
        Biome::Desert => chest.sprite = Some(SKULL_SPRITE.to_owned()),
        Biome::Volcano => chest.riddle.burn = 1,
        _ => {}
    }
}

impl World {
    /// Hands over what a chest holds and takes it off the map.
    pub(crate) fn open_chest(&mut self, chest: &Object) {
        let iced = chest.name == FROZEN_SMALL && chest.riddle.thawed < ICE;
        let aflame = chest.name == CHEST_SMALL && chest.riddle.burn > 0;

        // A frozen or burning one first has to be seen to, and a plain one takes a
        // key.
        if iced || aflame {
            return;
        }

        if dungeon::takes_key(chest) && !self.unlock() {
            self.bark_locked(chest.position);

            return;
        }

        let reward = self
            .reward_of(chest.id)
            .map(|(_, item)| item.to_owned())
            .or_else(|| chest.riddle.socket.clone());

        if chest.name != CHEST {
            self.record_chest(chest.id);
        }

        self.count_chest();
        self.collect_bundle(chest.id);
        self.feat_opened(
            chest.name == CHEST,
            chest.sprite.as_deref() == Some(SKULL_SPRITE),
        );
        self.sound(if chest.name == CHEST {
            Sfx::ChestOpen
        } else {
            Sfx::SmallChestOpen
        });
        self.map.remove(chest.id);
        self.changes.push(Change::Removed(chest.id));

        if self.outdoors(chest.position) {
            self.request_save();
        }

        if chest.name != CHEST {
            let found = if chest.sprite.as_deref() == Some(SKULL_SPRITE) {
                vec![(SPIRIT_ORB, 1)]
            } else {
                loot::small_chest(self.character.lands, &mut self.rng)
            };

            for (item, count) in found {
                self.drop_item(item.to_owned(), count, chest.position);
            }

            return;
        }

        if let Some(item) = reward {
            self.equip(&item);

            return;
        }

        let mut rng = self.rng;
        let found = loot::big_chest(
            |category| self.owns(category),
            |name| self.map.objects().iter().any(|object| object.name == name),
            self.character.lands,
            &mut rng,
        );

        self.rng = rng;

        match found {
            Some((_, item)) => {
                self.equip(item);
            }
            None => self.drop_item(SPIRIT_ORB.to_owned(), 1, chest.position),
        }
    }

    /// Whether a locked chest can be opened, using up a key unless the skeleton
    /// key is owned.
    fn unlock(&mut self) -> bool {
        if self.owns(SKELETON_KEY) {
            return true;
        }

        let used = self.use_up(KEY_ITEM);

        if used {
            self.report_inventory();
        }

        used
    }

    /// A spot nothing shows was dug up at `position`; the last one pays.
    pub(crate) fn clear_hidden(&mut self, position: Vec2) {
        let more = self
            .map
            .objects()
            .iter()
            .any(|object| object.name == DIG_SPOT && object.hidden);

        if !more {
            self.reward(land_centre(position) + SPOTS_CHEST);
        }
    }

    /// Sets a frozen chest alight. One already burning starts its time over.
    pub(super) fn ignite(&mut self, id: u32) {
        self.remember(id, |riddle| riddle.burn = BURN_TICKS);
    }

    pub(super) fn burn_chests(&mut self) {
        let burning: Vec<Object> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == FROZEN_CHEST && object.riddle.burn > 0)
            .cloned()
            .collect();

        for chest in burning {
            let thawed = chest.riddle.thawed + THAW_PER_TICK;
            let burn = chest.riddle.burn - 1;

            if thawed >= ICE {
                self.thaw(&chest);
            } else if burn == 0
                || (thawed / THAW_STEP).floor() != (chest.riddle.thawed / THAW_STEP).floor()
            {
                self.remember(chest.id, |riddle| {
                    riddle.thawed = thawed;
                    riddle.burn = burn;
                });
            } else if let Some(object) = self.map.object_by_id(chest.id) {
                object.riddle.thawed = thawed;
                object.riddle.burn = burn;
            }
        }
    }

    /// An explosion takes half the ice off the first frozen chest it reaches.
    pub(super) fn blast_chest(&mut self, at: Vec2, radius: f32) {
        let Some(chest) = self
            .map
            .objects()
            .iter()
            .find(|object| {
                object.name == FROZEN_CHEST && object.area().distance(at) <= radius - BLAST_SLACK
            })
            .cloned()
        else {
            return;
        };

        if chest.riddle.thawed + BLAST_THAW >= ICE {
            self.thaw(&chest);
        } else {
            self.remember(chest.id, |riddle| riddle.thawed += BLAST_THAW);
        }
    }

    /// The ice is gone: a chest that opens takes its place.
    fn thaw(&mut self, chest: &Object) {
        self.map.remove(chest.id);
        self.changes.push(Change::Removed(chest.id));
        self.reward(chest.position);
    }

    /// The obliterator thaws at once, knocks items out of sockets and takes most
    /// puzzle objects for good.
    pub(crate) fn obliterate_puzzles(&mut self, area: Area) {
        let struck: Vec<Object> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.shape().overlaps(area))
            .filter(|object| {
                let name = object.name.as_str();

                name == FROZEN_CHEST
                    || name == SOCKET
                    || name == STATUE
                    || name == crate::LANTERN
                    || DESTROYED.contains(&name)
            })
            .cloned()
            .collect();

        for object in struck {
            if object.name == FROZEN_CHEST {
                self.thaw(&object);

                continue;
            }

            if object.riddle.socket.is_some() {
                self.take_back(&object);
            }

            self.remove_object(object.id);
        }
    }
}
