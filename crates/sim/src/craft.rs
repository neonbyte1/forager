//! Crafting stations and the vaults they may take from.
//!
//! What a station offers and takes comes from the registry; how work, fuel and
//! yields go is that of Forager 4.1.9.

use glam::vec2;

use crate::Sfx;
use crate::gather::{COIN, Change};
use crate::registry::{self, Item, ItemType, Structure, Subtype, id};
use crate::stats::skill;
use crate::vitals::buff;
use crate::{Object, PlayerId, TICKS_PER_SECOND, TILE, Vec2, World};

/// How the save spells "no item".
pub const NOTHING: &str = ".";
/// Ticks between two rounds of work.
pub(crate) const WORK_PERIOD: u32 = 20;
/// The swing's cooldown a new order starts.
const ORDER_TICKS: f32 = 15.0;
/// What a speed skill adds to a station's work per tick.
const SKILL_SPEED: f32 = 0.25;
const PLANT_SPEED: f32 = 3.0;
const MOST_PLANTS: u32 = 4;
/// What a boosted station adds to its work per tick, and a droid.
const BOOSTED_WORK: f32 = 8.0;
const DROID_WORK: f32 = 1.0;
const CHARGED_WORK: f32 = 4.0;
/// Ticks a structure stays charged after the beam leaves it.
const CHARGE_TICKS: u8 = 5;
const POWER_PLANT: &str = "objPowerPlant";
/// How far a power plant reaches, and with the logistics skill.
const PLANT_RADIUS: f32 = 144.0;
const LOGISTICS_RANGE: f32 = 2.0;
/// Ticks one fuel cell runs a machine.
const CELL_TICKS: i32 = 3 * 60 * TICKS_PER_SECOND as i32;
const OUT_OF_FUEL: i32 = -1;
const BANK_SPEED: f32 = 0.5;
/// Where a bank beside another is looked for.
const BANK_NEIGHBOURS: [Vec2; 4] = [
    vec2(24.0, 0.0),
    vec2(-24.0, 0.0),
    vec2(0.0, 24.0),
    vec2(0.0, -24.0),
];
/// Where a stack too large to scatter lands, from the station.
const OUTPUT: Vec2 = vec2(0.0, TILE);
/// Coins one order gives, and what the minting skill adds.
const COINS: u32 = 8;
const MINTED: u32 = 4;
const EXTRA_SEEDS: u32 = 3;
const DOUBLE_PERCENT: u32 = 10;
/// Droids cost this many of each part, plus the square of how many there are.
const DROID_PARTS: u32 = 2;

/// A structure whose menu makes things.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Station(&'static Structure);

impl Station {
    pub fn of(object: &str) -> Option<Self> {
        registry::structure_of_object(object)
            .filter(|structure| structure.crafter)
            .map(Self)
    }

    pub const fn structure(self) -> &'static Structure {
        self.0
    }
}

/// A line of a station's menu.
#[derive(Clone, Copy, Debug)]
pub struct Offer {
    pub item: &'static Item,
    pub locked: bool,
}

/// What a station is doing.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    /// What the next finished craft gives, or [`NOTHING`].
    pub item: String,
    /// What was ordered; transmutation gives something else.
    pub last: String,
    /// Crafts still to be finished.
    pub remaining: u32,
    /// Work done on the current one.
    pub progress: f32,
    /// Starts over for as long as the ingredients last.
    pub infinite: bool,
}

impl Default for Job {
    fn default() -> Self {
        Self {
            item: NOTHING.to_owned(),
            last: NOTHING.to_owned(),
            remaining: 0,
            progress: 0.0,
            infinite: false,
        }
    }
}

impl Job {
    /// What the recipe and its time are those of.
    pub fn ordered(&self) -> Option<&'static Item> {
        let key = if self.last == NOTHING {
            &self.item
        } else {
            &self.last
        };

        registry::item_of(key)
    }

    /// Work the current craft takes, if it is something known.
    pub fn units(&self) -> Option<f32> {
        self.ordered().map(|item| item.craft_ticks as f32)
    }
}

