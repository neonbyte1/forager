//! What a guest and the server say to each other, and how it is encoded.
//!
//! Everything received is from another machine and is checked before it is used.

pub use crate::fight::FightData;

use forager_sim::{
    Area, BUFFS, Change, Character, Clock, Dirt, Droid, Drop, Inventory, Job, MAP_TILES, Map,
    Object, PROGRESS, ROOM_OBJECTS, Riddle, Storage, TILE, Tile, Toolbar, Upkeep, Vec2, Vitals,
    World, vec2,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

mod fight;

/// Raised whenever a message changes. Stays the first field of [`ClientMessage::Hello`],
/// so that any two versions can tell that they differ.
pub const VERSION: u16 = 6;
/// Far above any vault in the game.
const MAX_VAULT: usize = 64;
/// Far above the size of the skill grid.
const MAX_SKILLS: usize = 256;
/// Far above the number of gear categories.
const MAX_GEAR: usize = 128;
/// Far above the number of items in the game.
const MAX_ITEMS: usize = 1024;
/// Far above any inventory in the game.
const MAX_SLOTS: usize = 256;
/// Far above what anybody can afford to build.
const MAX_DROIDS: usize = 1024;
/// The fingerprint of a player's `data.win`.
pub type GameId = [u8; 32];

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum ClientMessage {
    Hello {
        version: u16,
        game: GameId,
    },
    /// The direction held and where the pickaxe is swung, until the next one.
    Input {
        x: f32,
        y: f32,
        swing: Option<(f32, f32)>,
        /// Where the mouse points, if the player has one.
        pointer: Option<(f32, f32)>,
    },
    /// Roll out of the way, toward what a controller's stick points at.
    Roll {
        toward: Option<(f32, f32)>,
    },
    /// Take what is at this place of the hotbar in hand.
    Select {
        slot: u8,
    },
    /// Put an item into a socket or statue.
    Offer {
        object: u32,
        item: String,
    },
    /// Go through the door or press this object.
    Use {
        object: u32,
    },
    /// Craft `amount` of an item at `station`, without end if there is none.
    Order {
        station: u32,
        item: String,
        amount: Option<u32>,
    },
    /// Stop what a station is doing.
    Cancel {
        station: u32,
    },
    /// Put a droid into this structure, or take it out.
    ToggleDroid {
        structure: u32,
    },
    /// Take one of the two boons a shrine offers.
    ChooseBoon {
        shrine: u32,
        boon: u8,
    },
    /// Something done in a menu.
    Menu(MenuAction),
}

/// What a player's menus ask of the world, besides what has messages of its own.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum MenuAction {
    /// Throw away everything carried of an item.
    Discard(String),
    /// Let an item take a place of the hotbar, or not any more.
    Flag(String, bool),
    /// Exchange two places of the inventory.
    Swap(u8, u8),
    Sort,
    /// Eat, drink or read one of a carried item.
    Use(String),
    /// Keep the hotbar as it is, or not any more.
    LockToolbar(bool),
    /// Give a gear category a place of the hotbar, or take it away.
    ToggleGear(String),
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum ServerMessage {
    Welcome {
        you: u32,
        world: WorldData,
    },
    Refused(Refusal),
    /// Every player in the world, and what changes all the time.
    State {
        players: Vec<PlayerState>,
        vitals: VitalsData,
        droids: DroidsData,
        clock: ClockData,
        fight: FightData,
    },
    /// What happened to the world, in order.
    Changes(Vec<WireChange>),
}

/// A [`Change`] on the wire.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum WireChange {
    Switched(u32, u8),
    Struck(u32),
    Removed(u32),
    Dropped(DropData),
    Taken(u32),
    Stacked(u32, u32),
    Inventory(InventoryData),
    Station(u32, JobData),
    Storage(u32, Storage),
    Dug(DirtData),
    Equipped(String, String),
    Spawned(SpawnData),
    Upkeep(u32, UpkeepData),
    Riddle(u32, RiddleData),
    Moved(u32, f32, f32),
    Solved(f32, f32),
    Reset(u32),
    Flagged(String, bool),
    Bar(Vec<String>, Option<Vec<String>>),
}

