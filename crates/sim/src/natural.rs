//! What turns up by itself outdoors, and what grows. The draw, its odds, its pace
//! and where things may appear are those of Forager 4.1.9.

use glam::{IVec2, Vec2};

use crate::Sfx;
use crate::combat::Species;
use crate::gather::{Change, DIG_SPOT};
use crate::map::{Area, Biome, Kind, LAND_TILES, LANDS, MAP_TILES, TILE, cell};
use crate::registry::{self, Cap, Cond};
use crate::{TICKS_PER_SECOND, World, build, vec2};

/// Seconds between two spawns, the fewest and the most.
const WAIT_SECONDS: (f32, f32) = (5.0, 15.0);
/// Ticks of a fresh world before the first.
const FIRST_WAIT: u32 = 30 * 60;
/// Resources for each land at which spawning rests.
const MOST_PER_LAND: usize = 24;
/// Lands for each further try, and the lands from which there are any.
const LANDS_PER_TRY: u32 = 8;
const LANDS_WITH_MORE: u32 = 2;
/// Lands from which structures keep spawns off a wider way.
const LANDS_WITH_ROOM: u32 = 4;
/// Places tried before giving up on a spawn.
const TRIES: usize = 60;
/// Tries after which a structure that is not a light or a rod is let near.
const CROWDED_TRIES: usize = 30;
/// Nothing turns up closer to a player, nor with more lands to a structure.
const CLEARANCE: f32 = 48.0;
/// Structures that do not count as the nearest one.
const UNCOUNTED: [&str; 3] = ["objMiningRod", "objTorch", "objBrazier"];
/// Far above what the game gets to; keeps messages small.
const MOST_ENEMIES: usize = 256;
/// A starfall is forced this often.
const STARFALL_PERIOD: u32 = 75 * 60 * TICKS_PER_SECOND as u32;
const STARFALL_SPAWNER: &str = "objStarfallSpawner";
const STARFALL: &str = "objStarfall";
/// Ticks a falling star takes to arrive.
const FALL_TICKS: u16 = 168;
/// What stands this near where a star lands is destroyed.
const IMPACT: f32 = 32.0;
const IMPACT_HEARTS: u8 = 10;
/// How far from the edge of the world a star may land.
const STAR_MARGIN: f32 = 16.0;
/// Ticks between two rounds of growing, and what a round adds, more on watered
/// dirt.
const GROW_PERIOD: u32 = 20;
const GROWTH: u16 = 20;
const WATERED_GROWTH: u16 = 30;
/// The picture from which a plant has grown.
pub(crate) const GROWN: u8 = 2;
const SAPLING: &str = "objTreeSapling";
const TREE: &str = "objTree";
const FLOWER: &str = "objFlower";

/// Ticks a plant takes for each picture it grows by.
fn growth_period(name: &str) -> Option<u16> {
    let seconds = match name {
        "objBush" => 120,
        "objFlower" => 70,
        "objCotton" | "objBeet" | "objWheat" | "objHotPepper" => 75,
        "objPumpkin" => 100,
        SAPLING => 240,
        _ => return None,
    };

    Some(seconds * TICKS_PER_SECOND as u16)
}

/// What is on the way to turning up.
#[derive(Default)]
pub(crate) struct Wilds {
    /// Ticks until something may turn up.
    wait: Option<u32>,
    /// Ticks towards the next forced starfall, and what it takes.
    towards_star: u32,
    star_after: Option<u32>,
    /// A starfall can be drawn tonight.
    armed: bool,
}

/// The tiles something with this area stands on; plants only by their bottom row.
pub(crate) fn footprint(area: Area, plant: bool) -> impl Iterator<Item = IVec2> {
    let last = MAP_TILES as i32 - 1;
    let low = |pixel: f32| ((pixel / TILE) as i32).clamp(0, last);
    // The right and bottom edges name the outermost pixels.
    let high = |pixel: f32| (((pixel - 1.0) / TILE).ceil() as i32).clamp(0, last + 1);
    let (left, right) = (low(area.min.x), high(area.max.x));
    let bottom = high(area.max.y);
    let top = if plant { bottom - 1 } else { low(area.min.y) };

    (left..right.max(left + 1))
        .flat_map(move |column| (top..bottom.max(top + 1)).map(move |row| IVec2::new(column, row)))
}

impl World {
    pub(crate) fn grows_when_new(&self, name: &str, frame: u8) -> bool {
        match name {
            "objCotton" | "objBeet" | "objWheat" | "objHotPepper" | "objPumpkin" | SAPLING => true,
            "objBush" | FLOWER => frame < GROWN,
            _ => false,
        }
    }

