//! Gear: what follows what, what wearing it changes, and the hotbar it is held from.
//! Items, costs and effects are those of Forager 4.1.9.

use crate::combat::{BOMB, RodKind};
use crate::consume::is_consumable;
use crate::craft::{NOTHING, Recipe, recipe};
use crate::gather::{Change, Inventory};
use crate::stats::Character;
use crate::vitals::buff;
use crate::{PlayerId, World};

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
const HAMMER: &str = "Forager.Hammer";
const FISHING_ROD: &str = "Forager.FishingRod";
const OBLITERATOR: &str = "Forager.Obliterator";

/// What every gear recipe takes, whatever its tier.
const GEAR_SECONDS: u16 = 120;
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
const FAST_BOOTS: [&str; 2] = ["Forager.slimeboots", "Forager.goldenboots"];
const FAST_BOOTS_FACTOR: f32 = 1.25;
const BOOTS_STEP: f32 = 0.1;

/// The upgrades of one category, in the only order they can be crafted in. What a
/// character starts with is not among them.
pub struct Ladder {
    pub category: &'static str,
    pub tiers: &'static [Recipe],
}

impl Ladder {
    /// How many upgrades up `item` is; zero for none and for what one starts with.
    pub fn tier(&self, item: &str) -> u8 {
        (1..)
            .zip(self.tiers)
            .find(|(_, tier)| tier.item == item)
            .map_or(0, |(number, _)| number)
    }

    /// What can be crafted while `item` is worn.
    pub fn next(&self, item: &str) -> Option<&'static Recipe> {
        self.tiers.get(usize::from(self.tier(item)))
    }
}

const fn tier(
    number: u16,
    item: &'static str,
    ingredients: &'static [(&'static str, u32)],
) -> Recipe {
    recipe(number, item, GEAR_SECONDS, ingredients)
}

const IRON: &str = "Forager.ironingot";
const GOLD: &str = "Forager.goldingot";
const STEEL: &str = "Forager.steel";
const ROYAL: &str = "Forager.royalsteel";
const VOID: &str = "Forager.voidsteel";
const COSMIC: &str = "Forager.cosmicsteel";
const NUCLEAR: &str = "Forager.nuclearmachinery";
const ELECTRONICS: &str = "Forager.electronics";
const WOOD: &str = "Forager.wood";
const JELLY: &str = "Forager.jelly";
const THREAD: &str = "Forager.thread";
const LEATHER: &str = "Forager.leather";
const GLASS: &str = "Forager.glass";
const BRICK: &str = "Forager.brick";
const CLOTHING: &str = "Forager.royalclothing";
const FIBERGLASS: &str = "Forager.fiberglass";
const PLASTIC: &str = "Forager.plastic";
const FLOWER: &str = "Forager.flower";
const NIGHTSHADE: &str = "Forager.nightshade";
const LAVENDER: &str = "Forager.lavender";
const CINDERBLOOM: &str = "Forager.cinderbloom";
const VOIDROSE: &str = "Forager.voidrose";
const VOIDSTONE: &str = "Forager.voidstone";
const CRYSTAL: &str = "Forager.crystal";
const SKULL: &str = "Forager.greatskull";
const HORN: &str = "Forager.demonhorn";
const GEM: &str = "Forager.legendarygem";
const STAR: &str = "Forager.starfragment";
const SLUDGE: &str = "Forager.toxicsludge";
const TORCHBUG: &str = "Forager.bottledtorchbug";
const BEETLE: &str = "Forager.bottledbeetle";
const BUTTERFLY: &str = "Forager.bottledbutterfly";
const DEATHMOTH: &str = "Forager.bottleddeathmoth";

