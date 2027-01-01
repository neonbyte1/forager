//! What a guest and the server say to each other, and how it is encoded.
//!
//! Everything received is from another machine and is checked before it is used.

pub use crate::fight::FightData;
pub use crate::progress::ProgressData;
pub use crate::story::{BundleData, FeatsData, OutfitData, PersonData, SpeechData};
pub use crate::world::WorldData;

use forager_sim::{
    Area, BUFFS, Change, Clock, Dirt, Droid, Drop, FEATS, FLOOR_KINDS, IVec2, Inventory, Job,
    MAP_TILES, Object, Pin, PlayerId, Riddle, Sfx, Storage, Tile, Upkeep, Vec2, Vitals, World,
    vec2,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

mod fight;
mod progress;
mod story;
mod world;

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
/// What a market offers: item number, count and price.
type Offered = Vec<(u16, u32, u32)>;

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
    /// Let go of a drawn bow without shooting.
    Slacken,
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
    /// Buy the land in this column and row.
    BuyLand {
        column: u8,
        row: u8,
    },
    /// Spend a point on a skill of the grid.
    LearnSkill {
        skill: u8,
    },
    /// Build a structure with its top left corner on this tile.
    Build {
        structure: u8,
        column: i32,
        row: i32,
    },
    /// Use a repair kit.
    Repair,
    /// Something done in a menu.
    Menu(MenuAction),
}

/// A [`Pin`] on the wire.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum PinData {
    Item(u16),
    Structure(u8),
}

impl From<Pin> for PinData {
    fn from(pin: Pin) -> Self {
        match pin {
            Pin::Item(number) => Self::Item(number),
            Pin::Structure(number) => Self::Structure(number),
        }
    }
}

impl From<PinData> for Pin {
    fn from(pin: PinData) -> Self {
        match pin {
            PinData::Item(number) => Self::Item(number),
            PinData::Structure(number) => Self::Structure(number),
        }
    }
}

/// What a player's menus ask of the world, besides what has messages of its own.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum MenuAction {
    /// Throw away everything carried of an item.
    Discard(String),
    /// Sell everything carried of an item.
    Sell(String),
    /// Move everything carried of an item into a vault.
    SendToVault(String),
    /// Let an item take a place of the hotbar, or not any more.
    Flag(String, bool),
    /// Exchange two places of the inventory.
    Swap(u8, u8),
    Sort,
    /// Eat, drink or read one of a carried item.
    Use(String),
    /// Build the structure a carried item stands for.
    PutDown {
        item: String,
        column: i32,
        row: i32,
    },
    /// Put fuel cells into a nuclear machine, or take them out with a negative
    /// count.
    Fuel {
        station: u32,
        count: i16,
    },
    /// Move one, or all, of an inventory slot into a vault.
    Store {
        vault: u32,
        slot: u8,
        all: bool,
    },
    /// Move one, or all, of a vault slot into the inventory.
    Withdraw {
        vault: u32,
        slot: u8,
        all: bool,
    },
    /// Keep a vault slot for its item, or free it.
    LockSlot {
        vault: u32,
        slot: u8,
    },
    /// Buy one, or all that can be paid, of what a market offers.
    Buy {
        market: u32,
        slot: u8,
        all: bool,
    },
    /// Sell one, or all, of an inventory slot at a market.
    SellAt {
        market: u32,
        slot: u8,
        all: bool,
    },
    /// Start a game at a slot machine.
    PlaySlots(u32),
    /// Stop the next reel.
    StopReel,
    /// Spend a spirit orb, on the offer of this number.
    SpendOrb(u8),
    /// The dialogue box of this object was closed.
    Heard(u32),
    /// Give one of the three answers to a trivia question.
    Answer {
        speaker: u32,
        choice: u8,
    },
    /// Give one, or all, of an inventory slot to a museum bundle.
    Donate {
        bundle: u8,
        slot: u8,
        all: bool,
    },
    /// Buy one, or all that can be paid, of a trader's offer.
    TradeBuy {
        trader: u32,
        offer: u8,
        all: bool,
    },
    /// Sell one, or all, of an inventory slot to a trader.
    TradeSell {
        trader: u32,
        slot: u8,
        all: bool,
    },
    /// Put on a cosmetic.
    Wear(u8),
    /// Write on a blank signpost.
    Write {
        sign: u32,
        words: String,
    },
    /// Leave the screen of a run in the Void that is over.
    LeaveVoid,
    /// Keep the hotbar as it is, or not any more.
    LockToolbar(bool),
    /// Give a gear category a place of the hotbar, or take it away.
    ToggleGear(String),
    /// Pin a recipe to the screen, or take it off.
    Pin(Option<PinData>),
    /// The player menu was closed.
    MenuClosed,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum ServerMessage {
    Welcome {
        you: u32,
        world: WorldData,
    },
    Refused(Refusal),
    /// The players went to another zone, which this world is of.
    Zone(Box<WorldData>),
    /// Every player in the world, and what changes all the time.
    State {
        players: Vec<PlayerState>,
        vitals: VitalsData,
        droids: DroidsData,
        clock: ClockData,
        fight: FightData,
        /// Ticks until the markets restock.
        restock: f32,
    },
    /// What happened to the world, in order.
    Changes(Vec<WireChange>),
    /// What is to be heard, each by its place in [`Sfx::ALL`]. A guest that cannot
    /// keep up misses some.
    Sounds(Vec<u8>),
}