    /// Whether this object is a plant that grows, as the save notes.
    pub fn grows(&self, id: u32) -> bool {
        self.sprouts.contains_key(&id)
    }

    /// For a plant of a save that is still to grow.
    pub fn sprout(&mut self, id: u32) {
        self.sprouts.insert(id, 0);
    }

    /// One round of growth, once in [`GROW_PERIOD`] ticks.
    pub(crate) fn grow_plants(&mut self) {
        if !self.ticks.is_multiple_of(GROW_PERIOD) {
            return;
        }

        let growing: Vec<u32> = self.sprouts.keys().copied().collect();

        for id in growing {
            let Some(object) = self.map.objects().iter().find(|object| object.id == id) else {
                self.sprouts.remove(&id);

                continue;
            };
            let (frame, position, name) = (object.frame, object.position, object.name.clone());
            let Some(period) = growth_period(&name).filter(|_| frame < GROWN) else {
                continue;
            };
            let watered = self
                .map
                .dirt_at(cell(position))
                .is_some_and(|dirt| dirt.irrigated);
            let Some(progress) = self.sprouts.get_mut(&id) else {
                continue;
            };

            *progress += GROWTH + if watered { WATERED_GROWTH } else { 0 };

            if *progress < period {
                continue;
            }

            *progress = 0;

            if name == SAPLING {
                self.remove_object(id);
                self.create(TREE, position);

                continue;
            }

            let mut next = frame + 1;

            // A grown flower shows one of its colours.
            if name == FLOWER && next == GROWN {
                next = self.fresh_frame(FLOWER, position);
            }

            if let Some(object) = self.map.object_by_id(id) {
                object.frame = next;
                self.changes.push(Change::Switched(id, next));
            }
        }
    }

    /// Arms the night's starfall, brings down falling stars and lets things turn up
    /// now and then.
    pub(crate) fn populate(&mut self) {
        // Nothing turns up by itself in the Void.
        if self.map.tiles().is_empty() || self.in_void() {
            return;
        }

        if self.clock.state() == crate::clock::NIGHT && self.clock.timer() == 0 {
            self.wilds.armed = true;
        }

        self.land_stars();
        self.force_star();

        let lands = self.character.lands;

        if self.naturals() >= MOST_PER_LAND * lands as usize {
            return;
        }

        let wait = self.wilds.wait.get_or_insert(FIRST_WAIT);

        *wait = wait.saturating_sub(1);

        if *wait > 0 {
            return;
        }

        let seconds = self.rng.between(WAIT_SECONDS.0, WAIT_SECONDS.1);

        self.wilds.wait = Some((seconds * TICKS_PER_SECOND) as u32);

        let tries = 1 + if lands > LANDS_WITH_MORE {
            lands.div_ceil(LANDS_PER_TRY)
        } else {
            0
        };

        for _ in 0..tries {
            self.spawn_natural(None);
        }
    }

    fn naturals(&self) -> usize {
        self.map
            .objects()
            .iter()
            .filter(|object| object.kind == Kind::Resource && self.outdoors(object.position))
            .count()
    }

    /// With very little left, the next spawn does not wait.
    pub(crate) fn hurry_spawns(&mut self) {
        if self.naturals() < self.character.lands as usize {
            self.wilds.wait = Some(0);
        }
    }

    fn force_star(&mut self) {
        let after = *self.wilds.star_after.get_or_insert(STARFALL_PERIOD);
        let before = self.wilds.towards_star;

        self.wilds.towards_star = before.saturating_add(1);

        if before < after {
            return;
        }

        self.wilds.towards_star = if self.spawn_natural(Some(STARFALL_SPAWNER)) {
            0
        } else {
            (after * 3).div_ceil(4)
        };
        self.wilds.star_after = Some(STARFALL_PERIOD);
    }

    fn land_stars(&mut self) {
        let mut landed = Vec::new();

        self.arena.scene.falling.retain_mut(|(at, ticks)| {
            *ticks -= 1;

            if *ticks == 0 {
                landed.push(*at);
            }

            *ticks > 0
        });

        for at in landed {
            self.crush(at);
            self.sound(Sfx::StarImpact);

            let frame = self.fresh_frame(STARFALL, at);

            self.spawn_with(STARFALL, at, frame, |_| {});
        }
    }

