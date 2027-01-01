//! What mines, shoots and drills by itself, and turning machines nuclear. Ranges,
//! periods and yields are those of Forager 4.1.9.

use glam::{Vec2, vec2};

use crate::Sfx;
use crate::combat::{Beam, BeamKind, Shot, ShotKind, Species};
use crate::gather::{Change, breakable, damage};
use crate::map::{Kind, ROOM_OBJECTS};
use crate::registry::{self, id};
use crate::stats::skill;
use crate::{PlayerId, TICKS_PER_SECOND, World, loot};

pub const MINING_ROD: &str = "objMiningRod";
pub const BALLISTA: &str = "objBallista";
pub const QUARRY: &str = "objQuarry";
pub const DRILL: &str = "objOffshoreDrill";
pub const POWER_PLANT: &str = "objPowerPlant";
const ROD_RADIUS: f32 = 96.0;
const ROD_RANGE_SKILL: f32 = 2.0;
const ROD_DAMAGE: f32 = 4.0;
/// A rod's period, its first wait and what speed and boost take off, in ticks.
const ROD_PERIOD: i32 = 4 * TICKS_PER_SECOND as i32;
const ROD_SPEEDUP: i32 = 30;
const ROD_BOOST: i32 = 200;
const BALLISTA_RADIUS: f32 = 128.0;
const BALLISTA_RANGE_SKILL: f32 = 1.5;
const BALLISTA_PERIOD: i32 = TICKS_PER_SECOND as i32;
const BALLISTA_SPEEDUP: i32 = 7;
const BALLISTA_BOOST: i32 = 30;
const ARROW_SPEED: f32 = 8.0;
const ARROW_HEIGHT: f32 = 21.0;
/// The fastest and slowest either gets.
const FASTEST: i32 = TICKS_PER_SECOND as i32 / 2;
const SLOWEST: i32 = 8 * TICKS_PER_SECOND as i32;
const PERIOD: u32 = 20;
/// Work towards one drop of rocks, and what a new quarry already has.
const QUARRY_WORK: u32 = 600 * TICKS_PER_SECOND as u32;
pub const QUARRY_START: u32 = 595 * TICKS_PER_SECOND as u32;
const QUARRY_BOOST: f32 = 4.0;
/// Seconds of drilling before sand, and what divides them.
const DRILL_SECONDS: (u32, u32) = (30, 45);
const DRILL_HASTE: (f32, f32) = (1.0, 1.15);
const DRILL_NUCLEAR_HASTE: (f32, f32) = (2.0, 2.3);
const DRILL_SAND: (u32, u32) = (1, 2);
/// Structures that turn nuclear and what each becomes, with its picture.
const NUCLEAR: [(u8, u8, &str); 11] = [
    (1, 81, "sprNuclearFurnace"),
    (2, 82, "sprNuclearForge"),
    (3, 83, "sprNuclearSewingStation"),
    (4, 84, "sprNuclearMiningRod"),
    (5, 85, "sprNuclearOffshoreDrill"),
    (6, 86, "sprNuclearFlowerPress"),
    (7, 87, "sprNuclearFactory"),
    (8, 88, "sprNuclearPowerPlant"),
    (9, 89, "sprBallista"),
    (30, 90, "sprNuclearCarpentry"),
    (44, 91, "sprNuclearMasonry"),
];
const NUCLEAR_ENERGY: f32 = 0.35;

/// What the miners are about, which saves do not keep.
#[derive(Clone, Debug, Default)]
pub(crate) struct Work {
    wait: i32,
    /// Objects a rod still means to hit.
    queue: Vec<u32>,
    /// Ticks a drill has run, and when sand comes.
    drilled: u32,
    due: u32,
}

impl World {
    fn range(&self, base: f32, factor: f32) -> f32 {
        if self.character.has(skill::LOGISTICS) {
            base * factor
        } else {
            base
        }
    }

    /// What a ballista at `at` shoots at: the first enemy it reaches.
    pub fn ballista_target(&self, at: Vec2) -> Option<Vec2> {
        let radius = self.range(BALLISTA_RADIUS, BALLISTA_RANGE_SKILL);

        self.enemies()
            .iter()
            .find(|enemy| enemy.species != Species::Spikes && enemy.area().distance(at) <= radius)
            .map(|enemy| enemy.position)
    }

    /// Feeds a nuclear machine and says whether it may run.
    fn fed(&mut self, id: u32) -> bool {
        self.fuel(id);

        self.map
            .objects()
            .iter()
            .find(|object| object.id == id)
            .is_some_and(|object| !object.upkeep.nuclear || object.upkeep.fuel_timer >= 0)
    }