/// More than a busy tick ever makes.
const MAX_SOUNDS: usize = 512;

impl ServerMessage {
    pub fn sounds(sounds: &[Sfx]) -> Self {
        Self::Sounds(
            sounds
                .iter()
                .take(MAX_SOUNDS)
                .map(|&sfx| sfx as u8)
                .collect(),
        )
    }
}

/// The sounds of a [`ServerMessage::Sounds`], leaving out what is not one.
pub fn heard(numbers: &[u8]) -> impl Iterator<Item = Sfx> {
    numbers
        .iter()
        .take(MAX_SOUNDS)
        .filter_map(|&number| Sfx::ALL.get(usize::from(number)).copied())
}

/// A [`Change`] on the wire.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum WireChange {
    Switched(u32, u8),
    Struck(u32),
    Harmed(u32, f32),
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
    Zone,
    /// Tiles by their number, with ground and decoration.
    Tiles(Vec<(u16, u8, u8)>),
    Floor(i32, i32, Option<u8>),
    Bridge(i32, i32, bool),
    Progress(ProgressData),
    Unlocked(Vec<u16>),
    Flagged(String, bool),
    Bar(Vec<String>, Option<Vec<String>>),
    Pin(Option<PinData>),
    Undug(i32, i32),
    PetType(u8),
    Dressed(u32, String),
    Stock(u32, Vec<(u16, u32, u32)>),
    Locks(u32, Vec<Option<String>>),
    Person(u32, PersonData),
    Speech(SpeechData),
    Prompt(u32, u32),
    Feat(u8),
    Feats(Box<FeatsData>),
    Outfit(Box<OutfitData>),
    Bundle(u8, BundleData),
    Books(Vec<u32>),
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
    sprite: Option<String>,
    x: f32,
    y: f32,
    frame: u8,
    riddle: RiddleData,
}

impl SpawnData {
    fn into_object(self) -> Option<Object> {
        let position = vec2(self.x, self.y);

        let riddle = self.riddle.into_riddle()?;

        position.is_finite().then(|| Object {
            silhouette: None,
            id: self.id,
            name: self.name,
            sprite: self.sprite,
            frame: self.frame,
            position,
            health: 0.0,
            kind: forager_sim::Kind::Other,
            extent: Area::default(),
            solid: false,
            job: None,
            storage: Storage::new(),
            locks: Vec::new(),
            door: None,
            hidden: false,
            riddle,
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
    pet: u32,
    dye: Option<u32>,
    rainbow: u32,
    stored: u32,
    work: u32,
    catch: Option<u16>,
    sitting: bool,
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
            pet: upkeep.pet,
            dye: upkeep.dye,
            rainbow: upkeep.rainbow,
            stored: upkeep.stored,
            work: upkeep.work,
            catch: upkeep.catch,
            sitting: upkeep.sitting,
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
            pet: data.pet,
            dye: data.dye,
            rainbow: data.rainbow,
            stored: data.stored,
            work: data.work,
            catch: data.catch,
            sitting: data.sitting,
        }
    }
}

/// The time of day on the wire.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClockData {
    state: u8,
    timer: u32,
    run: u32,
    finished: bool,
}

impl From<Clock> for ClockData {
    fn from(clock: Clock) -> Self {
        Self {
            state: clock.state(),
            timer: clock.timer(),
            run: clock.run(),
            finished: clock.finished(),
        }
    }
}

impl ClockData {
    /// `None` if the values make no sense.
    pub fn into_clock(self) -> Option<Clock> {
        Clock::new(self.state, self.timer).map(|clock| clock.with_run(self.run, self.finished))
    }
}

/// What a puzzle object remembers, on the wire.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RiddleData {
    solved: bool,
    socket: Option<String>,
    thawed: f32,
    burn: u16,
    frozen: u16,
}