pub(crate) const PICKAXES: Ladder = Ladder {
    category: PICKAXE,
    tiers: &[
        tier(
            115,
            "Forager.slimepickaxe",
            &[(IRON, 15), (TORCHBUG, 4), (JELLY, 20)],
        ),
        tier(
            116,
            "Forager.goldenpickaxe",
            &[(GOLD, 25), (BEETLE, 5), (IRON, 20)],
        ),
        tier(
            117,
            "Forager.skullpickaxe",
            &[(STEEL, 15), (TORCHBUG, 5), (SKULL, 5)],
        ),
        tier(
            118,
            "Forager.crystalpickaxe",
            &[(ROYAL, 10), (BUTTERFLY, 5), (CRYSTAL, 10)],
        ),
        tier(
            119,
            "Forager.demonpickaxe",
            &[(ELECTRONICS, 10), (DEATHMOTH, 5), (HORN, 20)],
        ),
        tier(281, "Forager.voidpickaxe", &[(VOID, 10), (DEATHMOTH, 5)]),
        tier(
            282,
            "Forager.cosmicpickaxe",
            &[(COSMIC, 10), (DEATHMOTH, 5)],
        ),
        tier(
            303,
            "Forager.nuclearpickaxe",
            &[(NUCLEAR, 10), ("Forager.uranium", 50)],
        ),
    ],
};

pub(crate) const SHOVELS: Ladder = Ladder {
    category: SHOVEL,
    tiers: &[
        tier(120, "Forager.basicshovel", &[(IRON, 20), (WOOD, 20)]),
        tier(
            187,
            "Forager.watershovel",
            &[(IRON, 30), (NIGHTSHADE, 5), ("Forager.bottledwater", 1)],
        ),
        tier(188, "Forager.nomad'sshovel", &[(STEEL, 20), (LAVENDER, 5)]),
        tier(189, "Forager.royalshovel", &[(ROYAL, 10), (CINDERBLOOM, 5)]),
        tier(
            190,
            "Forager.roboticshovel",
            &[(ELECTRONICS, 10), (VOIDROSE, 5), (PLASTIC, 5)],
        ),
    ],
};

pub(crate) const SWORDS: Ladder = Ladder {
    category: SWORD,
    tiers: &[
        tier(121, "Forager.slimesword", &[(IRON, 20), (JELLY, 20)]),
        tier(122, "Forager.goldensword", &[(GOLD, 20), (LEATHER, 10)]),
        tier(123, "Forager.skullsword", &[(STEEL, 15), (SKULL, 5)]),
        tier(124, "Forager.crystalsword", &[(ROYAL, 10), (CRYSTAL, 10)]),
        tier(125, "Forager.demonsword", &[(ELECTRONICS, 10), (HORN, 30)]),
        tier(
            283,
            "Forager.voidsword",
            &[(VOID, 15), ("Forager.kraken'seye", 10)],
        ),
        tier(284, "Forager.cosmicsword", &[(COSMIC, 15), (GEM, 15)]),
        tier(304, "Forager.nuclearsword", &[(NUCLEAR, 15), (SLUDGE, 30)]),
    ],
};

pub(crate) const BOWS: Ladder = Ladder {
    category: BOW,
    tiers: &[
        tier(
            126,
            "Forager.slimebow",
            &[(IRON, 15), (WOOD, 25), (JELLY, 25)],
        ),
        tier(
            127,
            "Forager.goldenbow",
            &[(GOLD, 25), (BRICK, 25), (THREAD, 25)],
        ),
        tier(
            128,
            "Forager.skullbow",
            &[(STEEL, 20), (GLASS, 20), (SKULL, 10)],
        ),
        tier(129, "Forager.crystalbow", &[(ROYAL, 25), (CRYSTAL, 50)]),
        tier(
            285,
            "Forager.demonbow",
            &[(ELECTRONICS, 20), ("Forager.obsidian", 20), (HORN, 20)],
        ),
        tier(286, "Forager.voidbow", &[(VOID, 20), (VOIDSTONE, 20)]),
        tier(287, "Forager.cosmicbow", &[(COSMIC, 15), (STAR, 5)]),
        tier(305, "Forager.nuclearbow", &[(NUCLEAR, 15), (STAR, 10)]),
    ],
};

