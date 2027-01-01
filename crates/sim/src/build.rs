//! Putting up structures, floors and bridges, and taking them down and mending
//! them. Costs, places and odds are those of Forager 4.1.9.

use std::collections::BTreeMap;

use glam::{IVec2, Vec2};

use crate::craft::{Job, Station};
use crate::creation::{ANIMALS, CRITTERS, PEOPLE};
use crate::gather::{Change, REACH, pointed};
use crate::map::{Area, Biome, Kind, LAND_TILES, MAP_TILES, Object, TILE, Tile, cell};
use crate::registry::{self, Structure, id};
use crate::stats::skill;
use crate::vitals::buff;
use crate::{PlayerId, TICKS_PER_SECOND, World};

pub(crate) const VAULT: &str = "objVault";

const SPIKES: &str = "objSpikes";
const SPRINKLER: &str = "objSprinkler";
const MUSHROOM: &str = "objMushroom";
/// Structures by number.
const FISH_TRAP_NUMBER: u8 = 12;
const BRIDGE: u8 = 11;
const SPRINKLER_NUMBER: u8 = 16;
const LOCOMOTIVE_NUMBER: u8 = 41;
/// Those built over water: bridges, fish traps, offshore drills and lighthouses.
const OVER_WATER: [u8; 4] = [BRIDGE, FISH_TRAP_NUMBER, 5, 23];
/// The build menu, by tab: industry, farming, economy and magic.
pub const BUILD_MENU: [&[u8]; 4] = [
    &[1, 2, 3, 4, 5, 6, 7, 8, 9],
    &[11, 12, 30, 44, 14, 15, 16, 17, 18],
    &[20, 21, 22, 23, 24],
    &[26, 27, 28, 29, 45],
];
/// What each building of a kind makes the next of it dearer by.
const SCALING: f64 = 1.15;
/// Percent each skill of a material takes off its cost.
const DISCOUNT: f64 = 25.0;
/// Ticks between two things put down.
const PLACE_TICKS: f32 = 15.0;
/// Percent of the new ground that is decorated, and the pictures drawn among.
const DETAIL_PERCENT: u32 = 12;
const DETAILS: u32 = 24;
const BUILD_EXPERIENCE: (u32, u32) = (5, 15);
const PLACE_ENERGY: f32 = 0.35;
const VAULT_SLOTS: usize = 6;
const ARCHITECT_SLOTS: usize = 3;
/// Floors by the number of their list in a save; rails do not speed walking up.
pub const FLOOR_KINDS: u8 = 13;

/// What is kept about a structure for its record.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Building {
    pub max_health: f32,
    /// Item numbers and counts paid for it, which come back when it goes.
    pub paid: Vec<(u16, u32)>,
    /// Which way a gate faces.
    pub face: i8,
    /// The words of a signpost.
    pub message: String,
    /// What a market offers: item number, count and price.
    pub stock: Vec<(u16, u32, u32)>,
    /// A signpost somebody put down, which can be written on and broken.
    pub placed: bool,
}

