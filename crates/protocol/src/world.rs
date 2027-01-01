//! The world as a guest who joins is given it.

use forager_sim::{
    Area, Change, Character, Inventory, MAP_TILES, Map, Object, PROGRESS, ROOM_OBJECTS, Storage,
    TILE, Tile, Toolbar, Vec2, World, vec2,
};
use serde::{Deserialize, Serialize};

use crate::story::StoryData;
use crate::{
    ClockData, DirtData, DropData, InventoryData, JobData, MAX_GEAR, MAX_ITEMS, MAX_SKILLS,
    MAX_VAULT, Offered, PinData, ProgressData, RiddleData, UpkeepData,
};

/// A [`World`] without its players, on the wire. Guests look up what `data.win` says
/// about the objects themselves.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct WorldData {
    pub(crate) size: (f32, f32),
    /// A level of the Void, whose floor is all there is to draw.
    pub(crate) void: bool,
    /// Ground and decoration of each tile; empty for open ground.
    pub(crate) tiles: Vec<(u8, u8)>,
    pub(crate) bridges: Vec<(i32, i32)>,
    pub(crate) objects: Vec<ObjectData>,
    pub(crate) drops: Vec<DropData>,
    pub(crate) inventory: InventoryData,
    pub(crate) dirt: Vec<DirtData>,
    /// Cells with a floor, and which.
    pub(crate) floors: Vec<(i32, i32, u8)>,
    pub(crate) progress: Box<ProgressData>,
    /// Every gear category and what is in it.
    pub(crate) gear: Vec<(String, String)>,
    /// The gear categories and items of the hotbar.
    pub(crate) toolbar: (Vec<String>, Vec<String>),
    /// What a locked hotbar holds.
    pub(crate) locked_bar: Option<Vec<String>>,
    pub(crate) pin: Option<PinData>,
    /// Ticks a swing takes, walking speed, acceleration and friction.
    pub(crate) stats: [f32; 4],
    pub(crate) skills: Vec<u16>,
    pub(crate) locked: Vec<u16>,
    pub(crate) puzzles: [u8; PROGRESS],
    pub(crate) clock: ClockData,
    /// Ticks until the markets restock, and which animal the pet is.
    pub(crate) restock: f64,
    pub(crate) pet_type: u8,
    pub(crate) story: Box<StoryData>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub(crate) struct ObjectData {
    pub(crate) id: u32,
    pub(crate) job: Option<JobData>,
    pub(crate) storage: Storage,
    pub(crate) locks: Vec<Option<String>>,
    /// What a market offers.
    pub(crate) stock: Vec<(u16, u32, u32)>,
    pub(crate) name: String,
    pub(crate) sprite: Option<String>,
    pub(crate) frame: u8,
    pub(crate) hidden: bool,
    pub(crate) upkeep: UpkeepData,
    pub(crate) riddle: RiddleData,
    pub(crate) x: f32,
    pub(crate) y: f32,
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
            floors: map.floors().map(|(at, kind)| (at.x, at.y, kind)).collect(),
            gear: world
                .gear()
                .map(|(category, item)| (category.to_owned(), item.to_owned()))
                .collect(),
            toolbar: (world.toolbar().gear.clone(), world.toolbar().items.clone()),
            locked_bar: world.locked_bar().map(<[String]>::to_vec),
            pin: world.pin().map(PinData::from),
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
            progress: Box::new(world.progress().into()),
            clock: world.clock().into(),
            restock: world.market_restock(),
            pet_type: world.pet_type(),
            story: Box::new(StoryData::of(world)),
            size: map.overworld_size().into(),
            void: map.is_void(),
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
                    stock: world
                        .building(object.id)
                        .map(|building| building.stock.clone())
                        .unwrap_or_default(),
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
        let floors = std::mem::take(&mut self.floors);
        let (bar_gear, bar_items) = std::mem::take(&mut self.toolbar);
        let stats = self.stats;
        let locked_bar = std::mem::take(&mut self.locked_bar);
        let pin = self.pin.take();
        let skills = std::mem::take(&mut self.skills);
        let locked = std::mem::take(&mut self.locked);
        let progress = std::mem::take(&mut self.progress);
        let inventory = std::mem::replace(&mut self.inventory, (&Inventory::default()).into());
        let (puzzles, clock) = (self.puzzles, self.clock.into_clock()?);
        let (restock, pet_type) = (self.restock, self.pet_type);
        let story = std::mem::replace(
            &mut self.story,
            Box::new(StoryData::of(&World::new(Map::open(Vec2::ONE)))),
        );
        let stocks: Vec<(u32, Offered)> = self
            .objects
            .iter_mut()
            .filter(|object| !object.stock.is_empty())
            .map(|object| (object.id, std::mem::take(&mut object.stock)))
            .collect();
        let mut world = World::new(self.into_map()?);

        if !stats.iter().all(|stat| stat.is_finite() && *stat > 0.0)
            || skills.len() > MAX_SKILLS
            || locked.len() > MAX_ITEMS
            || gear.len() > MAX_GEAR
            || bar_gear.len() > MAX_GEAR
            || bar_items.len() > MAX_ITEMS
            || floors.len() > MAP_TILES * MAP_TILES
        {
            return None;
        }

        let [attack_ticks, max_speed, acceleration, friction] = stats;

        world.set_puzzles(puzzles);
        world.set_clock(clock);
        world.set_market_restock(Some(restock).filter(|restock| restock.is_finite())?);
        world.set_pet_type(pet_type);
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
        world.set_pin(pin.map(Into::into));
        world.set_locked_bar(locked_bar.filter(|bar| bar.len() <= MAX_ITEMS));

        for (category, item) in gear {
            world.set_gear(&category, &item);
        }

        world.set_progress(progress.into_progress()?);
        story.tell(&mut world)?;

        for (id, stock) in stocks {
            if stock.len() > MAX_VAULT {
                return None;
            }

            world.apply(Change::Stock(id, stock));
        }

        for (column, row, kind) in floors {
            world.map_mut().set_floor((column, row).into(), Some(kind));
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
        let void = self.void;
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
                    silhouette: None,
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

        let mut map = Map::overworld(tiles, &bridges, objects)?;

        map.set_void(void);

        Some(map)
    }
}