    /// A machine's period after speed, boost and droid, doubled in pace once
    /// nuclear.
    fn period(&mut self, id: u32, base: i32, speedup: i32, boost: i32) -> Option<i32> {
        let boosted = self.spend_boost(id)?;
        let object = self.map.objects().iter().find(|object| object.id == id)?;
        let droid = i32::from(object.upkeep.droid.is_some());
        let charged = i32::from(self.is_charged(id));
        // A charge counts once here, not four times as it does for work.
        let speed = (self.craft_speed(object, false) as i32) - droid - charged * 4;
        let nuclear = i32::from(object.upkeep.nuclear) + 1;
        let period = base - (speed + droid + charged) * speedup - i32::from(boosted) * boost;

        Some(period.clamp(FASTEST / nuclear, SLOWEST / nuclear))
    }

    /// One round of rods, ballistas and quarries.
    pub(crate) fn run_machines(&mut self) {
        if self.map.tiles().is_empty() {
            return;
        }

        self.run_drills();

        if !self.ticks.is_multiple_of(PERIOD) {
            return;
        }

        let machines: Vec<(u32, String)> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                object.id < ROOM_OBJECTS
                    && [MINING_ROD, BALLISTA, QUARRY].contains(&object.name.as_str())
            })
            .map(|object| (object.id, object.name.clone()))
            .collect();

        for (id, name) in machines {
            match name.as_str() {
                MINING_ROD => self.run_rod(id),
                BALLISTA => self.run_ballista(id),
                _ => self.run_quarry(id),
            }
        }
    }

    fn rod_targets(&mut self, at: Vec2) -> Vec<u32> {
        let radius = self.range(ROD_RADIUS, ROD_RANGE_SKILL);
        let mut targets: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                let mined = match object.kind {
                    Kind::Resource => breakable(object) && !crate::gather::usable(object),
                    Kind::Plant => {
                        breakable(object)
                            && loot::ripe(&object.name, object.frame)
                            && object.name != crate::MUSHROOM
                    }
                    Kind::Other => false,
                };

                mined && object.id < ROOM_OBJECTS && object.area().distance(at) <= radius
            })
            .map(|object| object.id)
            .collect();

        for index in (1..targets.len()).rev() {
            targets.swap(index, self.rng.range(0, index as u32) as usize);
        }

        targets
    }

    fn run_rod(&mut self, id: u32) {
        if !self.fed(id) {
            return;
        }

        let work = self.works.entry(id).or_insert(Work {
            wait: ROD_PERIOD / 2,
            ..Work::default()
        });

        if work.wait > 0 {
            work.wait -= PERIOD as i32;

            return;
        }

        let Some(period) = self.period(id, ROD_PERIOD, ROD_SPEEDUP, ROD_BOOST) else {
            return;
        };
        let Some(at) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == id)
            .map(|object| object.position)
        else {
            return;
        };
        let mut queue = self
            .works
            .get_mut(&id)
            .map(|work| std::mem::take(&mut work.queue))
            .unwrap_or_default();

        if queue.is_empty() {
            queue = self.rod_targets(at);
        }

        let next = if queue.is_empty() {
            None
        } else {
            Some(queue.remove(0))
        };

        if let Some(work) = self.works.get_mut(&id) {
            work.wait = period;
            work.queue = queue;
        }

        let Some(index) = next.and_then(|next| {
            self.map
                .objects()
                .iter()
                .position(|object| object.id == next)
        }) else {
            return;
        };
        let area = self.map.objects()[index].area();

        self.sound(Sfx::MiningLaser);
        self.arena_beam(Beam {
            kind: BeamKind::Laser,
            from: at,
            to: (area.min + area.max) * 0.5,
            ticks: 30,
        });

        let own = if self.character.has(skill::DROID_POWER) {
            ROD_DAMAGE * 2.0
        } else {
            ROD_DAMAGE
        };
        let force = own + self.power(damage(self.tool(), &self.character));

        let force = self.blow_force(index, force);

        self.damage_object(index, force, false);
    }

    fn run_ballista(&mut self, id: u32) {
        if !self.fed(id) {
            return;
        }

        let Some((at, cooldown, nuclear)) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == id)
            .map(|object| {
                (
                    object.position,
                    object.upkeep.cooldown,
                    object.upkeep.nuclear,
                )
            })
        else {
            return;
        };

        if cooldown > 0 {
            self.maintain(id, |upkeep| {
                upkeep.cooldown = upkeep.cooldown.saturating_sub(PERIOD);
            });

            return;
        }

        let Some(target) = self.ballista_target(at) else {
            return;
        };
        let Some(period) = self.period(id, BALLISTA_PERIOD, BALLISTA_SPEEDUP, BALLISTA_BOOST)
        else {
            return;
        };
        let Some(owner) = self.players.keys().next().copied() else {
            return;
        };
        let from = at - vec2(0.0, ARROW_HEIGHT);
        let way = (target - from).normalize_or_zero();

        let kind = if nuclear {
            ShotKind::NuclearSiege
        } else {
            ShotKind::Siege
        };

        self.maintain(id, |upkeep| upkeep.cooldown = period as u32);
        self.sound(if nuclear {
            Sfx::NuclearArrow
        } else {
            Sfx::SiegeArrow
        });
        self.arena_shot(Shot::siege(kind, from, way * ARROW_SPEED, owner));
    }

    fn run_quarry(&mut self, id: u32) {
        let Some(boosted) = self.spend_boost(id) else {
            return;
        };
        let Some((at, speed)) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == id)
            .map(|object| (object.position, self.craft_speed(object, false)))
        else {
            return;
        };
        let speed = speed + if boosted { QUARRY_BOOST } else { 0.0 };
        let Some(object) = self.map.object_by_id(id) else {
            return;
        };

        object.upkeep.work += (speed * PERIOD as f32) as u32;

        if object.upkeep.work < QUARRY_WORK {
            return;
        }

        self.maintain(id, |upkeep| upkeep.work = 0);
        self.read_scroll(crate::consume::Scroll::Miner, at);
    }

    /// Drills with something to make drag up sand as they go.
    fn run_drills(&mut self) {
        let drills: Vec<(u32, Vec2, bool)> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                object.name == DRILL
                    && object
                        .job
                        .as_ref()
                        .is_some_and(|job| job.item != crate::NOTHING)
                    && (!object.upkeep.nuclear || object.upkeep.fuel_timer > 0)
            })
            .map(|object| (object.id, object.position, object.upkeep.nuclear))
            .collect();

        for (id, at, nuclear) in drills {
            let first = self.rng.range(DRILL_SECONDS.0, DRILL_SECONDS.1) * TICKS_PER_SECOND as u32;
            let work = self.works.entry(id).or_default();

            if work.due == 0 {
                work.due = first;
            }

            work.drilled += 1;

            if work.drilled < work.due {
                continue;
            }

            work.drilled = 0;

            let sand = self.rng.range(DRILL_SAND.0, DRILL_SAND.1) as f32;
            let count = self.yield_at(sand, at) * if nuclear { 3 } else { 2 };
            let haste = if nuclear {
                DRILL_NUCLEAR_HASTE
            } else {
                DRILL_HASTE
            };
            let haste = self.rng.between(haste.0, haste.1);
            let seconds = self.rng.range(DRILL_SECONDS.0, DRILL_SECONDS.1) as f32;

            if let Some(work) = self.works.get_mut(&id) {
                work.due = (seconds / haste * TICKS_PER_SECOND) as u32;
            }

            self.drop_item(registry::key(id::SAND).to_owned(), count, at);
        }
    }

    /// Makes a structure another one with a look of its own.
    fn transform(&mut self, id: u32, structure: u8, sprite: &str) {
        if let Some(object) = self.map.object_by_id(id) {
            object.structure = Some(structure);
        }

        self.dress(id, sprite.to_owned());
    }

    pub(crate) fn dress(&mut self, id: u32, sprite: String) {
        if let Some(object) = self.map.object_by_id(id) {
            object.sprite = Some(sprite.clone());
            self.changes.push(Change::Dressed(id, sprite));
        }
    }

    /// Nuclear machinery on a structure that can take it.
    pub(crate) fn upgrade(&mut self, player: PlayerId, target: u32) -> bool {
        let Some(object) = self.map.objects().iter().find(|object| object.id == target) else {
            return false;
        };
        let Some(&(_, becomes, sprite)) = NUCLEAR
            .iter()
            .find(|&&(from, ..)| object.structure == Some(from) && !object.upkeep.nuclear)
        else {
            return false;
        };

        self.tire_of(player, NUCLEAR_ENERGY);
        self.sound(Sfx::NuclearUpgrade);
        self.transform(target, becomes, sprite);
        self.maintain(target, |upkeep| upkeep.nuclear = true);
        self.feat_nuclear();

        true
    }
}
