//! Gear: what follows what, what wearing it changes, and the hotbar it is held from.
//! Effects are those of Forager 4.1.9.

use crate::combat::{BOMB, EMP, RodKind};
use crate::consume::is_consumable;
use crate::craft::NOTHING;
use crate::gather::{Change, Inventory};
use crate::registry::{self, Category, Item, ItemType, Subtype, id};
use crate::stats::{Character, skill};
use crate::vitals::buff;
use crate::{PlayerId, Vec2, World, build};

pub const PICKAXE: &str = "Forager.Pickaxe";
pub const SHOVEL: &str = "Forager.Shovel";
const SWORD: &str = "Forager.Sword";
const BOW: &str = "Forager.Bow";
const AMULET: &str = "Forager.Amulet";
const BOOTS: &str = "Forager.Boots";
const GLOVES: &str = "Forager.Gloves";
const BACKPACK: &str = "Forager.Backpack";
const WALLET: &str = "Forager.Wallet";
const TOP_HAT: &str = "Forager.TopHat";
const OBLITERATOR: &str = "Forager.Obliterator";
const HAMMER: &str = "Forager.Hammer";
/// Its rod stays outdoors.
const NECRO_ROD: &str = "Forager.NecroRod";
/// What a new character wears; tiers of these categories count from them.
pub(crate) const STARTING_GEAR: [u16; 3] =
    [id::BASIC_PICKAXE, id::BASIC_BACKPACK, id::BASIC_WALLET];
/// Rod upgrades a save keeps locked until the rod of the category is owned.
const ROD_UPGRADES: [u16; 4] = [195, 196, 197, 198];
/// Items a new hotbar flags besides everything that can be put down.
const FLAGGED: [u16; 6] = [
    id::BOTTLE,
    id::BOTTLED_WATER,
    id::BOTTLED_FAIRY,
    id::LANDFILL,
    id::NUCLEAR_MACHINERY,
    id::ATOMIC_BOMB,
];
/// Items `FLAGGED_FROM..=FLAGGED_TO` are flagged too: bombs, food, potions, scrolls
/// and seeds.
const FLAGGED_FROM: u16 = 85;
const FLAGGED_TO: u16 = 110;
/// A hotbar takes no more items once this long.
const HOTBAR_PLACES: usize = 14;
/// What each tier of an amulet or wallet adds to the multiplier.
const TIER_BONUS: f32 = 0.25;
const TOP_HAT_BONUS: f32 = 0.5;
const GREEDY_BONUS: f32 = 0.25;
const BACKPACK_SLOTS: usize = 4;
const MOST_SLOTS: usize = 40;
/// Ticks each pair of gloves takes off a swing.
const GLOVES_TICKS: f32 = 2.7;
const BOOTS_GRIP: f32 = 0.015;
/// The first pairs of boots make walking this much faster, later ones add a step.
const FAST_BOOTS: u8 = 2;
const FAST_BOOTS_FACTOR: f32 = 1.25;
const BOOTS_STEP: f32 = 0.1;
const LIGHTHOUSE: &str = "objLighthouse";
const LIGHTHOUSE_RADIUS: f32 = 150.0;
const LOGISTICS_RANGE: f32 = 1.5;
/// What each lighthouse in range adds to what is found, of what is there so far.
const LIGHTHOUSE_BONUS: f32 = 0.5;

/// How many steps up its category an item is; zero for none and for what one starts
/// with.
pub(crate) fn tier(key: &str) -> u8 {
    let Some((item, category)) =
        registry::item_of(key).and_then(|item| Some((item, registry::category_of_item(item)?)))
    else {
        return 0;
    };
    let started = STARTING_GEAR
        .iter()
        .filter_map(|&number| registry::item_number(number))
        .any(|start| start.category == item.category);

    (u8::from(!started)..)
        .zip(category.items)
        .find(|&(_, &number)| number == item.number)
        .map_or(0, |(tier, _)| tier)
}

/// What the hotbar shows besides the gear it always does.
#[derive(Clone, Debug, PartialEq)]
pub struct Toolbar {
    /// Gear categories that take a place, in order, while something is in them.
    pub gear: Vec<String>,
    /// Items flagged to take a place while they are carried. A set: places go by the
    /// inventory's order.
    pub items: Vec<String>,
    /// What the player of the save had in hand.
    pub selected: u8,
}

