//! Putting up structures, floors and bridges, and taking them down and mending
//! them. Costs, places and odds are those of Forager 4.1.9.

use std::collections::BTreeMap;

use glam::{IVec2, Vec2};

use crate::Sfx;
use crate::craft::{Job, Station};
use crate::creation::{ANIMALS, CRITTERS, PEOPLE};
use crate::gather::{COIN, Change, REACH, pointed};
use crate::map::{Area, Kind, MAP_TILES, Object, TILE, cell};
use crate::registry::{self, Item, ItemType, Structure, id};
use crate::stats::skill;
use crate::vitals::buff;
use crate::{PlayerId, TICKS_PER_SECOND, World};

pub(crate) const VAULT: &str = "objVault";

mod wear;

const BANK: &str = "objBank";
const MARKET: &str = "objMarket";
const FISH_TRAP: &str = "objFishTrap";
const SIGNPOST: &str = "objSignpost";
const GATE: &str = "objGate";
const SPIKES: &str = "objSpikes";
const QUARRY: &str = "objQuarry";
const DUMMY: &str = "objDummy";
const LOCOMOTIVE: &str = "objLocomotive";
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
const BUILD_EXPERIENCE: (u32, u32) = (5, 15);
const PLACE_ENERGY: f32 = 0.35;
const VAULT_SLOTS: usize = 6;
const ARCHITECT_SLOTS: usize = 3;
/// Pieces a market offers, and the more the supply skill adds.
const MARKET_SLOTS: usize = 3;
/// A price is the item's value times a number from this range.
const MARKUP: (f32, f32) = (1.8, 3.0);
const BARGAIN: f64 = 15.0;
/// What a market's stock is worth at least, which sets how many there are.
const STOCK_WORTH: f64 = 300.0;
/// Items no market sells, on every island and in a single island game.
const UNSOLD: [u16; 22] = [
    111, 5, 29, 43, 215, 214, 216, 217, 219, 211, 192, 213, 185, 184, 239, 242, 241, 313, 314, 315,
    316, 317,
];
const UNSOLD_ON_LANDS: [u16; 11] = [46, 47, 48, 49, 78, 50, 51, 79, 80, 81, 52];
/// Seconds until a fish trap's first fish, and what the fishing skill takes off in
/// ticks.
const FISH_SECONDS: (f32, f32) = (90.0, 150.0);
const FISHING_TICKS: f32 = 45.0;
/// Health a bridge has, and the share of it that comes back per tick once left
/// alone for five seconds.
const BRIDGE_HEALTH: f32 = 3.0;
const BRIDGE_MEND: f32 = BRIDGE_HEALTH / 100.0;
const LET_ALONE: u16 = 5 * TICKS_PER_SECOND as u16;
/// The share of its health a repair hammer gives back with a blow, and autorepair
/// per tick.
const HAMMER_SHARE: f32 = 0.15;
const AUTOREPAIR_SHARE: f32 = 0.001;
const REPAIR_RADIUS: f32 = 128.0;
const REPAIR_KIT: &str = "Forager.repairkit";
/// Floors by the number of their list in a save; rails do not speed walking up.
pub const FLOOR_KINDS: u8 = 13;
pub const RAILROAD: u8 = 1;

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
    /// Ticks until a fish trap's next catch.
    pub fish: u32,
    /// What a market offers: item number, count and price.
    pub stock: Vec<(u16, u32, u32)>,
    /// Ticks since it was last struck below which it does not mend.
    pub harmed: u16,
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

impl World {
    pub fn set_building(&mut self, id: u32, building: Building) {
        self.buildings.insert(id, building);
    }

    pub fn building(&self, id: u32) -> Option<&Building> {
        self.buildings.get(&id)
    }