pub(crate) const AMULETS: Ladder = Ladder {
    category: AMULET,
    tiers: &[
        tier(
            130,
            "Forager.slimeamulet",
            &[(IRON, 15), ("Forager.emerald", 2)],
        ),
        tier(
            131,
            "Forager.goldenamulet",
            &[(GOLD, 25), ("Forager.topaz", 2)],
        ),
        tier(
            132,
            "Forager.skullamulet",
            &[(STEEL, 25), ("Forager.amethyst", 2)],
        ),
        tier(
            133,
            "Forager.crystalamulet",
            &[(ROYAL, 15), ("Forager.frozenrelic", 1)],
        ),
        tier(
            134,
            "Forager.demonamulet",
            &[(ELECTRONICS, 15), ("Forager.fossil", 1)],
        ),
        tier(
            298,
            "Forager.voidamulet",
            &[(VOID, 10), ("Forager.kapala", 1)],
        ),
        tier(299, "Forager.cosmicamulet", &[(COSMIC, 10), (GEM, 5)]),
        tier(
            310,
            "Forager.nuclearamulet",
            &[(NUCLEAR, 10), ("Forager.nuclearfuelcell", 5)],
        ),
    ],
};

pub(crate) const HAMMERS: Ladder = Ladder {
    category: HAMMER,
    tiers: &[tier(279, "Forager.hammer", &[(IRON, 10), (WOOD, 10)])],
};

pub(crate) const FISHING_RODS: Ladder = Ladder {
    category: FISHING_ROD,
    tiers: &[tier(280, "Forager.fishingrod", &[(STEEL, 5), (THREAD, 10)])],
};

pub(crate) const GLOVE_PAIRS: Ladder = Ladder {
    category: GLOVES,
    tiers: &[
        tier(
            139,
            "Forager.slimegloves",
            &[(THREAD, 30), (JELLY, 30), (FLOWER, 15)],
        ),
        tier(
            140,
            "Forager.goldengloves",
            &[(GLASS, 30), (GOLD, 20), ("Forager.wheat", 15)],
        ),
        tier(
            141,
            "Forager.skullgloves",
            &[(LEATHER, 30), (SKULL, 30), (NIGHTSHADE, 15)],
        ),
        tier(
            142,
            "Forager.crystalgloves",
            &[(CLOTHING, 15), (CRYSTAL, 30), (LAVENDER, 15)],
        ),
        tier(
            290,
            "Forager.demongloves",
            &[(FIBERGLASS, 15), (HORN, 30), (CINDERBLOOM, 15)],
        ),
        tier(
            291,
            "Forager.voidgloves",
            &[
                (FIBERGLASS, 15),
                ("Forager.kraken'seye", 30),
                (VOIDROSE, 15),
            ],
        ),
        tier(
            292,
            "Forager.cosmicgloves",
            &[(COSMIC, 10), (FIBERGLASS, 15), (GEM, 5)],
        ),
        tier(
            307,
            "Forager.nucleargloves",
            &[(NUCLEAR, 5), (FIBERGLASS, 10), (SLUDGE, 20)],
        ),
    ],
};

pub(crate) const BOOT_PAIRS: Ladder = Ladder {
    category: BOOTS,
    tiers: &[
        tier(
            135,
            "Forager.slimeboots",
            &[(THREAD, 20), (WOOD, 20), (JELLY, 20)],
        ),
        tier(
            136,
            "Forager.goldenboots",
            &[(GLASS, 20), (BRICK, 20), (GOLD, 15)],
        ),
        tier(
            137,
            "Forager.skullboots",
            &[(LEATHER, 20), (GLASS, 20), (SKULL, 20)],
        ),
        tier(
            138,
            "Forager.crystalboots",
            &[(CLOTHING, 10), (CRYSTAL, 20), (NIGHTSHADE, 20)],
        ),
        tier(
            293,
            "Forager.demonboots",
            &[
                (FIBERGLASS, 10),
                ("Forager.obsidian", 30),
                (CINDERBLOOM, 30),
            ],
        ),
        tier(
            294,
            "Forager.voidboots",
            &[(FIBERGLASS, 15), (VOIDSTONE, 30), (VOIDROSE, 30)],
        ),
        tier(
            295,
            "Forager.cosmicboots",
            &[(COSMIC, 5), (FIBERGLASS, 10), (STAR, 5)],
        ),
        tier(
            308,
            "Forager.nuclearboots",
            &[(NUCLEAR, 5), (FIBERGLASS, 10), (STAR, 10)],
        ),
    ],
};