/// A line of the build menu.
#[derive(Clone, Debug)]
pub struct BuildOffer {
    pub structure: &'static Structure,
    pub locked: bool,
    /// Items and counts one of it takes now.
    pub cost: Vec<(&'static str, u32)>,
    pub affordable: bool,
}

/// Whether an object is a person or an animal.
pub(crate) fn is_creature(name: &str) -> bool {
    PEOPLE.contains(&name) || ANIMALS.contains(&name) || CRITTERS.contains(&name)
}

/// Whether an item in hand is put down.
pub(crate) fn placeable(item: &str) -> bool {
    registry::item_of(item).is_some_and(|item| {
        item.structure.is_some() || item.tile.is_some() || item.number == id::LANDFILL
    })
}

/// The shape of ground from which of its neighbours are ground too: up, right,
/// down and left, and the corners between two of those.
pub(crate) fn shape(set: impl Fn(i32, i32) -> bool) -> u8 {
    let (up, right, down, left) = (set(0, -1), set(1, 0), set(0, 1), set(-1, 0));
    let (up_right, down_right) = (set(1, -1), set(1, 1));
    let (down_left, up_left) = (set(-1, 1), set(-1, -1));
    // Which of the corners of a shape are filled picks among its variants.
    let pick = |corners: &[bool], shapes: &[u8]| {
        let filled = corners
            .iter()
            .rev()
            .fold(0, |filled, &corner| filled * 2 + usize::from(corner));

        shapes[filled]
    };

    match (up, right, down, left) {
        (false, false, false, false) => 44,
        (false, false, false, true) => 3,
        (false, false, true, false) => 2,
        (false, false, true, true) => pick(&[down_left], &[6, 10]),
        (false, true, false, false) => 1,
        (false, true, false, true) => 46,
        (false, true, true, false) => pick(&[down_right], &[5, 9]),
        (false, true, true, true) => pick(&[down_right, down_left], &[13, 19, 20, 21]),
        (true, false, false, false) => 47,
        (true, false, false, true) => pick(&[up_left], &[7, 11]),
        (true, false, true, false) => 45,
        (true, false, true, true) => pick(&[down_left, up_left], &[14, 22, 23, 24]),
        (true, true, false, false) => pick(&[up_right], &[4, 8]),
        (true, true, false, true) => pick(&[up_right, up_left], &[15, 25, 26, 27]),
        (true, true, true, false) => pick(&[up_right, down_right], &[12, 16, 17, 18]),
        (true, true, true, true) => pick(
            &[up_right, down_right, down_left, up_left],
            &[
                28, 29, 30, 33, 31, 37, 34, 39, 32, 36, 38, 40, 35, 41, 42, 43,
            ],
        ),
    }
}

/// The biome of the land a tile is in.
fn biome_of_tile(at: IVec2) -> Biome {
    let land = at.as_uvec2() / LAND_TILES as u32;

    Biome::of_land(land.x as usize, land.y as usize)
}

fn within_map(at: IVec2) -> bool {
    at.cmpge(IVec2::ZERO).all() && at.cmplt(IVec2::splat(MAP_TILES as i32)).all()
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
    pub fn set_building(&mut self, id: u32, building: Building) {
        self.buildings.insert(id, building);
    }

    pub fn building(&self, id: u32) -> Option<&Building> {
        self.buildings.get(&id)
    }

    pub(crate) fn vault_capacity(&self) -> usize {
        if self.character.has(skill::ARCHITECTURE) {
            VAULT_SLOTS + ARCHITECT_SLOTS
        } else {
            VAULT_SLOTS
        }
    }

    /// What one of a structure costs now.
    pub fn structure_cost(&self, number: u8) -> Vec<(u16, u32)> {
        let Some(structure) = registry::structure_number(number) else {
            return Vec::new();
        };
        let scaling = self
            .progress
            .scaling
            .get(usize::from(number))
            .copied()
            .unwrap_or(1.0);

        structure
            .cost
            .iter()
            .map(|&(item, base)| {
                let base = f64::from(base);
                let discounts: f64 = registry::item_number(item)
                    .map_or(&[][..], |item| item.cost_skills)
                    .iter()
                    .filter(|&&skill| self.character.has(skill))
                    .map(|_| (base * DISCOUNT / 100.0).round_ties_even())
                    .sum();
                let mut amount = ((base * scaling).round_ties_even() - discounts).max(0.0);

                if self.has_buff(buff::BUILDER) {
                    amount = (amount / 2.0).ceil();
                }

                (item, amount as u32)
            })
            .collect()
    }

    fn can_pay(&self, cost: &[(u16, u32)]) -> bool {
        cost.iter()
            .all(|&(item, count)| self.stock(registry::key(item)) >= count)
    }

    /// A single island has no water to bridge, so its menu has none.
    fn left_out(&self, number: u8) -> bool {
        number == BRIDGE && self.character.is_single_island()
    }

    /// The structures of the build menu, in its order.
    pub fn build_menu(&self) -> Vec<BuildOffer> {
        BUILD_MENU
            .iter()
            .flat_map(|tab| tab.iter())
            .filter(|&&number| !self.left_out(number))
            .filter_map(|&number| registry::structure_number(number))
            .map(|structure| {
                let cost = self.structure_cost(structure.number);

                BuildOffer {
                    structure,
                    locked: !self.progress.structures.contains(&structure.number),
                    affordable: self.can_pay(&cost),
                    cost: cost
                        .into_iter()
                        .map(|(item, count)| (registry::key(item), count))
                        .collect(),
                }
            })
            .collect()
    }

    fn bare_water(&self, at: IVec2) -> bool {
        self.map.tile_at(at).ground == 0 && !self.map.bridged(at)
    }

    /// Whether a structure of the menu finds room with its top left tile at
    /// `corner`.
    pub fn can_place(&self, number: u8, corner: IVec2) -> bool {
        let Some(structure) = registry::structure_number(number) else {
            return false;
        };
        let size = i32::from(structure.size);

        if self.map.tiles().is_empty()
            || corner.cmplt(IVec2::ZERO).any()
            || corner.cmpgt(IVec2::splat(MAP_TILES as i32 - size)).any()
        {
            return false;
        }

        let over_water = OVER_WATER.contains(&number);
        let ground = (0..size).all(|across| {
            (0..size).all(|down| {
                let at = corner + IVec2::new(across, down);

                if over_water {
                    self.bare_water(at)
                } else {
                    !self.bare_water(at)
                }
            })
        });
        let start = corner.as_vec2() * TILE;
        // The game's rectangle takes in the first pixels past the tiles.
        let area = Area {
            min: start,
            max: start + Vec2::splat(f32::from(structure.size) * TILE + 1.0),
        };
        let blocked = self.map.objects().iter().any(|object| {
            let solid = object.solid && object.kind != Kind::Plant;

            (solid || PEOPLE.contains(&object.name.as_str())) && object.area().overlaps(area)
        }) || self
            .enemies()
            .iter()
            .any(|enemy| enemy.area().overlaps(area))
            || number != BRIDGE
                && self
                    .players
                    .values()
                    .any(|player| self.body.at(player.position).overlaps(area));

        let on_rail = number != LOCOMOTIVE_NUMBER;

        ground && !blocked && on_rail
    }

    fn cooling(&self, id: PlayerId) -> bool {
        self.players
            .get(&id)
            .is_none_or(|player| player.swing.left > 0.0)
    }

    fn pause(&mut self, id: PlayerId) {
        if let Some(player) = self.players.get_mut(&id) {
            player.swing.left = PLACE_TICKS / TICKS_PER_SECOND;
        }
    }

    /// Builds a structure of the menu, paid from what the players have. `false` if
    /// it is locked, has no room, cannot be paid or the player is still busy.
    pub fn build(&mut self, id: PlayerId, number: u8, corner: IVec2) -> bool {
        let Some(structure) = registry::structure_number(number) else {
            return false;
        };

        if !BUILD_MENU.iter().any(|tab| tab.contains(&number))
            || self.left_out(number)
            || !self.progress.structures.contains(&number)
            || self.cooling(id)
            || !self.can_place(number, corner)
        {
            return false;
        }

        let cost = self.structure_cost(number);

        if !self.can_pay(&cost) {
            return false;
        }

        if number == BRIDGE {
            self.map.set_bridge(corner, true);
            self.changes.push(Change::Bridge(corner, true));
        } else {
            let at = corner.as_vec2() * TILE + Vec2::splat(f32::from(structure.size) * TILE * 0.5);

            if self.erect(structure, at, &cost).is_none() {
                return false;
            }
        }

        if number != BRIDGE && number != SPRINKLER_NUMBER {
            self.rescale(number, |scaling| (scaling * SCALING).max(1.0));
        }

        for &(item, count) in &cost {
            self.take(registry::key(item), count);
        }

        self.report_inventory();
        self.pause(id);

        if self.character.has(skill::BUILDING) && number != BRIDGE {
            let experience =
                self.rng.range(BUILD_EXPERIENCE.0, BUILD_EXPERIENCE.1) + self.vitals.level;

            self.gain_experience(experience as f32);
        }

        true
    }

    fn rescale(&mut self, number: u8, change: impl FnOnce(f64) -> f64) {
        let Some(scaling) = self.progress.scaling.get_mut(usize::from(number)) else {
            return;
        };
        let after = change(*scaling);

        if after != *scaling {
            *scaling = after;
            self.rescaled.insert(number);
            self.report_progress();
        }
    }

    /// The structures whose scaling was changed since the world was made.
    pub fn rescaled(&self) -> impl Iterator<Item = u8> {
        self.rescaled.iter().copied()
    }

    /// Stands a new structure on the map.
    fn erect(
        &mut self,
        structure: &'static Structure,
        at: Vec2,
        paid: &[(u16, u32)],
    ) -> Option<u32> {
        let number = structure.number;
        let dress = |object: &mut Object| object.structure = Some(number);
        let id = self.spawn_with(structure.object, at, 0, dress)?;

        if let Some(building) = self.buildings.get_mut(&id) {
            building.paid = paid.to_vec();
        }

        if structure.object != SPRINKLER {
            self.clear_plants(id);
        }

        Some(id)
    }

    /// Stands a structure that was carried as an item; it costs nothing back, and
    /// makes the next of its kind dearer like one of the menu.
    pub(crate) fn erect_item(&mut self, structure: &'static Structure, at: Vec2) -> bool {
        if self.erect(structure, at, &[]).is_none() {
            return false;
        }

        if structure.number != SPRINKLER_NUMBER {
            self.rescale(structure.number, |scaling| (scaling * SCALING).max(1.0));
        }

        true
    }

    /// Plants under a structure are gone, but mushrooms.
    fn clear_plants(&mut self, id: u32) {
        let Some(area) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == id)
            .map(Object::area)
        else {
            return;
        };
        let inner = Area {
            min: area.min + 2.0,
            max: area.max - 2.0,
        };
        let plants: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                object.kind == Kind::Plant
                    && object.name != MUSHROOM
                    && object.area().overlaps(inner)
            })
            .map(|object| object.id)
            .collect();

        for plant in plants {
            self.remove_object(plant);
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
        let building = Building {
            max_health: health,
            face: 1,
            ..Building::default()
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

        self.buildings.insert(id, building);
    }

    /// Puts down the item in hand where the player points, within their reach.
    pub(crate) fn place_held(&mut self, player: PlayerId, from: Vec2, aim: Vec2, item: &str) {
        let centre = from + self.middle;
        let Some(item) = registry::item_of(item) else {
            return;
        };

        if !self.outdoors(from) || centre.distance(aim) > REACH || self.map.tiles().is_empty() {
            return;
        }

        let at = cell(aim);
        let placed = if item.number == id::LANDFILL {
            self.fill_land(at)
        } else if let Some(kind) = item.tile {
            self.lay_floor(centre, aim, at, kind)
        } else if let Some(number) = item.structure {
            self.stand_structure(at, number)
        } else {
            false
        };

        if placed {
            self.use_up(item.key);
            self.report_inventory();
            self.tire_of(player, PLACE_ENERGY);
        }
    }

    /// Landfill turns a tile of water into ground.
    fn fill_land(&mut self, at: IVec2) -> bool {
        if at.cmplt(IVec2::ZERO).any()
            || at.cmpge(IVec2::splat(MAP_TILES as i32)).any()
            || !self.bare_water(at)
        {
            return false;
        }

        let before = self.map.tiles().to_vec();

        self.map.set_tile(
            at,
            crate::Tile {
                ground: 1,
                detail: 0,
            },
        );
        self.shape_ground(None);
        self.report_tiles(&before);

        true
    }

    fn lay_floor(&mut self, centre: Vec2, aim: Vec2, at: IVec2, kind: u8) -> bool {
        let spot = self.map.objects().iter().any(|object| {
            cell(object.position) == at || object.solid && pointed(object.area(), centre, aim)
        });

        if self.bare_water(at) || self.map.floored(at) || self.map.bridged(at) || spot {
            return false;
        }

        self.map.set_floor(at, Some(kind));
        self.changes.push(Change::Floor(at, Some(kind)));

        true
    }

    fn stand_structure(&mut self, corner: IVec2, number: u8) -> bool {
        let Some(structure) = registry::structure_number(number) else {
            return false;
        };
        let size = i32::from(structure.size);
        let at = corner.as_vec2() * TILE + Vec2::splat(f32::from(structure.size) * TILE * 0.5);

        if self.bare_water(cell(at)) || self.map.bridged(cell(at)) || !self.unoccupied(corner, size)
        {
            return false;
        }

        let half = Vec2::splat(f32::from(structure.size) * TILE * 0.5);
        let area = Area {
            min: at - half,
            max: at + half,
        };
        let entity = self
            .enemies()
            .iter()
            .any(|enemy| enemy.area().overlaps(area))
            || self
                .map
                .objects()
                .iter()
                .any(|object| is_creature(&object.name) && object.area().overlaps(area));

        if entity {
            return false;
        }

        if self.erect(structure, at, &[]).is_none() {
            return false;
        }

        true
    }

    /// A pickaxe blow at ground that nothing stands on: takes up a floor, or
    /// strikes a bridge. Says whether it hit either, and whether that tired.
    pub(crate) fn pry(&mut self, centre: Vec2, aim: Vec2) -> Option<bool> {
        let at = cell(aim);

        if centre.distance(aim) > REACH || !self.outdoors(centre) {
            return None;
        }

        if self.map.bridged(at) {
            return Some(true);
        }

        let kind = self.map.floor_at(at)?;

        self.map.set_floor(at, None);
        self.changes.push(Change::Floor(at, None));

        if let Some(item) = registry::items()
            .iter()
            .find(|item| item.tile == Some(kind))
        {
            let position = (at.as_vec2() + 0.5) * TILE;

            self.drop_item(item.key.to_owned(), 1, position);
        }

        Some(false)
    }

    /// Where scaling stands for the structures of a save, as the original works it
    /// out after loading: by how many of each stand.
    pub fn recount_scaling(&mut self) {
        /// Bridges and sprinklers never get dearer.
        const FLAT: [u8; 2] = [BRIDGE, SPRINKLER_NUMBER];

        let mut counts: BTreeMap<&str, i32> = BTreeMap::new();

        for object in self.map.objects() {
            *counts.entry(object.name.as_str()).or_default() += 1;
        }

        for structure in &registry::structures()[1..] {
            let count = counts.get(structure.object).copied().unwrap_or(0);
            let scaling = if FLAT.contains(&structure.number) {
                1.0
            } else {
                SCALING.powi(count)
            };

            if let Some(entry) = self.progress.scaling.get_mut(usize::from(structure.number)) {
                *entry = scaling;
            }
        }
    }

    /// Redraws the edges of all ground; the new land from `origin` on is also
    /// decorated.
    pub(crate) fn shape_ground(&mut self, decorate: Option<IVec2>) {
        for column in 0..MAP_TILES as i32 {
            for row in 0..MAP_TILES as i32 {
                let at = IVec2::new(column, row);
                let tile = self.map.tile_at(at);

                if tile.ground == 0 || self.map.bridged(at) {
                    continue;
                }

                let biome = biome_of_tile(at);
                let ground = shape(|across, down| {
                    let other = at + IVec2::new(across, down);

                    within_map(other)
                        && biome_of_tile(other) == biome
                        && self.map.tile_at(other).ground != 0
                });
                let mut detail = tile.detail;

                // The first row and column past the land are decorated too.
                if let Some(origin) = decorate
                    && at.cmpge(origin).all()
                    && at.cmple(origin + LAND_TILES as i32).all()
                    && self.rng.percent(DETAIL_PERCENT)
                {
                    detail = self.rng.range(0, DETAILS) as u8;
                }

                self.map.set_tile(at, Tile { ground, detail });
            }
        }
    }

    /// Tells mirrors which tiles differ from `before`.
    pub(crate) fn report_tiles(&mut self, before: &[Tile]) {
        let changed: Vec<(u16, Tile)> = (0..)
            .zip(self.map.tiles().iter().zip(before))
            .filter(|(_, (now, before))| now != before)
            .map(|(index, (&now, _))| (index, now))
            .collect();

        if !changed.is_empty() {
            self.changes.push(Change::Tiles(changed));
        }
    }

    /// Whether the `size` tiles a side from `corner` on hold no solid object, plant
    /// or bridge.
    pub(crate) fn unoccupied(&self, corner: IVec2, size: i32) -> bool {
        (0..size).all(|across| {
            (0..size).all(|down| {
                let at = corner + IVec2::new(across, down);

                within_map(at) && !self.tile_taken(at)
            })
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
}