impl Default for Toolbar {
    /// That of a new character.
    fn default() -> Self {
        let flagged = |item: &&Item| {
            FLAGGED.contains(&item.number)
                || (FLAGGED_FROM..=FLAGGED_TO).contains(&item.number)
                || matches!(item.subtype, Subtype::Structure | Subtype::Tile)
        };

        Self {
            gear: registry::categories()
                .iter()
                .filter(|category| category.hotbar)
                .map(|category| category.key.to_owned())
                .collect(),
            items: registry::items()
                .iter()
                .filter(flagged)
                .map(|item| item.key.to_owned())
                .collect(),
            selected: 0,
        }
    }
}

/// What something in hand does when the button is pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Pickaxe,
    /// With its tier, which sets how far and how much it digs.
    Shovel(u8),
    /// Food, a potion or a scroll, used up when pressed.
    Use,
    /// With its tier.
    Sword(u8),
    Bow(u8),
    /// Whether it was upgraded.
    Rod(RodKind, bool),
    Obliterator,
    /// Put down when pressed.
    Bomb,
    /// Mends the structure pointed at.
    Hammer,
    /// A floor, a structure or landfill, put down when pressed.
    Place,
    /// Used on what is pointed at when pressed.
    Apply,
    /// The fishing rod, cast or reeled in.
    Fishing,
    /// Nothing yet.
    Other,
}

fn worn<'a>(gear: &'a [(String, String)], category: &str) -> Option<&'a str> {
    gear.iter()
        .find(|(held, _)| held == category)
        .map(|(_, item)| item.as_str())
        .filter(|&item| item != NOTHING)
}

/// Where a hotbar is looked at, which leaves some things out of it.
#[derive(Clone, Copy)]
pub(crate) struct Surroundings<'a> {
    pub(crate) indoors: bool,
    pub(crate) void: bool,
    /// The hotbar as it was when it was locked, which nothing changes.
    pub(crate) locked: Option<&'a [String]>,
}

/// What the hotbar of somebody holds: the shown gear, then the flagged items in the
/// inventory's order.
fn hotbar<'a>(
    toolbar: &'a Toolbar,
    gear: &'a [(String, String)],
    inventory: &'a Inventory,
    Surroundings {
        indoors,
        void,
        locked,
    }: Surroundings<'a>,
) -> impl Iterator<Item = &'a str> {
    let shown = move |category: &&String| !(indoors && category.as_str() == NECRO_ROD);
    let geared = toolbar
        .gear
        .iter()
        .filter(shown)
        .filter_map(|category| worn(gear, category));
    let places = HOTBAR_PLACES.saturating_sub(geared.clone().count());
    let kept = move |item: &&str| {
        toolbar.items.iter().any(|flagged| flagged == item)
            && !(void && *item == registry::key(crate::void::BARRED_ITEM))
            && !(indoors
                && registry::item_of(item).is_some_and(|item| {
                    matches!(
                        item.subtype,
                        Subtype::Scroll | Subtype::Structure | Subtype::Tile | Subtype::Seed
                    )
                }))
    };
    let carried = inventory
        .slots
        .iter()
        .flatten()
        .map(|(item, _)| item.as_str())
        .filter(kept)
        .take(places);

    let open = locked.is_none();

    locked
        .into_iter()
        .flatten()
        .map(String::as_str)
        .chain(geared.chain(carried).filter(move |_| open))
}

/// The item at `selected`, or the last one once the hotbar has become shorter.
fn held<'a>(
    toolbar: &'a Toolbar,
    gear: &'a [(String, String)],
    inventory: &'a Inventory,
    around: Surroundings<'a>,
    selected: u8,
) -> Option<&'a str> {
    hotbar(toolbar, gear, inventory, around)
        .nth(usize::from(selected))
        .or_else(|| hotbar(toolbar, gear, inventory, around).last())
}

/// With an empty hotbar there is nothing in hand.
pub(crate) fn tool_in_hand(
    (toolbar, gear, inventory): (&Toolbar, &[(String, String)], &Inventory),
    around: Surroundings,
    selected: u8,
    character: &Character,
) -> Tool {
    match held(toolbar, gear, inventory, around, selected) {
        None => Tool::Other,
        item if item == worn(gear, PICKAXE) => Tool::Pickaxe,
        Some(item) if Some(item) == worn(gear, SHOVEL) => Tool::Shovel(tier(item)),
        Some(item) if Some(item) == worn(gear, SWORD) => Tool::Sword(tier(item)),
        Some(item) if Some(item) == worn(gear, BOW) => Tool::Bow(tier(item)),
        Some(item) if Some(item) == worn(gear, OBLITERATOR) => Tool::Obliterator,
        Some(item) if Some(item) == worn(gear, HAMMER) => Tool::Hammer,
        Some(BOMB | EMP) => Tool::Bomb,
        Some(item) if item == registry::key(id::ATOMIC_BOMB) => Tool::Bomb,
        Some(item) if item == registry::key(id::FISHING_ROD) => Tool::Fishing,
        Some(item) if crate::apply::aimed_item(item) => Tool::Apply,
        Some(item) if build::placeable(item) => Tool::Place,
        Some(item) if is_consumable(item, character) => Tool::Use,
        Some(item) => RodKind::ALL
            .into_iter()
            .find(|rod| worn(gear, rod.category()) == Some(item))
            .map_or(Tool::Other, |rod| Tool::Rod(rod, item == rod.upgrade())),
    }
}

