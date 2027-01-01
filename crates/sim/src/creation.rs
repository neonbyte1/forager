//! What a thing is like when it turns up: health, experience and picture, as the
//! creation code of each object in Forager 4.1.9 sets them.

use crate::craft::{Job, Station};
use crate::gather::{Change, DIG_SPOT};
use crate::items::VAULT;
use crate::map::{Biome, Kind, Object};
use crate::stats::skill;
use crate::{CHEST, CHEST_SMALL, Vec2, World};

const PUSH_PILLAR: &str = "objPushDownPillar";
const TREE: &str = "objTree";
const ROCK: &str = "objRock";
const SPIKES: &str = "objSpikes";
const VAULT_SLOTS: usize = 6;
const ARCHITECT_SLOTS: usize = 3;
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

    pub(crate) fn vault_capacity(&self) -> usize {
        if self.character.has(skill::ARCHITECTURE) {
            VAULT_SLOTS + ARCHITECT_SLOTS
        } else {
            VAULT_SLOTS
        }
    }

    /// Health of a fresh structure of this object.
    fn structure_health(&self, name: &str) -> f32 {
        let architect = if self.character.has(skill::ARCHITECTURE) {
            2.0
        } else {
            1.0
        };
        let blow = crate::gather::damage(self.tool(), &self.character);
        let blows = match name {
            "objTorch" | "objSprinkler" => 3.0,
            "objBrazier" | "objFishTrap" => 5.0,
            "objQuarry" => 30.0,
            "objFurnace"
            | "objForge"
            | "objSewingStation"
            | "objFlowerPress"
            | "objFactory"
            | "objPowerPlant"
            | "objBallista"
            | "objMiningRod"
            | "objMill"
            | "objCookpot"
            | "objLighthouse"
            | "objSlotMachine"
            | "objInscriptionTable"
            | "objCauldron"
            | "objSpiritCrystal"
            | "objCarpentryStation"
            | "objMasonryTable"
            | "objSigilMaker"
            | "objVault"
            | "objMarket"
            | "objBank"
            | "objOffshoreDrill"
            | "objShrine" => 10.0,
            _ => return 10.0 * architect,
        };

        blows * blow * architect
    }

    /// Gives a structure just put on the map what it starts with.
    pub(crate) fn furnish_structure(&mut self, id: u32) {
        let Some(object) = self.map.objects().iter().find(|object| object.id == id) else {
            return;
        };
        let name = object.name.clone();
        let spikes = name == SPIKES;
        let health = if spikes {
            crate::Species::Spikes.stats().health
        } else {
            self.structure_health(&name)
        };

        let capacity = self.vault_capacity();
        let job = Station::of(&name).map(|_| Job::default());
        let Some(object) = self.map.object_by_id(id) else {
            return;
        };

        object.health = health;
        object.max_health = health as u32;
        object.xp = 0;

        if name == VAULT {
            object.storage = vec![None; capacity];
            object.locks = vec![None; capacity];
        }

        object.job = job;

        let (job, storage) = (object.job.clone(), object.storage.clone());

        if let Some(job) = job {
            self.changes.push(Change::Station(id, job));
        }

        if !storage.is_empty() {
            self.changes.push(Change::Storage(id, storage));
        }
    }
}
