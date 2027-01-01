//! Things that turn up at a scroll or a boon. Lists are those of Forager 4.1.9; how
//! thickly they are laid, and the health of each, are read from saves or guessed.

use glam::IVec2;

use crate::combat::Species;
use crate::consume::{Scroll, around};
use crate::creation::{CRITTERS, PEOPLE};
use crate::gather::{Change, DIG_SPOT};
use crate::map::{Biome, Kind, MAP_TILES, Object, ROOM_OBJECTS, TILE, cell};
use crate::registry;
use crate::vitals::buff;
use crate::{CHEST, CHEST_SMALL, Vec2, World, vec2};

const TREE: &str = "objTree";
const STARFALL: &str = "objStarfall";
const ANIMALS: [&str; 3] = ["objCow", "objChicken", "objSheep"];
/// What the wizard scroll turns into animals, besides what grows.
const ENEMIES: [Species; 4] = [
    Species::Slime,
    Species::Boar,
    Species::Skeleton,
    Species::Demon,
];

/// Of what can turn up, what no other list names: scrolls, boons and enemies.
const SPAWNABLE: [&str; 45] = [
    CHEST,
    CHEST_SMALL,
    crate::MUSHROOM,
    "objBush",
    "objFlower",
    "objWheat",
    "objCotton",
    "objBeet",
    "objCactus",
    "objHotPepper",
    "objNightshade",
    "objPumpkin",
    "objLavender",
    "objCinderbloom",
    TREE,
    "objRock",
    "objDesertRock",
    "objCrystal",
    "objVolcanoRock",
    "objObsidianRock",
    STARFALL,
    ANIMALS[0],
    ANIMALS[1],
    ANIMALS[2],
    DIG_SPOT,
    // Enemies, for the space each takes.
    Species::Slime.object_name(),
    Species::Boar.object_name(),
    Species::UndeadBoar.object_name(),
    Species::Skeleton.object_name(),
    Species::Archer.object_name(),
    Species::Demon.object_name(),
    Species::ThunderSpirit.object_name(),
    Species::ThunderBoss.object_name(),
    Species::Watcher.object_name(),
    Species::ElectricSpikes.object_name(),
    Species::Spikes.object_name(),
    Species::Wizrob.object_name(),
    Species::WizrobBoss.object_name(),
    Species::FloatingSkull.object_name(),
    Species::DemonBoss.object_name(),
    Species::SlimeKing.object_name(),
    Species::SkeletonKing.object_name(),
    Species::DarkBeet.object_name(),
    Species::ToxicGuardian.object_name(),
    Species::ToxicCrystal.object_name(),
];

/// What lands are laid out with, and what turns up by itself.
const SCENERY: [&str; 39] = [
    "objTreasureChestVoid",
    "objVoidRose",
    "objVoidstoneRock",
    "objWizardTower",
    "objSkullBrazier",
    "objPushDownPillar",
    "objEyeStatue",
    "objObelisk",
    "objFrozenChest",
    "objSleepingStatue",
    "objDruidTree",
    "objReceptorBig",
    "objBonePile",
    "objGemSocketPillar",
    "objGiantBeet",
    "objBloodAltar",
    "objBell",
    "objFairyPond",
    "objGiantBeetSmaller",
    "objAncientTombEntrance",
    "objSkullMazeEntrance",
    "objCrystalCaveEntrance",
    "objFireTempleEntrance",
    "objRunicPillar",
    "objGiantCrystal",
    "objDontSaveHere",
    "objSpaceTower",
    "objMuseum",
    "objPictographMonolith",
    "objVolcanoPushDownPillar",
    "objRainbow",
    "objRunicHint",
    "objTreeSapling",
    "objVolcanoRockBig",
    "objGrave",
    "objUraniumRock",
    "objMagicDeer",
    "objWizard",
    crate::PET,
];

/// Every kind of object that can be put into the world. It needs an example of
/// each, with what the game's data says about it.
pub fn spawnable() -> impl Iterator<Item = &'static str> {
    SPAWNABLE
        .into_iter()
        .chain(SCENERY)
        .chain(PEOPLE)
        .chain(CRITTERS)
        .chain(
            registry::structures()
                .iter()
                .map(|structure| structure.object),
        )
}