impl World {
    pub const fn toolbar(&self) -> &Toolbar {
        &self.toolbar
    }

    pub fn set_toolbar(&mut self, toolbar: Toolbar) {
        self.toolbar = toolbar;
    }

    pub(crate) fn surroundings(&self, at: Vec2) -> Surroundings<'_> {
        Surroundings {
            indoors: !self.outdoors(at),
            void: self.in_void(),
            locked: self.locked_bar.as_deref(),
        }
    }

    pub const fn toolbar_locked(&self) -> bool {
        self.locked_bar.is_some()
    }

    /// What a locked hotbar shows.
    pub fn locked_bar(&self) -> Option<&[String]> {
        self.locked_bar.as_deref()
    }

    /// The box "lock toolbar": what the hotbar holds now stays, whatever is picked
    /// up, used up or flagged.
    pub fn lock_toolbar(&mut self, lock: bool) {
        if lock == self.toolbar_locked() {
            return;
        }

        // The save's player stands outdoors, where nothing is left out.
        let bar = lock.then(|| {
            let around = Surroundings {
                indoors: false,
                void: self.in_void(),
                locked: None,
            };

            hotbar(&self.toolbar, &self.gear, &self.inventory, around)
                .map(str::to_owned)
                .collect()
        });

        self.set_locked_bar(bar);
        self.report_bar();
    }

    /// For a mirror, which is told what is locked.
    pub fn set_locked_bar(&mut self, bar: Option<Vec<String>>) {
        self.locked_bar = bar;
    }

    /// The box of a gear category: whether it takes a place of the hotbar.
    pub fn toggle_gear(&mut self, category: &str) {
        let allowed = (0..=u8::MAX)
            .map_while(registry::category_number)
            .any(|known| known.key == category && known.hotbar);

        if !allowed {
            return;
        }

        match self.toolbar.gear.iter().position(|shown| shown == category) {
            Some(place) => {
                self.toolbar.gear.remove(place);
            }
            None => self.toolbar.gear.push(category.to_owned()),
        }

        self.report_bar();
    }

    fn report_bar(&mut self) {
        self.changes.push(Change::Bar(
            self.toolbar.gear.clone(),
            self.locked_bar.clone(),
        ));
    }

    /// What the hotbar of somebody standing at `at` holds, in order.
    pub fn hotbar(&self, at: Vec2) -> impl Iterator<Item = &str> {
        hotbar(
            &self.toolbar,
            &self.gear,
            &self.inventory,
            self.surroundings(at),
        )
    }

    /// Takes the item at this place of the hotbar in hand. Places beyond its end are
    /// ignored.
    pub fn select(&mut self, id: PlayerId, slot: u8) {
        let Some(at) = self.players.get(&id).map(|player| player.position) else {
            return;
        };

        if self.hotbar(at).nth(usize::from(slot)).is_some() {
            self.restore_selection(id, slot);
        }
    }

    /// As [`World::select`], for what was already so elsewhere: in the save or at the
    /// host.
    pub fn restore_selection(&mut self, id: PlayerId, slot: u8) {
        if let Some(player) = self.players.get_mut(&id) {
            player.selected = slot;
        }
    }

    pub fn held_item(&self, at: Vec2, selected: u8) -> Option<&str> {
        held(
            &self.toolbar,
            &self.gear,
            &self.inventory,
            self.surroundings(at),
            selected,
        )
    }

    pub fn tool_for(&self, at: Vec2, selected: u8) -> Tool {
        tool_in_hand(
            (&self.toolbar, &self.gear, &self.inventory),
            self.surroundings(at),
            selected,
            &self.character,
        )
    }

    /// What is worn in a gear category.
    pub fn worn(&self, category: &str) -> Option<&str> {
        worn(&self.gear, category)
    }

    /// The piece of a category that can be crafted now: the one after what is worn.
    pub(crate) fn next_gear(&self, category: &Category) -> Option<&'static Item> {
        let next = match self.worn(category.key) {
            None => category.items.first(),
            Some(worn) => {
                let worn = registry::item_of(worn)?.number;
                let place = category.items.iter().position(|&item| item == worn)?;

                category.items.get(place + 1)
            }
        };

        next.and_then(|&number| registry::item_number(number))
    }

    /// What loading a save unlocks: the upgrade of every rod that is owned.
    pub fn unlock_rod_upgrades(&mut self) {
        for number in ROD_UPGRADES {
            let owned = registry::item_number(number)
                .and_then(registry::category_of_item)
                .is_some_and(|category| self.owns(category.key));

            if owned {
                self.character.locked.remove(&number);
            }
        }
    }

    /// What stacks found at `at` are multiplied by: the amulet, then each lighthouse,
    /// then the lucky buff.
    pub(crate) fn drop_multiplier(&self, at: Vec2) -> f32 {
        let radius = if self.character.has(skill::LOGISTICS) {
            LIGHTHOUSE_RADIUS * LOGISTICS_RANGE
        } else {
            LIGHTHOUSE_RADIUS
        };

        let lighthouses = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == LIGHTHOUSE && object.position.distance(at) <= radius)
            .map(|_| 1.0 + LIGHTHOUSE_BONUS)
            .product::<f32>();

        self.unlit_multiplier() * lighthouses
    }

    /// As [`World::drop_multiplier`], for what lighthouses do not add to.
    pub(crate) fn unlit_multiplier(&self) -> f32 {
        let amulet = self.worn(AMULET).map_or(0, tier);

        (1.0 + TIER_BONUS * f32::from(amulet)) * self.buff_multiplier()
    }

    /// Whether the gear `number` or a better one of its category is worn by a
    /// player who has that category's tool in hand. Perks build up upwards.
    pub(crate) fn owns_obliterator(&self) -> bool {
        self.worn(OBLITERATOR).is_some()
    }

    pub(crate) fn has_gear(&self, id: PlayerId, number: u16) -> bool {
        let Some(wanted) = registry::item_number(number) else {
            return false;
        };
        let Some(worn) =
            registry::category_of_item(wanted).and_then(|category| self.worn(category.key))
        else {
            return false;
        };
        let held = self
            .players
            .get(&id)
            .and_then(|player| self.held_item(player.position, player.selected));

        held == Some(worn) && tier(worn) >= tier(wanted.key)
    }

    /// What coins that are picked up are multiplied by.
    pub(crate) fn coin_multiplier(&self) -> f64 {
        let wallet = self.worn(WALLET).map_or(0, tier);
        let hat = self.worn(TOP_HAT).map_or(0.0, |_| TOP_HAT_BONUS);

        let greedy = if self.has_buff(buff::GREEDY) {
            GREEDY_BONUS
        } else {
            0.0
        };

        f64::from(1.0 + TIER_BONUS * f32::from(wallet) + hat + greedy)
    }

    /// Puts a piece of gear on and applies what that changes once and for good.
    pub(crate) fn wear(&mut self, category: &str, item: &str) {
        self.set_gear(category, item);

        match category {
            BACKPACK => {
                let slots = self.inventory.slots.len();

                self.inventory
                    .slots
                    .resize(slots.max((slots + BACKPACK_SLOTS).min(MOST_SLOTS)), None);
            }
            BOOTS => {
                let fast = tier(item) <= FAST_BOOTS;
                let character = &mut self.character;

                if fast {
                    character.max_speed *= FAST_BOOTS_FACTOR;
                } else {
                    character.max_speed += BOOTS_STEP;
                }

                character.acceleration += BOOTS_GRIP;
                character.friction += BOOTS_GRIP;
            }
            GLOVES => self.character.attack_ticks -= GLOVES_TICKS,
            _ => {}
        }
    }

    /// Puts on a piece of gear that was picked up; `false` if the item is none.
    pub(crate) fn equip(&mut self, item: &str) -> bool {
        let Some(category) = registry::item_of(item)
            .filter(|item| item.kind == ItemType::Gear)
            .and_then(registry::category_of_item)
        else {
            return false;
        };

        self.wear(category.key, item);
        self.changes
            .push(Change::Equipped(category.key.to_owned(), item.to_owned()));

        self.feat_equipped(item);

        if category.key == BACKPACK {
            self.changes.push(Change::Inventory(self.inventory.clone()));
        }

        true
    }
}