/// The shared character on the wire.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct VitalsData {
    hp: u8,
    max_hp: u8,
    energy: f32,
    max_energy: f32,
    energy_gain: f32,
    buffs: [u16; BUFFS],
    experience: f32,
    next_level: f32,
    level: u32,
    points: u32,
}

impl From<&Vitals> for VitalsData {
    fn from(vitals: &Vitals) -> Self {
        Self {
            hp: vitals.hp,
            max_hp: vitals.max_hp,
            energy: vitals.energy,
            max_energy: vitals.max_energy,
            energy_gain: vitals.energy_gain,
            buffs: vitals.buffs,
            experience: vitals.experience,
            next_level: vitals.next_level,
            level: vitals.level,
            points: vitals.points,
        }
    }
}

impl VitalsData {
    /// `None` if the values make no sense.
    pub fn into_vitals(self) -> Option<Vitals> {
        let vitals = Vitals {
            hp: self.hp,
            max_hp: self.max_hp,
            energy: self.energy,
            max_energy: self.max_energy,
            energy_gain: self.energy_gain,
            buffs: self.buffs,
            experience: self.experience,
            next_level: self.next_level,
            level: self.level,
            points: self.points,
        };

        vitals.is_sound().then_some(vitals)
    }
}

/// The droids on the wire: looks and places of the free ones, and how many are in
/// structures.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DroidsData {
    free: Vec<DroidData>,
    assigned: u16,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
struct DroidData {
    skin: u16,
    x: f32,
    y: f32,
    laser: Option<(f32, f32)>,
}

impl DroidsData {
    pub fn of(world: &World) -> Self {
        Self {
            free: world
                .droids()
                .iter()
                .map(|droid| DroidData {
                    skin: droid.skin,
                    x: droid.position.x,
                    y: droid.position.y,
                    laser: droid.laser.map(Into::into),
                })
                .collect(),
            assigned: world.assigned_droids(),
        }
    }

    /// The free droids and the count of the others, or `None` if the values make no
    /// sense.
    pub fn into_droids(self) -> Option<(Vec<Droid>, u16)> {
        if self.free.len() > MAX_DROIDS {
            return None;
        }

        let droids = self
            .free
            .into_iter()
            .map(|data| {
                let position = vec2(data.x, data.y);
                let laser = data.laser.map(Vec2::from);

                (position.is_finite() && laser.is_none_or(Vec2::is_finite)).then(|| {
                    let mut droid = Droid::new(data.skin, position);

                    droid.laser = laser;

                    droid
                })
            })
            .collect::<Option<_>>()?;

        Some((droids, self.assigned))
    }
}

/// A spawned object on the wire.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct SpawnData {
    id: u32,
    name: String,
    x: f32,
    y: f32,
    frame: u8,
}

