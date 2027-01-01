//! What a thing is like when it turns up: health, experience and picture, as the
//! creation code of each object in Forager 4.1.9 sets them.

use crate::gather::{Change, DIG_SPOT};
use crate::map::{Biome, Kind, Object};
use crate::{CHEST, CHEST_SMALL, Vec2, World};

const PUSH_PILLAR: &str = "objPushDownPillar";
const TREE: &str = "objTree";
const ROCK: &str = "objRock";
const OBELISK: &str = "objObelisk";
const DUMMY: &str = "objDummy";
const PILLAR_SPRITES: [&str; 4] = [
    "sprPushDownPillar1",
    "sprPushDownPillar2",
    "sprPushDownPillar3",
    "sprPushDownPillar4",
];
/// By biome: grass, desert, graveyard, snow and volcano.
const OBELISK_SPRITES: [&str; 5] = [
    "sprObeliskForaging",
    "sprObeliskMining",
    "sprObeliskLumberjacking",
    "sprObeliskCrafting",
    "sprObeliskCombat",
];
/// What every object has that nothing else says otherwise about.
const OBJECT_HEALTH: u32 = 10;
const ENTITY_HEALTH: u32 = 3;
const PLANT_HEALTH: u32 = 1;

/// The biome's number in the game, which pictures go by.
pub(crate) const fn biome_number(biome: Biome) -> u8 {
    match biome {
        Biome::Grass => 0,
        Biome::Desert => 1,
        Biome::Graveyard => 2,
        Biome::Snow => 3,
        Biome::Volcano => 4,
    }
}

/// The lowest and highest health of a fresh one.
fn health_range(name: &str) -> (u32, u32) {
    match name {
        TREE | ROCK => (8, 10),
        "objDesertRock" | "objGrave" => (12, 16),
        "objCrystal" | "objVolcanoRock" => (40, 60),
        "objObsidianRock" => (60, 80),
        "objVolcanoRockBig" => (90, 120),
        "objCactus" => (4, 8),
        "objUraniumRock" => (25, 30),
        "objVoidstoneRock" => (100, 200),
        "objBonePile" => (100, 100),
        "objGiantBeet" | "objGiantBeetSmaller" => (6, 6),
        "objGiantCrystal" => (600, 600),
        "objCow" | "objSheep" => (4, 4),
        "objChicken" => (3, 3),
        "objMagicDeer" => (8, 8),
        _ => (OBJECT_HEALTH, OBJECT_HEALTH),
    }
}

/// Creatures that are not enemies: people and animals.
pub(crate) const PEOPLE: [&str; 13] = [
    "objDruid",
    "objWizard",
    "objFairyQueen",
    "objOldMan",
    "objPrincess",
    "objEngineer",
    "objMiner",
    "objGrumpy",
    "objFoxmage",
    "objGoblin",
    "objGhost",
    "objHopFrog",
    "objWizrobChallenge",
];
pub(crate) const CRITTERS: [&str; 5] = [
    "objFairy",
    "objBeetle",
    "objButterfly",
    "objDeathMoth",
    "objTorchBug",
];
pub(crate) const ANIMALS: [&str; 4] = ["objCow", "objChicken", "objSheep", "objMagicDeer"];

/// Whether the save keeps an object of this name among its entities.
pub fn is_entity(name: &str) -> bool {
    PEOPLE.contains(&name) || CRITTERS.contains(&name) || ANIMALS.contains(&name) || name == DUMMY
}

impl World {
    fn count_of(&self, name: &str) -> usize {
        self.map
            .objects()
            .iter()
            .filter(|object| object.name == name)
            .count()
    }

    /// The health, experience and look of a fresh object, as far as its name and
    /// place tell.
    fn dress_fresh(&mut self, object: &mut Object) {
        let (low, high) = health_range(&object.name);
        let mut health = self.rng.range(low, high);
        let name = object.name.as_str();

        if object.kind == Kind::Plant {
            health = PLANT_HEALTH;
        } else if CRITTERS.contains(&name) || PEOPLE.contains(&name) {
            health = ENTITY_HEALTH;
        }

        object.health = health as f32;
        object.max_health = health;
        object.xp = match name {
            "objGiantBeet" => 20,
            "objGiantBeetSmaller" => 10,
            "objFairy" => 10,
            "objBeetle" | "objButterfly" | "objDeathMoth" | "objTorchBug" => 5,
            "objCow" | "objChicken" | "objSheep" => self.rng.range(health, health * 2),
            "objMagicDeer" => self.rng.range(health * 2, health * 4),
            "objBonePile" | "objGiantCrystal" => health / 2,
            _ if object.kind == Kind::Plant => 1,
            _ if object.kind == Kind::Resource => health / 2,
            _ => 0,
        };

        if name == PUSH_PILLAR {
            let before = self.count_of(PUSH_PILLAR);

            object.sprite = PILLAR_SPRITES
                .get(before)
                .or(PILLAR_SPRITES.first())
                .map(|&sprite| sprite.to_owned());
        } else if name == OBELISK {
            let biome = usize::from(biome_number(Biome::at(object.position)));

            object.sprite = Some(OBELISK_SPRITES[biome].to_owned());
        }

        if [DIG_SPOT, CHEST, CHEST_SMALL].contains(&name) {
            object.xp = 0;
        }
    }

    /// Places a fresh object with the picture `frame`, as a change a mirror can take
    /// over. `None` if the game's data knows no object of this name.
    pub(crate) fn spawn_with(
        &mut self,
        name: &str,
        position: Vec2,
        frame: u8,
        dress: impl FnOnce(&mut Object),
    ) -> Option<u32> {
        let prototype = self.prototypes.get(name)?;
        let mut object = prototype.clone();
        let id = self.next_object;

        object.id = id;
        object.position = position;
        object.frame = frame;
        self.dress_fresh(&mut object);
        dress(&mut object);
        object.door = self.map.door_for(name, position);
        crate::weather_chest(&mut object, self.map.overworld_size());

        let structure = object.structure.is_some();

        self.next_object += 1;
        self.changes.push(Change::Spawned(Box::new(object.clone())));
        self.map.add_object(object);

        if structure {
            self.furnish_structure(id);
        }

        Some(id)
    }
}