/// What the druid scroll grows; a name listed twice comes up twice as often.
const fn plants(biome: Biome) -> &'static [&'static str] {
    match biome {
        Biome::Grass => &["objBush", "objFlower", "objWheat", "objCotton", "objBeet"],
        Biome::Desert => &["objCactus", "objHotPepper"],
        Biome::Graveyard => &["objNightshade", "objPumpkin"],
        Biome::Snow => &[TREE, TREE, "objLavender"],
        Biome::Volcano => &[TREE, TREE, "objCinderbloom"],
    }
}

const ROCKS: [&str; 6] = [
    "objRock",
    "objRock",
    "objDesertRock",
    "objCrystal",
    "objVolcanoRock",
    "objObsidianRock",
];
/// Fireballs in the ring of the demon scroll.
const RING: u16 = 45;
/// The tiles along the side of what a scroll covers.
const FILL: i32 = 12;
/// How far from the player a star may fall, in tiles either way.
const STAR_REACH: i32 = 8;
/// Places tried for a falling star.
const STAR_TRIES: usize = 64;
/// Ticks a structure stays boosted by the builder scroll.
const BOOST_TICKS: u32 = 3600;
/// Experience of the sage scroll, in percent of what the level takes.
const SAGE_LOW: u32 = 5;
const SAGE_HIGH: u32 = 15;
/// How far the builder and wizard scrolls reach.
const SCROLL_RADIUS: f32 = 192.0;
/// A rock's pictures say which ore it holds.
const ROCK_FRAMES: u32 = 8;
/// A crop that is fully grown.
const GROWN_FRAME: u8 = 2;

impl World {
    /// Gives the world the example of each object it may spawn, as `data.win` has it.
    pub fn set_prototypes(&mut self, prototypes: Vec<Object>) {
        self.prototypes = prototypes
            .into_iter()
            .map(|object| (object.name.clone(), object))
            .collect();
    }

    pub fn prototypes(&self) -> impl Iterator<Item = &Object> {
        self.prototypes.values()
    }

    /// Places a fresh object, as a change a mirror can take over.
    pub(crate) fn spawn(&mut self, name: &str, position: Vec2, frame: u8) {
        self.spawn_with(name, position, frame, |_| {});
    }

    /// As [`World::spawn`], for a chest that shows another picture than usual.
    pub(crate) fn spawn_marked(&mut self, name: &str, position: Vec2, sprite: &str) {
        self.spawn_with(name, position, 0, |object| {
            object.sprite = Some(sprite.to_owned());
        });
    }

    /// Takes over an object spawned in the world this one mirrors.
    pub(crate) fn take_over(&mut self, spawned: Object) {
        let Some(prototype) = self.prototypes.get(&spawned.name) else {
            return;
        };
        let mut object = prototype.clone();

        object.id = spawned.id;
        object.position = spawned.position;
        object.frame = spawned.frame;
        object.health = spawned.health;
        object.max_health = spawned.max_health;
        object.xp = spawned.xp;
        object.sprite = spawned.sprite;
        object.riddle = spawned.riddle;
        object.door = self.map.door_for(&object.name, object.position);
        self.map.add_object(object);
    }

    pub(crate) fn outdoors(&self, position: Vec2) -> bool {
        position.cmplt(self.map.overworld_size()).all()
    }

    /// Whether a tile is bare ground that nothing and nobody stands on.
    pub(crate) fn free(&self, at: IVec2) -> bool {
        let within = |index: i32| (0..MAP_TILES as i32).contains(&index);
        let ground = within(at.x)
            && within(at.y)
            && self
                .map
                .tile(at.x as usize, at.y as usize)
                .is_some_and(|tile| tile.ground != 0);
        let corner = at.as_vec2() * TILE;
        let tile = crate::Area {
            min: corner,
            max: corner + TILE,
        };

        ground
            && !self.map.floored(at)
            && self.map.dirt_at(at).is_none()
            && !self
                .players
                .values()
                .any(|player| tile.overlaps(self.body.at(player.position)))
            && !self
                .map
                .objects()
                .iter()
                .any(|object| cell(object.position) == at || object.area().overlaps(tile))
    }

    /// The free tiles of the square a scroll covers around `position`.
    fn fill(&self, position: Vec2) -> Vec<IVec2> {
        let corner = cell(position) - IVec2::splat(FILL / 2);

        (0..FILL)
            .flat_map(|column| (0..FILL).map(move |row| corner + IVec2::new(column, row)))
            .filter(|&at| self.free(at))
            .collect()
    }