impl From<&Riddle> for RiddleData {
    fn from(riddle: &Riddle) -> Self {
        Self {
            solved: riddle.solved,
            socket: riddle.socket.clone(),
            thawed: riddle.thawed,
            burn: riddle.burn,
            frozen: riddle.frozen,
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
            frozen: self.frozen,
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
            Change::Harmed(id, amount) => Self::Harmed(*id, *amount),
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
                sprite: object.sprite.clone(),
                x: object.position.x,
                y: object.position.y,
                frame: object.frame,
                riddle: (&object.riddle).into(),
            }),
            Change::Upkeep(id, upkeep) => Self::Upkeep(*id, (*upkeep).into()),
            Change::Riddle(id, riddle) => Self::Riddle(*id, riddle.into()),
            Change::Moved(id, at) => Self::Moved(*id, at.x, at.y),
            Change::Solved(at) => Self::Solved(at.x, at.y),
            Change::Reset(room) => Self::Reset(*room),
            Change::Zone => Self::Zone,
            Change::Tiles(tiles) => Self::Tiles(
                tiles
                    .iter()
                    .map(|&(index, tile)| (index, tile.ground, tile.detail))
                    .collect(),
            ),
            Change::Floor(at, kind) => Self::Floor(at.x, at.y, *kind),
            Change::Bridge(at, built) => Self::Bridge(at.x, at.y, *built),
            Change::Progress(progress) => Self::Progress(progress.as_ref().into()),
            Change::Unlocked(locked) => Self::Unlocked(locked.clone()),
            Change::Flagged(item, flagged) => Self::Flagged(item.clone(), *flagged),
            Change::Bar(gear, locked) => Self::Bar(gear.clone(), locked.clone()),
            Change::Pin(pin) => Self::Pin(pin.map(PinData::from)),
            Change::Undug(at) => Self::Undug(at.x, at.y),
            Change::PetType(kind) => Self::PetType(*kind),
            Change::Dressed(id, sprite) => Self::Dressed(*id, sprite.clone()),
            Change::Stock(id, stock) => Self::Stock(*id, stock.clone()),
            Change::Locks(id, locks) => Self::Locks(*id, locks.clone()),
            Change::Person(id, person) => Self::Person(*id, person.into()),
            Change::Speech(speech) => Self::Speech(speech.into()),
            Change::Prompt(player, sign) => Self::Prompt(player.number(), *sign),
            Change::Feat(id) => Self::Feat(*id),
            Change::Feats(feats) => Self::Feats(Box::new(feats.as_ref().into())),
            Change::Outfit(outfit) => Self::Outfit(Box::new(outfit.as_ref().into())),
            Change::Bundle(number, state) => Self::Bundle(*number, (*state).into()),
            Change::Books(books) => Self::Books(books.clone()),
        }
    }
}

impl WireChange {
    /// `None` if the values make no sense.
    pub fn into_change(self) -> Option<Change> {
        Some(match self {
            Self::Struck(id) => Change::Struck(id),
            Self::Harmed(id, amount) => Change::Harmed(id, amount.is_finite().then_some(amount)?),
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
            Self::Tiles(tiles) => {
                Change::Tiles((tiles.len() <= MAP_TILES * MAP_TILES).then(|| {
                    tiles
                        .into_iter()
                        .map(|(index, ground, detail)| (index, Tile { ground, detail }))
                        .collect()
                })?)
            }
            Self::Floor(column, row, kind) => {
                let kind_known = kind.is_none_or(|kind| kind < FLOOR_KINDS);

                Change::Floor(cell_within(column, row).filter(|_| kind_known)?, kind)
            }
            Self::Bridge(column, row, built) => Change::Bridge(cell_within(column, row)?, built),
            Self::Progress(progress) => Change::Progress(Box::new(progress.into_progress()?)),
            Self::Flagged(item, flagged) => Change::Flagged(item, flagged),
            Self::Pin(pin) => Change::Pin(pin.map(Pin::from)),
            Self::Bar(gear, locked) => {
                let long = gear.len() > MAX_GEAR
                    || locked.as_ref().is_some_and(|bar| bar.len() > MAX_SLOTS);

                Change::Bar((!long).then_some(gear)?, locked)
            }
            Self::Undug(column, row) => Change::Undug(cell_within(column, row)?),
            Self::PetType(kind) => Change::PetType(kind),
            Self::Zone => Change::Zone,
            Self::Dressed(id, sprite) => Change::Dressed(id, sprite),
            Self::Stock(id, stock) => {
                Change::Stock(id, (stock.len() <= MAX_VAULT).then_some(stock)?)
            }
            Self::Locks(id, locks) => {
                Change::Locks(id, (locks.len() <= MAX_VAULT).then_some(locks)?)
            }
            Self::Person(id, person) => Change::Person(id, person.into_person()?),
            Self::Speech(speech) => Change::Speech(speech.into_speech()?),
            Self::Prompt(player, sign) => Change::Prompt(PlayerId::from_number(player), sign),
            Self::Feat(id) => Change::Feat((usize::from(id) < FEATS).then_some(id)?),
            Self::Feats(feats) => Change::Feats(Box::new(feats.into_feats()?)),
            Self::Outfit(outfit) => Change::Outfit(Box::new(outfit.into_outfit()?)),
            Self::Bundle(number, state) => Change::Bundle(number, state.into()),
            Self::Books(books) => {
                Change::Books((books.len() <= story::MAX_PEOPLE).then_some(books)?)
            }
            Self::Unlocked(locked) => {
                Change::Unlocked((locked.len() <= MAX_ITEMS).then_some(locked)?)
            }
        })
    }
}

fn cell_within(column: i32, row: i32) -> Option<IVec2> {
    let within = |index| (0..MAP_TILES as i32).contains(&index);

    (within(column) && within(row)).then_some(IVec2::new(column, row))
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
    /// Lies in a bed.
    pub sleeping: bool,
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