impl SpawnData {
    fn into_object(self) -> Option<Object> {
        let position = vec2(self.x, self.y);

        position.is_finite().then(|| Object {
            id: self.id,
            name: self.name,
            sprite: None,
            frame: self.frame,
            position,
            health: 0.0,
            kind: forager_sim::Kind::Other,
            extent: Area::default(),
            silhouette: None,
            solid: false,
            job: None,
            storage: Storage::new(),
            locks: Vec::new(),
            door: None,
            hidden: false,
            riddle: Default::default(),
            upkeep: Upkeep::default(),
            xp: 0,
            max_health: 0,
            structure: None,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpkeepData {
    droid: Option<u16>,
    boost: u32,
    cooldown: u32,
    offer: Option<[u8; 2]>,
    nuclear: bool,
    fuel_cells: u16,
    fuel_timer: i32,
}

impl From<Upkeep> for UpkeepData {
    fn from(upkeep: Upkeep) -> Self {
        Self {
            droid: upkeep.droid,
            boost: upkeep.boost,
            cooldown: upkeep.cooldown,
            offer: upkeep.offer,
            nuclear: upkeep.nuclear,
            fuel_cells: upkeep.fuel_cells,
            fuel_timer: upkeep.fuel_timer,
        }
    }
}

impl From<UpkeepData> for Upkeep {
    fn from(data: UpkeepData) -> Self {
        Self {
            droid: data.droid,
            boost: data.boost,
            cooldown: data.cooldown,
            offer: data.offer,
            nuclear: data.nuclear,
            fuel_cells: data.fuel_cells,
            fuel_timer: data.fuel_timer,
        }
    }
}

/// The time of day on the wire.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClockData {
    state: u8,
    timer: u32,
}

impl From<Clock> for ClockData {
    fn from(clock: Clock) -> Self {
        Self {
            state: clock.state(),
            timer: clock.timer(),
        }
    }
}

impl ClockData {
    /// `None` if the values make no sense.
    pub fn into_clock(self) -> Option<Clock> {
        Clock::new(self.state, self.timer)
    }
}

/// What a puzzle object remembers, on the wire.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RiddleData {
    solved: bool,
    socket: Option<String>,
    thawed: f32,
    burn: u16,
}

impl From<&Riddle> for RiddleData {
    fn from(riddle: &Riddle) -> Self {
        Self {
            solved: riddle.solved,
            socket: riddle.socket.clone(),
            thawed: riddle.thawed,
            burn: riddle.burn,
        }
    }
}

impl RiddleData {
    fn into_riddle(self) -> Option<Riddle> {
        self.thawed.is_finite().then_some(Riddle {
            solved: self.solved,
            socket: self.socket,
            thawed: self.thawed,
            burn: self.burn,
        })
    }
}

/// A dug tile on the wire.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DirtData {
    column: i32,
    row: i32,
    irrigated: bool,
    frame: u8,
}

impl DirtData {
    fn into_dirt(self) -> Option<((i32, i32), Dirt)> {
        let within = |index| (0..MAP_TILES as i32).contains(&index);
        let dirt = Dirt {
            irrigated: self.irrigated,
            frame: self.frame,
        };

        (within(self.column) && within(self.row)).then_some(((self.column, self.row), dirt))
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct JobData {
    item: String,
    last: String,
    remaining: u32,
    progress: f32,
    infinite: bool,
}

impl From<&Job> for JobData {
    fn from(job: &Job) -> Self {
        Self {
            item: job.item.clone(),
            last: job.last.clone(),
            remaining: job.remaining,
            progress: job.progress,
            infinite: job.infinite,
        }
    }
}

impl JobData {
    fn into_job(self) -> Option<Job> {
        self.progress.is_finite().then_some(Job {
            item: self.item,
            last: self.last,
            remaining: self.remaining,
            progress: self.progress,
            infinite: self.infinite,
        })
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct DropData {
    id: u32,
    item: String,
    count: u32,
    x: f32,
    y: f32,
    collect: bool,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct InventoryData {
    slots: Vec<Option<(String, u32)>>,
    coins: f64,
}

impl From<&Drop> for DropData {
    fn from(drop: &Drop) -> Self {
        Self {
            id: drop.id,
            item: drop.item.clone(),
            count: drop.count,
            x: drop.position.x,
            y: drop.position.y,
            collect: drop.collect,
        }
    }
}

impl DropData {
    fn into_drop(self) -> Option<Drop> {
        let position = vec2(self.x, self.y);

        position.is_finite().then_some(Drop {
            id: self.id,
            item: self.item,
            count: self.count,
            position,
            collect: self.collect,
        })
    }
}

impl From<&Inventory> for InventoryData {
    fn from(inventory: &Inventory) -> Self {
        Self {
            slots: inventory.slots.clone(),
            coins: inventory.coins,
        }
    }
}

impl InventoryData {
    fn into_inventory(self) -> Option<Inventory> {
        (self.slots.len() <= MAX_SLOTS && self.coins.is_finite()).then_some(Inventory {
            slots: self.slots,
            coins: self.coins,
        })
    }
}

impl From<&Change> for WireChange {
    fn from(change: &Change) -> Self {
        match change {
            Change::Struck(id) => Self::Struck(*id),
            Change::Switched(id, frame) => Self::Switched(*id, *frame),
            Change::Removed(id) => Self::Removed(*id),
            Change::Dropped(drop) => Self::Dropped(drop.into()),
            Change::Taken(id) => Self::Taken(*id),
            Change::Stacked(id, count) => Self::Stacked(*id, *count),
            Change::Inventory(inventory) => Self::Inventory(inventory.into()),
            Change::Station(id, job) => Self::Station(*id, job.into()),
            Change::Storage(id, storage) => Self::Storage(*id, storage.clone()),
            Change::Dug(at, dirt) => Self::Dug(DirtData {
                column: at.x,
                row: at.y,
                irrigated: dirt.irrigated,
                frame: dirt.frame,
            }),
            Change::Equipped(category, item) => Self::Equipped(category.clone(), item.clone()),
            Change::Spawned(object) => Self::Spawned(SpawnData {
                id: object.id,
                name: object.name.clone(),
                x: object.position.x,
                y: object.position.y,
                frame: object.frame,
            }),
            Change::Upkeep(id, upkeep) => Self::Upkeep(*id, (*upkeep).into()),
            Change::Riddle(id, riddle) => Self::Riddle(*id, riddle.into()),
            Change::Moved(id, at) => Self::Moved(*id, at.x, at.y),
            Change::Solved(at) => Self::Solved(at.x, at.y),
            Change::Reset(room) => Self::Reset(*room),
            Change::Flagged(item, flagged) => Self::Flagged(item.clone(), *flagged),
            Change::Bar(gear, locked) => Self::Bar(gear.clone(), locked.clone()),
        }
    }
}

impl WireChange {
    /// `None` if the values make no sense.
    pub fn into_change(self) -> Option<Change> {
        Some(match self {
            Self::Struck(id) => Change::Struck(id),
            Self::Reset(room) => Change::Reset(room),
            Self::Switched(id, frame) => Change::Switched(id, frame),
            Self::Removed(id) => Change::Removed(id),
            Self::Dropped(drop) => Change::Dropped(drop.into_drop()?),
            Self::Taken(id) => Change::Taken(id),
            Self::Stacked(id, count) => Change::Stacked(id, count),
            Self::Inventory(inventory) => Change::Inventory(inventory.into_inventory()?),
            Self::Station(id, job) => Change::Station(id, job.into_job()?),
            Self::Storage(id, storage) => {
                Change::Storage(id, (storage.len() <= MAX_VAULT).then_some(storage)?)
            }
            Self::Dug(dirt) => {
                let (at, dirt) = dirt.into_dirt()?;

                Change::Dug(at.into(), dirt)
            }
            Self::Equipped(category, item) => Change::Equipped(category, item),
            Self::Spawned(spawn) => Change::Spawned(Box::new(spawn.into_object()?)),
            Self::Upkeep(id, upkeep) => Change::Upkeep(id, upkeep.into()),
            Self::Riddle(id, riddle) => Change::Riddle(id, riddle.into_riddle()?),
            Self::Moved(id, x, y) => {
                let at = vec2(x, y);

                Change::Moved(id, at.is_finite().then_some(at)?)
            }
            Self::Solved(x, y) => {
                let at = vec2(x, y);

                Change::Solved(at.is_finite().then_some(at)?)
            }
            Self::Flagged(item, flagged) => Change::Flagged(item, flagged),
            Self::Bar(gear, locked) => {
                let long = gear.len() > MAX_GEAR
                    || locked.as_ref().is_some_and(|bar| bar.len() > MAX_SLOTS);

                Change::Bar((!long).then_some(gear)?, locked)
            }
        })
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Refusal {
    Version,
    GameFiles,
    Full,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct PlayerState {
    pub number: u32,
    pub x: f32,
    pub y: f32,
    pub facing_left: bool,
    pub walking: bool,
    /// Seconds left of the pickaxe swing, and its direction.
    pub swing_left: f32,
    pub swing_angle: f32,
    /// The place in the hotbar of what is in hand.
    pub selected: u8,
    pub hp: u8,
    /// Ticks left of being safe from harm, of being frozen and until being back.
    pub safe: u16,
    pub frozen: u16,
    pub dead: u16,
    /// Ticks the bow has been drawn.
    pub draw: u16,
    /// Sits in a minecart.
    pub riding: bool,
}

/// A [`World`] without its players, on the wire. Guests look up what `data.win` says
/// about the objects themselves.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct WorldData {
    size: (f32, f32),
    /// Ground and decoration of each tile; empty for open ground.
    tiles: Vec<(u8, u8)>,
    bridges: Vec<(i32, i32)>,
    objects: Vec<ObjectData>,
    drops: Vec<DropData>,
    inventory: InventoryData,
    dirt: Vec<DirtData>,
    /// Every gear category and what is in it.
    gear: Vec<(String, String)>,
    /// The gear categories and items of the hotbar.
    toolbar: (Vec<String>, Vec<String>),
    /// What a locked hotbar holds.
    locked_bar: Option<Vec<String>>,
    /// Ticks a swing takes, walking speed, acceleration and friction.
    stats: [f32; 4],
    skills: Vec<u16>,
    locked: Vec<u16>,
    puzzles: [u8; PROGRESS],
    clock: ClockData,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct ObjectData {
    id: u32,
    job: Option<JobData>,
    storage: Storage,
    locks: Vec<Option<String>>,
    name: String,
    sprite: Option<String>,
    frame: u8,
    hidden: bool,
    upkeep: UpkeepData,
    riddle: RiddleData,
    x: f32,
    y: f32,
}

impl WorldData {
    pub fn of(world: &World) -> Self {
        let map = world.map();

        Self {
            drops: world.drops().iter().map(DropData::from).collect(),
            inventory: world.inventory().into(),
            dirt: map
                .dirt()
                .map(|(at, dirt)| DirtData {
                    column: at.x,
                    row: at.y,
                    irrigated: dirt.irrigated,
                    frame: dirt.frame,
                })
                .collect(),
            gear: world
                .gear()
                .map(|(category, item)| (category.to_owned(), item.to_owned()))
                .collect(),
            toolbar: (world.toolbar().gear.clone(), world.toolbar().items.clone()),
            locked_bar: world.locked_bar().map(<[String]>::to_vec),
            stats: {
                let character = world.character();

                [
                    character.attack_ticks,
                    character.max_speed,
                    character.acceleration,
                    character.friction,
                ]
            },
            skills: world.character().skills.iter().copied().collect(),
            locked: world.character().locked.iter().copied().collect(),
            puzzles: world.puzzles(),
            clock: world.clock().into(),
            size: map.overworld_size().into(),
            tiles: map
                .tiles()
                .iter()
                .map(|tile| (tile.ground, tile.detail))
                .collect(),
            bridges: map.bridges().map(Into::into).collect(),
            objects: map
                .objects()
                .iter()
                // Guests build the rooms and what is in them from their own game.
                .filter(|object| object.id < ROOM_OBJECTS)
                .map(|object| ObjectData {
                    id: object.id,
                    job: object.job.as_ref().map(JobData::from),
                    storage: object.storage.clone(),
                    locks: object.locks.clone(),
                    name: object.name.clone(),
                    sprite: object.sprite.clone(),
                    frame: object.frame,
                    hidden: object.hidden,
                    riddle: (&object.riddle).into(),
                    upkeep: object.upkeep.into(),
                    x: object.position.x,
                    y: object.position.y,
                })
                .collect(),
        }
    }

    /// `None` if the data does not describe a world.
    pub fn into_world(mut self) -> Option<World> {
        let drops = std::mem::take(&mut self.drops);
        let dirt = std::mem::take(&mut self.dirt);
        let gear = std::mem::take(&mut self.gear);
        let (bar_gear, bar_items) = std::mem::take(&mut self.toolbar);
        let stats = self.stats;
        let locked_bar = std::mem::take(&mut self.locked_bar);
        let skills = std::mem::take(&mut self.skills);
        let locked = std::mem::take(&mut self.locked);
        let inventory = std::mem::replace(&mut self.inventory, (&Inventory::default()).into());
        let (puzzles, clock) = (self.puzzles, self.clock.into_clock()?);
        let mut world = World::new(self.into_map()?);

        if !stats.iter().all(|stat| stat.is_finite() && *stat > 0.0)
            || skills.len() > MAX_SKILLS
            || locked.len() > MAX_ITEMS
            || gear.len() > MAX_GEAR
            || bar_gear.len() > MAX_GEAR
            || bar_items.len() > MAX_ITEMS
        {
            return None;
        }

        let [attack_ticks, max_speed, acceleration, friction] = stats;

        world.set_puzzles(puzzles);
        world.set_clock(clock);
        world.set_inventory(inventory.into_inventory()?);
        world.set_character(Character {
            attack_ticks,
            max_speed,
            acceleration,
            friction,
            skills: skills.into_iter().collect(),
            locked: locked.into_iter().collect(),
            ..Character::default()
        });
        world.set_toolbar(Toolbar {
            gear: bar_gear,
            items: bar_items,
            selected: 0,
        });

        world.set_locked_bar(locked_bar.filter(|bar| bar.len() <= MAX_ITEMS));

        for (category, item) in gear {
            world.set_gear(&category, &item);
        }

        for tile in dirt {
            let (at, dirt) = tile.into_dirt()?;

            world.apply(Change::Dug(at.into(), dirt));
        }

        for drop in drops {
            world.apply(Change::Dropped(drop.into_drop()?));
        }

        Some(world)
    }

    fn into_map(self) -> Option<Map> {
        let size = Vec2::from(self.size);
        let largest = MAP_TILES as f32 * TILE;

        if !size.is_finite() || size.min_element() <= 0.0 || size.max_element() > largest {
            return None;
        }

        if self.tiles.is_empty() {
            return Some(Map::open(size));
        }

        let objects = self
            .objects
            .into_iter()
            .map(|object| {
                let position = vec2(object.x, object.y);

                if !position.is_finite()
                    || object.storage.len() > MAX_VAULT
                    || object.locks.len() > MAX_VAULT
                {
                    return None;
                }

                let job = match object.job {
                    Some(job) => Some(job.into_job()?),
                    None => None,
                };

                Some(Object {
                    id: object.id,
                    job,
                    storage: object.storage,
                    locks: object.locks,
                    door: None,
                    hidden: object.hidden,
                    riddle: object.riddle.into_riddle()?,
                    upkeep: object.upkeep.into(),
                    xp: 0,
                    max_health: 0,
                    structure: None,
                    health: 0.0,
                    kind: forager_sim::Kind::Other,
                    extent: Area::default(),
                    silhouette: None,
                    solid: false,
                    name: object.name,
                    sprite: object.sprite,
                    frame: object.frame,
                    position,
                })
            })
            .collect::<Option<_>>()?;
        let tiles = self
            .tiles
            .into_iter()
            .map(|(ground, detail)| Tile { ground, detail })
            .collect();
        // The centre of each cell.
        let bridges: Vec<Vec2> = self
            .bridges
            .into_iter()
            .map(|(column, row)| (vec2(column as f32, row as f32) + 0.5) * TILE)
            .collect();

        Map::overworld(tiles, &bridges, objects)
    }
}

pub fn encode<T: Serialize>(message: &T) -> Result<Vec<u8>, postcard::Error> {
    postcard::to_stdvec(message)
}

/// Refuses bytes left over after the message.
pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, postcard::Error> {
    let (message, rest) = postcard::take_from_bytes(bytes)?;

    if rest.is_empty() {
        Ok(message)
    } else {
        Err(postcard::Error::DeserializeBadEncoding)
    }
}

#[cfg(test)]
mod tests;