    /// Puts one of what `pick` names on every free tile around `position`.
    fn sow(&mut self, position: Vec2, pick: impl Fn(Biome) -> &'static [&'static str]) {
        for at in self.fill(position) {
            let middle = (at.as_vec2() + 0.5) * TILE;
            let biome = Biome::at(middle);

            if let Some(name) = self.rng.pick(pick(biome)) {
                let frame = self.frame_for(name, biome);

                self.spawn(name, middle, frame);
            }
        }
    }

    /// Which picture a fresh object shows.
    fn frame_for(&mut self, name: &str, biome: Biome) -> u8 {
        if ROCKS.contains(&name) && name != "objCrystal" && name != "objObsidianRock" {
            return self.rng.range(0, ROCK_FRAMES - 1) as u8;
        }

        if name == TREE {
            // Trees look like those already standing in the same biome.
            return self
                .map
                .objects()
                .iter()
                .find(|object| object.name == TREE && Biome::at(object.position) == biome)
                .map_or(0, |object| object.frame);
        }

        if self
            .prototypes
            .get(name)
            .is_some_and(|object| object.kind == Kind::Plant)
        {
            GROWN_FRAME
        } else {
            0
        }
    }

    pub(crate) fn spawn_dig_spots(&mut self, position: Vec2) {
        if !self.outdoors(position) {
            return;
        }

        for at in self.fill(position) {
            self.spawn(DIG_SPOT, (at.as_vec2() + 0.5) * TILE, 0);
        }
    }

    pub(crate) fn read_scroll(&mut self, scroll: Scroll, position: Vec2) {
        match scroll {
            Scroll::Sage => {
                let percent = self.rng.range(SAGE_LOW, SAGE_HIGH);

                self.gain_experience(self.vitals.next_level * percent as f32 / 100.0);
            }
            Scroll::Builder => self.boost_structures(position),
            Scroll::Druid => self.sow(position, plants),
            Scroll::Miner => self.sow(position, |_| &ROCKS),
            Scroll::Wizard => self.transmute(position),
            Scroll::Star => self.call_star(position),
            Scroll::Demon => self.ring_of_fire(position),
        }
    }

    fn ring_of_fire(&mut self, position: Vec2) {
        for number in 0..RING {
            let turn = std::f32::consts::TAU * f32::from(number) / f32::from(RING);

            self.hurl_fire(position, Vec2::from_angle(turn));
        }
    }

    fn boost_structures(&mut self, position: Vec2) {
        let near: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                object.structure.is_some()
                    && object.id < ROOM_OBJECTS
                    && object.position.distance(position) <= SCROLL_RADIUS
            })
            .map(|object| object.id)
            .collect();

        for id in near {
            self.maintain(id, |upkeep| upkeep.boost = BOOST_TICKS);
        }
    }

    fn transmute(&mut self, position: Vec2) {
        let area = around(position, SCROLL_RADIUS * 2.0 / TILE);
        let turned: Vec<(u32, Vec2)> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                object.id < ROOM_OBJECTS
                    && object.kind != Kind::Other
                    && area.contains(object.position)
                    && object.position.distance(position) <= SCROLL_RADIUS
            })
            .map(|object| (object.id, object.position))
            .collect();

        for (id, at) in turned {
            self.map.remove(id);
            self.changes.push(Change::Removed(id));

            if let Some(animal) = self.rng.pick(&ANIMALS) {
                self.spawn(animal, at, 0);
            }
        }

        for at in self.banish(position, SCROLL_RADIUS, &ENEMIES) {
            if let Some(animal) = self.rng.pick(&ANIMALS) {
                self.spawn(animal, at, 0);
            }
        }
    }

    fn call_star(&mut self, position: Vec2) {
        let from = cell(position);
        let span = 2 * STAR_REACH as u32;

        for _ in 0..STAR_TRIES {
            let offset = IVec2::new(
                self.rng.range(0, span) as i32 - STAR_REACH,
                self.rng.range(0, span) as i32 - STAR_REACH,
            );

            if self.free(from + offset) {
                let at = (from + offset).as_vec2() * TILE + vec2(TILE * 0.5, TILE * 0.5);

                self.spawn(STARFALL, at, 0);

                return;
            }
        }
    }

    /// What gathered stacks are multiplied by thanks to buffs.
    pub(crate) fn buff_multiplier(&self) -> f32 {
        /// How much more lucky players find.
        const LUCKY: f32 = 1.8;

        if self.has_buff(buff::LUCKY) {
            LUCKY
        } else {
            1.0
        }
    }
}