    /// Destroys what stands where a star comes down.
    fn crush(&mut self, at: Vec2) {
        let crushed: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                (object.kind == Kind::Resource
                    || crate::creation::CRITTERS.contains(&&*object.name))
                    && object.position.distance(at) <= IMPACT
            })
            .map(|object| object.id)
            .collect();

        for id in crushed {
            self.destroy(id);
        }

        self.vaporize(at, IMPACT);

        let struck: Vec<_> = self
            .players
            .iter()
            .filter(|(_, player)| self.body.at(player.position).distance(at) <= IMPACT / 4.0)
            .map(|(&id, _)| id)
            .collect();

        for id in struck {
            self.wound(id, IMPACT_HEARTS, true);
        }
    }

    /// Sets a falling star on its way.
    pub(crate) fn call_down_star(&mut self, position: Vec2) {
        let margin = Vec2::splat(STAR_MARGIN);
        let at = position.clamp(margin, self.map.overworld_size() - margin);

        self.wilds.towards_star = 0;
        self.arena.scene.falling.push((at, FALL_TICKS));
        self.sound(Sfx::StarCalled);
    }

    /// An enemy that turns up by itself.
    pub(crate) fn appear(&mut self, species: Species, position: Vec2) -> u32 {
        let mut enemy = self.enemy_at(species, position);
        let id = enemy.id;

        // Skeletons of the night go back into the ground, but in the classic game.
        enemy.set_survives_day(species != Species::Skeleton);

        if species == Species::Demon {
            self.sound(Sfx::DemonSpawn);
        }

        self.spawned_anew(&mut enemy);
        self.push_enemy(enemy);

        id
    }

    /// Tries to put something on free ground of an owned land: what `forced` names,
    /// else whatever is drawn for the biome, drawn anew for each place. Says whether
    /// anything turned up.
    pub(crate) fn spawn_natural(&mut self, forced: Option<&'static str>) -> bool {
        if self.enemies().len() >= MOST_ENEMIES {
            return false;
        }

        let owned: Vec<(usize, usize)> = (0..LANDS)
            .flat_map(|column| (0..LANDS).map(move |row| (column, row)))
            .filter(|&(column, row)| self.progress.owns_land(column, row))
            .collect();

        if owned.is_empty() {
            return false;
        }

        let size = self.map.overworld_size();

        for tries in 0..TRIES {
            let pick = self.rng.range(0, owned.len() as u32 - 1) as usize;
            let (column, row) = owned[pick];
            // Twelve is among the tiles drawn, which is the first of the next land.
            let mut along = |land: usize| {
                let tile = self.rng.range(0, LAND_TILES as u32) as usize;

                (land * LAND_TILES + tile) as f32 * TILE + TILE * 0.5
            };
            let position = vec2(along(column), along(row)).clamp(Vec2::ZERO, size);
            let Some(name) = forced.or_else(|| self.draw_spawn(Biome::at(position))) else {
                continue;
            };

            if !self.clear_for_spawn(name, position, tries) {
                continue;
            }

            if name == STARFALL_SPAWNER {
                self.call_down_star(position);

                return true;
            }

            return self.create(name, position).is_some();
        }

        false
    }

    pub(crate) fn clear_for_spawn(&self, name: &str, position: Vec2, tries: usize) -> bool {
        let extent = self
            .prototypes
            .get(name)
            .map_or_else(Area::default, |object| object.extent);
        let area = extent.at(position);
        let lands = self.character.lands;
        let near = |other: Area| area.gap(other) < CLEARANCE;

        if self
            .players
            .values()
            .any(|player| near(self.body.at(player.position)))
        {
            return false;
        }

        let mut structures: Vec<_> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.structure.is_some() && self.outdoors(object.position))
            .collect();

        structures.sort_by(|a, b| {
            a.position
                .distance(position)
                .total_cmp(&b.position.distance(position))
        });

        // The lights and rods nearer than any other structure do not count.
        let counted = structures
            .iter()
            .position(|object| !UNCOUNTED.contains(&object.name.as_str()))
            .map_or(&[][..], |first| &structures[first..]);
        let crowded = lands > LANDS_WITH_MORE && counted.iter().any(|object| near(object.area()));
        let by_nearest = lands > LANDS_WITH_ROOM
            && tries < CROWDED_TRIES
            && counted.first().is_some_and(|object| near(object.area()));

        if crowded || by_nearest || self.map.dirt_at(cell(position)).is_some() {
            return false;
        }

        if name == DIG_SPOT
            && self
                .map
                .objects()
                .iter()
                .any(|object| object.name == DIG_SPOT && object.position == position)
        {
            return false;
        }

        let plant = self
            .prototypes
            .get(name)
            .is_some_and(|object| object.kind == Kind::Plant);

        footprint(area, plant).all(|at| self.spawnable(at))
    }

    /// Whether a tile is bare ground that nothing stands on.
    fn spawnable(&self, at: IVec2) -> bool {
        let centre = (at.as_vec2() + 0.5) * TILE;

        self.map.walkable(centre)
            && !self.map.floored(at)
            && !self.tile_taken(at)
            && !self
                .enemies()
                .iter()
                .any(|enemy| footprint(enemy.area(), false).any(|held| held == at))
            && !self.map.objects().iter().any(|object| {
                build::is_creature(&object.name)
                    && footprint(object.area(), false).any(|held| held == at)
            })
    }

    /// Whether something solid, a plant or a bridge holds a tile.
    pub(crate) fn tile_taken(&self, at: IVec2) -> bool {
        self.map.bridged(at)
            || self.map.objects().iter().any(|object| {
                let plant = object.kind == Kind::Plant;

                (object.solid || plant) && footprint(object.area(), plant).any(|held| held == at)
            })
    }

    /// Which kind comes up in a biome, each as likely as its terms that hold.
    pub(crate) fn draw_spawn(&mut self, biome: Biome) -> Option<&'static str> {
        let mut drawn = Vec::new();
        let mut total = 0;

        for spawn in registry::spawns() {
            let mut weight = 0;

            for term in spawn.terms {
                if self.holds_all(term.when, biome) {
                    weight += term.weight;
                }
            }

            if weight > 0 {
                total += weight;
                drawn.push((total, spawn.object));
            }
        }

        self.wilds.armed = false;

        if total == 0 {
            return None;
        }

        let roll = self.rng.range(0, total - 1);

        drawn
            .iter()
            .find(|&&(upto, _)| roll < upto)
            .map(|&(_, object)| object)
    }

    fn holds_all(&mut self, conditions: &[Cond], biome: Biome) -> bool {
        conditions
            .iter()
            .all(|condition| self.holds(condition, biome))
    }

    fn chance(&mut self, percent: u32) -> bool {
        self.rng.between(0.0, 100.0) <= percent as f32
    }

    pub(crate) fn wears_item(&self, item: u16) -> bool {
        self.gear().any(|(_, worn)| worn == registry::key(item))
    }

    fn holds(&mut self, condition: &Cond, biome: Biome) -> bool {
        let lands = self.character.lands;

        match *condition {
            Cond::In(wanted) => biome == wanted,
            Cond::NotIn(unwanted) => biome != unwanted,
            Cond::Chance(percent) => self.chance(percent),
            Cond::ChanceWith {
                mut percent,
                skill,
                gear,
            } => {
                if self.character.has(skill.0) {
                    percent += skill.1;
                }

                if self.wears_item(gear.0) {
                    percent += gear.1;
                }

                self.chance(percent)
            }
            Cond::ChanceOfLevel => self.chance(self.vitals.level),
            Cond::CoinFlip => self.rng.percent(50),
            Cond::LandsAboveOrSingle(count) => lands > count || self.character.is_single_island(),
            Cond::LandsAtLeast(count) => lands >= count,
            Cond::LandsAbove(count) => lands > count,
            Cond::LevelAtLeast(level) => self.vitals.level >= level,
            Cond::LevelOrLands {
                level,
                lands: wanted,
            } => self.vitals.level >= level || lands >= wanted,
            Cond::Single => self.character.is_single_island(),
            Cond::Classic => self.character.is_classic(),
            Cond::Hard => self.character.is_hard(),
            Cond::Night => self.clock.is_night(),
            Cond::Skill(skill) => self.character.has(skill),
            Cond::ChanceOrGear(percent, gear) => self.chance(percent) || self.wears_item(gear),
            Cond::Fewer(objects, cap) => {
                let count = self
                    .map
                    .objects()
                    .iter()
                    .filter(|object| objects.contains(&object.name.as_str()))
                    .count()
                    + self
                        .enemies()
                        .iter()
                        .filter(|enemy| objects.contains(&enemy.species.object_name()))
                        .count();
                let count = count as u32;

                match cap {
                    Cap::Number(most) => count < most,
                    Cap::Lands => count < lands,
                    Cap::HalfLands => count * 2 < lands,
                    Cap::LandsAndHalf => count * 2 < lands * 3,
                }
            }
            Cond::StockAtMost(item, most) => self.stock(registry::key(item)) <= most,
            Cond::EnergyAtMost(percent) => {
                self.vitals.energy <= self.vitals.max_energy * percent as f32 / 100.0
            }
            Cond::StarfallArmed => self.wilds.armed,
            Cond::Any(lists) => lists.iter().any(|list| self.holds_all(list, biome)),
        }
    }
}