/// The slots of a vault; an empty one holds nothing.
pub type Storage = Vec<Option<(String, u32)>>;

/// A finished craft waiting to be laid on the ground.
struct Made {
    item: &'static Item,
    position: Vec2,
    nuclear: bool,
}

impl World {
    /// The menu of a station. A piece of gear stands for the next tier; one that is
    /// at its best or already on its way has no line.
    pub fn offers(&self, station: Station) -> Vec<Offer> {
        let structure = station.structure();
        let mut items: Vec<u16> = structure.items.to_vec();

        for category in structure
            .gear_categories
            .iter()
            .filter_map(|&number| registry::category_number(number))
        {
            let Some(first) = category.items.first() else {
                continue;
            };
            let Some(place) = items.iter().position(|item| item == first) else {
                continue;
            };
            let next = self
                .next_gear(category)
                .filter(|next| !self.being_crafted(next.key));

            match next {
                Some(next) => items[place] = next.number,
                None => {
                    items.remove(place);
                }
            }
        }

        items
            .into_iter()
            .filter_map(registry::item_number)
            .map(|item| Offer {
                item,
                locked: self.character.locked.contains(&item.number),
            })
            .collect()
    }

    /// Whether some station is making it or it lies on the ground.
    fn being_crafted(&self, key: &str) -> bool {
        self.map
            .objects()
            .iter()
            .any(|object| object.job.as_ref().is_some_and(|job| job.item == key))
            || self.drops.iter().any(|drop| drop.item == key)
    }

    /// What one craft asks for. Each droid makes the next one dearer.
    pub fn cost(&self, item: &Item) -> impl Iterator<Item = (&'static str, u32)> + use<> {
        let droid = (item.number == id::DROID).then(|| {
            let owned = self.owned_droids();

            owned.saturating_mul(owned).saturating_add(DROID_PARTS)
        });

        item.recipe
            .iter()
            .map(move |&(ingredient, each)| (registry::key(ingredient), droid.unwrap_or(each)))
    }

    /// How many crafts the stock pays for.
    pub fn max_craftable(&self, item: &Item) -> u32 {
        self.cost(item)
            .map(|(ingredient, each)| self.stock(ingredient) / each.max(1))
            .min()
            .unwrap_or(0)
    }

    /// The station a player stands by, if the object is one.
    fn station_in_reach(&self, player: PlayerId, station: u32) -> Option<(Station, &Object)> {
        let object = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == station)?;
        let kind = Station::of(&object.name)?;