pub(crate) const BACKPACKS: Ladder = Ladder {
    category: BACKPACK,
    tiers: &[
        tier(149, "Forager.smallbackpack", &[(THREAD, 10), (FLOWER, 10)]),
        tier(
            150,
            "Forager.mediumbackpack",
            &[(LEATHER, 20), (TORCHBUG, 5)],
        ),
        tier(151, "Forager.bigbackpack", &[(CLOTHING, 5), (BEETLE, 5)]),
        tier(152, "Forager.hugebackpack", &[(PLASTIC, 5), (BUTTERFLY, 5)]),
        tier(
            153,
            "Forager.tycoonbackpack",
            &[(FIBERGLASS, 5), (DEATHMOTH, 5)],
        ),
    ],
};

pub(crate) const WALLETS: Ladder = Ladder {
    category: WALLET,
    tiers: &[
        tier(155, "Forager.slimewallet", &[(THREAD, 30), (GOLD, 10)]),
        tier(
            156,
            "Forager.goldenwallet",
            &[(GLASS, 20), ("Forager.topaz", 5)],
        ),
        tier(
            157,
            "Forager.skullwallet",
            &[(LEATHER, 20), ("Forager.kapala", 1), ("Forager.bone", 30)],
        ),
        tier(
            158,
            "Forager.crystalwallet",
            &[(CLOTHING, 15), (STAR, 1), (CRYSTAL, 30)],
        ),
        tier(
            159,
            "Forager.demonwallet",
            &[(PLASTIC, 15), ("Forager.goldenegg", 1), (HORN, 30)],
        ),
        tier(
            288,
            "Forager.voidwallet",
            &[(FIBERGLASS, 15), (VOIDSTONE, 15), (GEM, 5)],
        ),
        tier(
            289,
            "Forager.cosmicwallet",
            &[(COSMIC, 5), (FIBERGLASS, 10), (GEM, 5)],
        ),
        tier(
            306,
            "Forager.nuclearwallet",
            &[(NUCLEAR, 5), (FIBERGLASS, 10), (SLUDGE, 20)],
        ),
    ],
};

const LADDERS: [&Ladder; 11] = [
    &PICKAXES,
    &SHOVELS,
    &SWORDS,
    &BOWS,
    &AMULETS,
    &HAMMERS,
    &FISHING_RODS,
    &GLOVE_PAIRS,
    &BOOT_PAIRS,
    &BACKPACKS,
    &WALLETS,
];

/// The ladder an item is a step of, if it is gear that can be crafted.
pub(crate) fn ladder_of(item: &str) -> Option<&'static Ladder> {
    LADDERS.into_iter().find(|ladder| ladder.tier(item) > 0)
}

/// What the players see in their hotbar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Toolbar {
    /// Gear categories that take a place, in order, while something is in them.
    pub gear: Vec<String>,
    /// Items that take a place while they are carried, in order.
    pub items: Vec<String>,
    /// What the player of the save had in hand.
    pub selected: u8,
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
    /// Nothing yet.
    Other,
}

fn worn<'a>(gear: &'a [(String, String)], category: &str) -> Option<&'a str> {
    gear.iter()
        .find(|(held, _)| held == category)
        .map(|(_, item)| item.as_str())
        .filter(|&item| item != NOTHING)
}