    pub(crate) fn write_sign(&mut self, id: u32, message: String) {
        if let Some(building) = self.buildings.get_mut(&id) {
            building.message = message;
        }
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

        let on_rail = number != LOCOMOTIVE_NUMBER || self.map.floor_at(corner) == Some(RAILROAD);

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
        self.sound(Sfx::Built);

        if number != BRIDGE {
            self.feat_built();
        }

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
        let Some(id) = self.erect(structure, at, &[]) else {
            return false;
        };

        if structure.object == SIGNPOST
            && let Some(building) = self.buildings.get_mut(&id)
        {
            building.placed = true;
        }

        self.feat_built();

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
            SIGNPOST => return 10.0,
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
        let mut building = Building {
            max_health: health,
            face: 1,
            ..Building::default()
        };

        if name == FISH_TRAP {
            let seconds = self.rng.between(FISH_SECONDS.0, FISH_SECONDS.1);
            let mut ticks = seconds * TICKS_PER_SECOND;

            if self.character.has(skill::FISHING) {
                ticks -= FISHING_TICKS;
            }

            building.fish = ticks as u32;
        }

        if name == MARKET {
            building.stock = self.market_stock();
        }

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

        let stock = (name == MARKET).then(|| building.stock.clone());

        self.buildings.insert(id, building);

        if let Some(stock) = stock {
            self.changes.push(Change::Stock(id, stock));
        }

        if name == QUARRY {
            self.maintain(id, |upkeep| upkeep.work = crate::machines::QUARRY_START);
        }

        self.raise_fence(id);

        if let Some(at) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == id)
            .map(|object| object.position)
        {
            self.placed(&name, at);
        }
    }

    pub(crate) fn market_stock(&mut self) -> Vec<(u16, u32, u32)> {
        let single = self.character.is_single_island();
        let mut sold: Vec<&Item> = registry::items()
            .iter()
            .filter(|item| {
                item.kind != ItemType::Gear
                    && !UNSOLD.contains(&item.number)
                    && if single {
                        item.number != id::LANDFILL
                    } else {
                        !UNSOLD_ON_LANDS.contains(&item.number)
                    }
            })
            .collect();
        let slots = if self.character.has(skill::SUPPLY) {
            MARKET_SLOTS * 2
        } else {
            MARKET_SLOTS
        };

        (0..slots)
            .filter_map(|_| {
                if sold.is_empty() {
                    return None;
                }

                let place = self.rng.range(0, sold.len() as u32 - 1) as usize;
                let item = sold.swap_remove(place);
                let mut price =
                    f64::from(item.value) * f64::from(self.rng.between(MARKUP.0, MARKUP.1));

                if self.character.has(skill::BARGAIN) {
                    price -= price * BARGAIN / 100.0;
                }

                let price = price.ceil().max(1.0);
                let count = (STOCK_WORTH / price).ceil();

                Some((item.number, count as u32, price as u32))
            })
            .collect()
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
            self.stand_structure(from, at, number)
        } else {
            false
        };

        if placed {
            self.sound(Sfx::Plant);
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
        self.feat_waterproof();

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

    fn stand_structure(&mut self, from: Vec2, corner: IVec2, number: u8) -> bool {
        let Some(structure) = registry::structure_number(number) else {
            return false;
        };
        let size = i32::from(structure.size);
        let at = corner.as_vec2() * TILE + Vec2::splat(f32::from(structure.size) * TILE * 0.5);

        if self.bare_water(cell(at))
            || self.map.bridged(cell(at))
            || !self.unoccupied(corner, size)
            || number == LOCOMOTIVE_NUMBER && self.map.floor_at(corner) != Some(RAILROAD)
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

        let Some(id) = self.erect(structure, at, &[]) else {
            return false;
        };

        if structure.object == GATE
            && from.x > at.x
            && let Some(building) = self.buildings.get_mut(&id)
        {
            building.face = -1;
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
            self.strike_bridge(at);

            return Some(true);
        }

        let kind = self.map.floor_at(at)?;

        self.sound(Sfx::LiftFloor);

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

    fn strike_bridge(&mut self, at: IVec2) {
        let centre = (at.as_vec2() + 0.5) * TILE;
        let half = Vec2::splat(TILE * 0.5);
        let tile = Area {
            min: centre - half,
            max: centre + half,
        };

        // Nobody standing on it can break it.
        if self
            .players
            .values()
            .any(|player| tile.overlaps(self.body.at(player.position)))
        {
            return;
        }

        if self.leniency.bridges {
            return;
        }

        self.sound(Sfx::HitWood);

        let (health, harmed) = self
            .bridge_harm
            .entry(at.into())
            .or_insert((BRIDGE_HEALTH, 0));

        *health -= 1.0;
        *harmed = LET_ALONE;

        if *health <= 0.0 {
            self.break_bridge(at);
        }
    }

    /// Removes a bridge, which leaves what it costs.
    pub(crate) fn break_bridge(&mut self, at: IVec2) {
        self.map.set_bridge(at, false);
        self.bridge_harm.remove(&at.into());
        self.changes.push(Change::Bridge(at, false));
        self.sound(Sfx::BridgeDown);

        let position = (at.as_vec2() + 0.5) * TILE;

        for (item, count) in self.structure_cost(BRIDGE) {
            self.drop_item(registry::key(item).to_owned(), count, position);
        }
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
}