        self.within_reach(player, object).then_some((kind, object))
    }

    /// Orders an item at a station, `amount` times or for ever with `None`. What the
    /// station was doing is cancelled first, whatever comes of the new order. `true`
    /// if the new one started.
    pub fn order(
        &mut self,
        player: PlayerId,
        station: u32,
        item: &str,
        amount: Option<u32>,
    ) -> bool {
        let Some((kind, _)) = self.station_in_reach(player, station) else {
            return false;
        };
        let Some(offer) = self
            .offers(kind)
            .into_iter()
            .find(|offer| offer.item.key == item && !offer.locked)
        else {
            return false;
        };
        let item = offer.item;
        // Gear is made one at a time.
        let amount = if item.kind == ItemType::Gear {
            Some(1)
        } else {
            amount
        };

        if amount == Some(0) {
            return false;
        }

        self.cancel_job(station);

        let most = self.max_craftable(item);

        if most == 0 {
            return false;
        }

        self.unpin_item(item.number);

        let remaining = amount.map_or(1, |amount| amount.min(most));
        let cost: Vec<(&str, u32)> = self.cost(item).collect();

        for (ingredient, each) in cost {
            self.take(ingredient, each * remaining);
        }

        let Some(job) = self
            .map
            .object_by_id(station)
            .and_then(|object| object.job.as_mut())
        else {
            return false;
        };

        *job = Job {
            item: item.key.to_owned(),
            last: item.key.to_owned(),
            remaining,
            progress: 0.0,
            infinite: amount.is_none(),
        };

        let change = Change::Station(station, job.clone());

        self.changes.push(change);
        self.changes.push(Change::Inventory(self.inventory.clone()));
        self.sound(Sfx::CraftAccept);

        if let Some(player) = self.players.get_mut(&player) {
            player.swing.left = ORDER_TICKS / TICKS_PER_SECOND;
        }

        true
    }

    /// Stops what a station in reach is doing and drops the ingredients of what was
    /// not finished.
    pub fn cancel(&mut self, player: PlayerId, station: u32) -> bool {
        if self.station_in_reach(player, station).is_none() {
            return false;
        }

        self.cancel_job(station)
    }

    fn cancel_job(&mut self, station: u32) -> bool {
        let Some(object) = self.map.object_by_id(station) else {
            return false;
        };
        let position = object.position;
        let Some(job) = object.job.as_mut().filter(|job| job.item != NOTHING) else {
            return false;
        };
        let ordered = job.ordered();
        let remaining = job.remaining;

        *job = Job {
            last: job.last.clone(),
            ..Job::default()
        };

        let change = Change::Station(station, job.clone());

        self.changes.push(change);

        if let Some(item) = ordered.filter(|_| remaining > 0) {
            let cost: Vec<(&str, u32)> = self.cost(item).collect();

            for (ingredient, each) in cost {
                self.drop_item(
                    ingredient.to_owned(),
                    each.saturating_mul(remaining),
                    position,
                );
            }
        }

        true
    }

    /// One round of work of every station, once in [`WORK_PERIOD`] ticks.
    pub(crate) fn work_stations(&mut self) {
        let stations: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.job.is_some() && Station::of(&object.name).is_some())
            .map(|object| object.id)
            .collect();
        let mut finished = Vec::new();

        for station in stations {
            self.work_station(station, &mut finished);
        }

        for made in finished {
            self.deliver(&made);
        }
    }

    fn work_station(&mut self, station: u32, finished: &mut Vec<Made>) {
        let Some(boosted) = self.spend_boost(station) else {
            return;
        };

        self.restart(station);
        self.fuel(station);

        let Some(object) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == station)
        else {
            return;
        };

        if object.upkeep.nuclear && object.upkeep.fuel_timer <= 0 {
            return;
        }

        let Some(job) = object.job.as_ref().filter(|job| job.remaining > 0) else {
            return;
        };
        let Some(ordered) = job.ordered() else {
            return;
        };
        let work = self.craft_speed(object, boosted) * WORK_PERIOD as f32;
        let transmutes = ordered.number == id::TRANSMUTATION && job.progress <= 0.0;
        let gem = transmutes.then(|| self.rng.pick(&id::GEMS)).flatten();
        let Some(object) = self.map.object_by_id(station) else {
            return;
        };
        let position = object.position;
        let nuclear = object.upkeep.nuclear;
        let sfx = crate::sound::made_at(&object.name, nuclear);
        let Some(job) = &mut object.job else {
            return;
        };

        if let Some(gem) = gem {
            registry::key(gem).clone_into(&mut job.item);
        }

        job.progress += work;

        let done = job.progress >= ordered.craft_ticks as f32;

        if done && let Some(item) = registry::item_of(&job.item) {
            finished.push(Made {
                item,
                position,
                nuclear,
            });
            self.finish(station, ordered, work);

            if let Some(sfx) = sfx {
                self.sound(sfx);
            }
        }

        if let Some(job) = self
            .map
            .object_by_id(station)
            .and_then(|object| object.job.as_ref())
        {
            let change = Change::Station(station, job.clone());

            self.changes.push(change);
        }
    }

    /// Takes a round off a boost and says whether there was one; `None` if the
    /// station is gone.
    pub(crate) fn spend_boost(&mut self, station: u32) -> Option<bool> {
        let object = self.map.object_by_id(station)?;

        if object.upkeep.boost == 0 {
            return Some(false);
        }

        self.maintain(station, |upkeep| {
            upkeep.boost = upkeep.boost.saturating_sub(WORK_PERIOD);
        });

        Some(true)
    }

    /// Pays for the next craft of an endless order that ran out of ingredients.
    fn restart(&mut self, station: u32) {
        let Some(job) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == station)
            .and_then(|object| object.job.as_ref())
        else {
            return;
        };

        if !job.infinite || job.remaining > 0 || job.item == NOTHING {
            return;
        }

        let Some(item) = job.ordered() else {
            return;
        };

        if self.pay_once(item)
            && let Some(job) = self
                .map
                .object_by_id(station)
                .and_then(|object| object.job.as_mut())
        {
            job.remaining = 1;

            let change = Change::Station(station, job.clone());

            self.changes.push(change);
        }
    }

    /// Takes the ingredients of one craft, if there are that many.
    fn pay_once(&mut self, item: &Item) -> bool {
        if self.max_craftable(item) == 0 {
            return false;
        }

        let cost: Vec<(&str, u32)> = self.cost(item).collect();

        for (ingredient, each) in cost {
            self.take(ingredient, each);
        }

        self.changes.push(Change::Inventory(self.inventory.clone()));

        true
    }

    /// Burns the fuel of a nuclear machine that has something to do, and feeds it
    /// from its own cells, else from a power plant near by.
    pub(crate) fn fuel(&mut self, station: u32) {
        let Some(object) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == station)
        else {
            return;
        };

        if !object.upkeep.nuclear {
            return;
        }

        let busy = object
            .job
            .as_ref()
            .is_some_and(|job| job.item != NOTHING && job.remaining > 0);
        let object_timer = object.upkeep.fuel_timer;
        let mut timer = object_timer;

        if timer > 0 && busy {
            timer -= WORK_PERIOD as i32;
        }

        let mut supplier = None;

        if timer <= 0 {
            let radius = self.plant_radius();

            supplier = Some(object)
                .filter(|object| object.upkeep.fuel_cells > 0)
                .or_else(|| {
                    self.map.objects().iter().find(|plant| {
                        plant.name == POWER_PLANT
                            && plant.upkeep.fuel_cells > 0
                            && object.area().distance(plant.position) <= radius
                    })
                })
                .map(|supplier| supplier.id);

            if supplier.is_some() {
                timer = CELL_TICKS;
            } else {
                timer = OUT_OF_FUEL;
            }
        }

        let was_off = object_timer == OUT_OF_FUEL;

        if supplier.is_some() && was_off {
            self.sound(Sfx::PowerUp);
        } else if timer == OUT_OF_FUEL && !was_off {
            self.sound(Sfx::PowerDown);
        }

        if let Some(supplier) = supplier {
            self.maintain(supplier, |upkeep| upkeep.fuel_cells -= 1);
        }

        self.maintain(station, |upkeep| upkeep.fuel_timer = timer);
    }

    fn plant_radius(&self) -> f32 {
        if self.character.has(skill::LOGISTICS) {
            PLANT_RADIUS * LOGISTICS_RANGE
        } else {
            PLANT_RADIUS
        }
    }

    /// Work a station does per tick.
    pub(crate) fn craft_speed(&self, object: &Object, boosted: bool) -> f32 {
        let has = |skill| self.character.has(skill);
        let mut speed = 1.0;

        if object.name == "objSewingStation" && has(skill::SEWING) {
            speed += SKILL_SPEED;
        }

        if ["objForge", "objFurnace"].contains(&object.name.as_str()) && has(skill::SMELTING) {
            speed += SKILL_SPEED;
        }

        if object.name == crate::economy::BANK
            && has(skill::BANKING)
            && self.map.objects().iter().any(|other| {
                other.name == object.name
                    && other.id != object.id
                    && BANK_NEIGHBOURS
                        .iter()
                        .any(|&away| other.area().contains(object.position + away))
            })
        {
            speed += BANK_SPEED;
        }

        let radius = self.plant_radius();
        let plants = self
            .map
            .objects()
            .iter()
            .filter(|plant| {
                plant.name == POWER_PLANT
                    && plant.id != object.id
                    && object.area().distance(plant.position) <= radius
            })
            .take(MOST_PLANTS as usize)
            .count();

        speed += plants as f32 * PLANT_SPEED;

        if let Some(number) = object.structure {
            for (skill, covered) in [
                (skill::ENGINEERING, matches!(number, 0..=9 | 41 | 42 | 44)),
                (skill::PROWESS, matches!(number, 11..=18 | 30)),
                (skill::CONJURATION, matches!(number, 26..=29 | 45)),
            ] {
                if covered && has(skill) {
                    speed += SKILL_SPEED;
                }
            }
        }

        if boosted {
            speed += BOOSTED_WORK;
        }

        if self.is_charged(object.id) {
            speed += CHARGED_WORK;
        }

        if object.upkeep.droid.is_some() {
            speed += DROID_WORK;
        }

        speed
    }

    /// Notes a thunder rod shining on a structure.
    pub(crate) fn electrify(&mut self, id: u32) {
        self.charged.insert(id, CHARGE_TICKS);
    }

    pub(crate) fn is_charged(&self, id: u32) -> bool {
        self.charged.contains_key(&id)
    }

    /// Ends the craft under way and starts the next, if one is due.
    fn finish(&mut self, station: u32, ordered: &'static Item, work: f32) {
        let infinite = self
            .map
            .object_by_id(station)
            .and_then(|object| object.job.as_mut())
            .is_some_and(|job| {
                job.progress = 0.0;
                job.remaining = job.remaining.saturating_sub(1);

                job.remaining == 0 && job.infinite
            });
        let restarted = infinite && self.pay_once(ordered);
        let Some(job) = self
            .map
            .object_by_id(station)
            .and_then(|object| object.job.as_mut())
        else {
            return;
        };

        if restarted {
            job.remaining = 1;
        } else if job.remaining == 0 && !job.infinite {
            NOTHING.clone_into(&mut job.item);

            return;
        }

        // A transmutation that goes on gets a round's start and another gem.
        if ordered.number == id::TRANSMUTATION {
            job.progress = work;

            if let Some(gem) = self.rng.pick(&id::GEMS) {
                registry::key(gem).clone_into(&mut job.item);
            }
        }
    }

    /// Lays what a finished craft gives on the ground.
    fn deliver(&mut self, made: &Made) {
        let item = made.item;
        let mut count = if item.number == id::COIN {
            COINS
                + if self.character.has(skill::MINTING) {
                    MINTED
                } else {
                    0
                }
        } else {
            1
        };

        if item.subtype == Subtype::Seed {
            count += EXTRA_SEEDS;
        }

        if item.kind != ItemType::Gear
            && self.character.has(skill::DOUBLE_CRAFT)
            && self.rng.percent(DOUBLE_PERCENT)
        {
            count *= 2;
        }

        if made.nuclear {
            count *= 2;
        }

        if item.kind == ItemType::Gear {
            count = 1;
        }

        if self.has_buff(buff::CRAFTING) && item.value > 0 {
            self.gain_experience((item.value as f32 * 0.5).ceil());
        }

        // The flower press has second recipes for two things.
        let output = match item.number {
            id::COAL_ALTERNATIVE => registry::key(id::COAL),
            id::STEEL_ALTERNATIVE => registry::key(id::STEEL),
            _ => item.key,
        };

        self.feat_crafted(item.number, made.position);

        let collect = self.character.has(skill::AUTOMATION);
        let stack_at = made.position + OUTPUT;

        self.scatter(output, count, made.position, Some(stack_at), collect);
    }

    /// Takes from the inventory first, then from vaults. Coins are the players' own.
    pub(crate) fn take(&mut self, item: &str, mut needed: u32) {
        if item == COIN {
            self.inventory.coins -= f64::from(needed);

            return;
        }

        crate::take_from(&mut self.inventory.slots, item, &mut needed);

        for object in self.map.objects_mut() {
            if needed == 0 {
                break;
            }

            if crate::take_from(&mut object.storage, item, &mut needed) {
                self.changes
                    .push(Change::Storage(object.id, object.storage.clone()));
            }
        }
    }
}