fn hotbar<'a>(
    toolbar: &'a Toolbar,
    gear: &'a [(String, String)],
    inventory: &'a Inventory,
) -> impl Iterator<Item = &'a str> {
    let carried = |item: &&String| {
        inventory
            .slots
            .iter()
            .flatten()
            .any(|(held, _)| held == *item)
    };

    toolbar
        .gear
        .iter()
        .filter_map(|category| worn(gear, category))
        .chain(toolbar.items.iter().filter(carried).map(String::as_str))
}

/// The item at `selected`, or the last one once the hotbar has become shorter.
fn held<'a>(
    toolbar: &'a Toolbar,
    gear: &'a [(String, String)],
    inventory: &'a Inventory,
    selected: u8,
) -> Option<&'a str> {
    hotbar(toolbar, gear, inventory)
        .nth(usize::from(selected))
        .or_else(|| hotbar(toolbar, gear, inventory).last())
}

/// With an empty hotbar there is nothing to choose, and the pickaxe is in hand.
pub(crate) fn tool_in_hand(
    toolbar: &Toolbar,
    gear: &[(String, String)],
    inventory: &Inventory,
    selected: u8,
    character: &Character,
) -> Tool {
    match held(toolbar, gear, inventory, selected) {
        None => Tool::Pickaxe,
        item if item == worn(gear, PICKAXE) => Tool::Pickaxe,
        Some(item) if Some(item) == worn(gear, SHOVEL) => Tool::Shovel(SHOVELS.tier(item)),
        Some(item) if Some(item) == worn(gear, SWORD) => Tool::Sword(SWORDS.tier(item)),
        Some(item) if Some(item) == worn(gear, BOW) => Tool::Bow(BOWS.tier(item)),
        Some(item) if Some(item) == worn(gear, OBLITERATOR) => Tool::Obliterator,
        Some(BOMB) => Tool::Bomb,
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

    /// What the hotbar holds, in order.
    pub fn hotbar(&self) -> impl Iterator<Item = &str> {
        hotbar(&self.toolbar, &self.gear, &self.inventory)
    }

    /// Takes the item at this place of the hotbar in hand. Places beyond its end are
    /// ignored.
    pub fn select(&mut self, id: PlayerId, slot: u8) {
        if self.hotbar().nth(usize::from(slot)).is_some()
            && let Some(player) = self.players.get_mut(&id)
        {
            player.selected = slot;
        }
    }

    /// As [`World::select`], for what was already so elsewhere: in the save or at the
    /// host.
    pub fn restore_selection(&mut self, id: PlayerId, slot: u8) {
        if let Some(player) = self.players.get_mut(&id) {
            player.selected = slot;
        }
    }

    pub fn held_item(&self, selected: u8) -> Option<&str> {
        held(&self.toolbar, &self.gear, &self.inventory, selected)
    }

    pub fn tool_for(&self, selected: u8) -> Tool {
        tool_in_hand(
            &self.toolbar,
            &self.gear,
            &self.inventory,
            selected,
            &self.character,
        )
    }

    /// What is worn in a gear category.
    pub fn worn(&self, category: &str) -> Option<&str> {
        worn(&self.gear, category)
    }

    /// What gathered stacks are multiplied by.
    pub(crate) fn drop_multiplier(&self) -> f32 {
        let amulet = self.worn(AMULET).map_or(0, |item| AMULETS.tier(item));

        (1.0 + TIER_BONUS * f32::from(amulet)) * self.buff_multiplier()
    }

    /// What coins that are picked up are multiplied by.
    pub(crate) fn coin_multiplier(&self) -> f64 {
        let wallet = self.worn(WALLET).map_or(0, |item| WALLETS.tier(item));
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
                let character = &mut self.character;

                if FAST_BOOTS.contains(&item) {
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

    pub(crate) fn equip(&mut self, category: &str, item: &str) {
        self.wear(category, item);
        self.changes
            .push(Change::Equipped(category.to_owned(), item.to_owned()));

        if category == BACKPACK {
            self.changes.push(Change::Inventory(self.inventory.clone()));
        }
    }
}
