//! Items used on what is pointed at, and what using things that stand about does.
//! Amounts are those of Forager 4.1.9.

use crate::story::feat;
use glam::{Vec2, vec2};

use crate::gather::{Change, pointed};
use crate::husbandry::MILK;
use crate::map::{Kind, Object, TILE, cell};
use crate::registry::{self, id};
use crate::{PlayerId, Sfx, TICKS_PER_SECOND, World};

const DUMMY: &str = "objDummy";
const RAINBOW_OBJECT: &str = "objRainbow";
const LURE: &str = "objLure";
/// Things a dye or bottled rainbow leaves alone.
const UNPAINTABLE: [&str; 7] = [
    "objMuseum",
    "objDruidTree",
    "objSpaceTower",
    "objAncientTombEntrance",
    "objSkullMazeEntrance",
    "objCrystalCaveEntrance",
    "objFireTempleEntrance",
];
const ANIMAL_FEED: u16 = 87;
const BOTTLED_RAINBOW: u16 = 109;
const SPIRIT_ORB: u16 = 192;
/// The dyes and their colours, already paled; the remover has none.
const DYES: [(u16, u32); 11] = [
    (220, rgb(70, 112, 230)),
    (221, rgb(97, 218, 207)),
    (222, rgb(139, 208, 74)),
    (223, rgb(57, 133, 90)),
    (224, rgb(255, 251, 125)),
    (225, rgb(246, 110, 79)),
    (226, rgb(218, 57, 77)),
    (227, rgb(239, 111, 158)),
    (228, rgb(105, 82, 183)),
    (229, rgb(162, 144, 159)),
    (230, rgb(34, 32, 52)),
];
const REMOVER: u16 = 231;
/// How far towards white a dye is paled.
const PALING: f32 = 0.15;
const RAINBOW_TICKS: u32 = 300 * TICKS_PER_SECOND as u32;
const ACT_ENERGY: f32 = 0.35;
const OBLITERATE_TICKS: f32 = 15.0;
/// An orb's offers.
const MOST_HEARTS: u8 = 18;
const MOST_ENERGY: f32 = 216.0;
const ORB_ENERGY: f32 = 24.0;
const ORB_WRATH: f32 = 0.25;
const ORB_LEVEL_CAP: u32 = 65;
const LEVEL_GROWTH: f32 = 1.2;
const ATOMIC_HEIGHT: f32 = 320.0;
const ATOMIC_FALL: f32 = 5.0;
const ATOMIC_RADIUS: f32 = 360.0;
const ATOMIC_HARM: f32 = 100.0;
const ATOMIC_BURN: u16 = 240;

const fn rgb(red: u8, green: u8, blue: u8) -> u32 {
    paled(red) | paled(green) << 8 | paled(blue) << 16
}

const fn paled(channel: u8) -> u32 {
    (channel as f32 + (255.0 - channel as f32) * PALING) as u32
}

/// What an orb can be spent on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orb {
    Heart,
    Stamina,
    Wrath,
    Level,
}

impl Orb {
    pub const ALL: [Self; 4] = [Self::Heart, Self::Stamina, Self::Wrath, Self::Level];
}

/// Items that are used on what is pointed at, which the hotbar puts in hand as such.
pub(crate) fn aimed_item(item: &str) -> bool {
    registry::item_of(item).is_some_and(|item| {
        crate::farming::plant_of(item.key).is_some()
            || [
                id::BOTTLE,
                ANIMAL_FEED,
                BOTTLED_RAINBOW,
                id::NUCLEAR_MACHINERY,
                id::BOTTLED_WATER,
                REMOVER,
            ]
            .contains(&item.number)
            || DYES.iter().any(|&(dye, _)| dye == item.number)
    })
}

impl World {
    /// What of the map is pointed at: creatures before anything else.
    fn pointed_object(&self, from: Vec2, aim: Vec2) -> Option<u32> {
        let centre = from + self.middle;

        self.map
            .objects()
            .iter()
            .filter(|object| object.kind != Kind::Other || !object.hidden)
            .filter(|object| pointed(object.area(), centre, aim))
            .min_by_key(|object| {
                let creature =
                    crate::build::is_creature(&object.name) || object.name == crate::husbandry::PET;

                (u8::from(!creature), u8::from(object.kind == Kind::Plant))
            })
            .map(|object| object.id)
    }

    /// Uses the item in hand on what is pointed at.
    pub(crate) fn apply_item(&mut self, player: PlayerId, from: Vec2, aim: Vec2, item: &str) {
        let Some(number) = registry::item_of(item).map(|item| item.number) else {
            return;
        };

        if crate::farming::plant_of(item).is_some() {
            self.plant_seed(player, from, aim, item);

            return;
        }

        if number == id::BOTTLED_WATER {
            self.use_water(from, aim, item);

            return;
        }

        let target = self.pointed_object(from, aim);

        match number {
            id::BOTTLE => self.use_bottle(player, from, aim, target, item),
            ANIMAL_FEED => {
                if let Some(target) = target
                    && self.stock(item) > 0
                    && self.feed(player, target)
                {
                    self.use_up(item);
                    self.report_inventory();
                }
            }
            id::NUCLEAR_MACHINERY => {
                if let Some(target) = target
                    && self.stock(item) > 0
                    && self.upgrade(player, target)
                {
                    self.use_up(item);
                    self.report_inventory();
                }
            }
            _ => self.paint(player, from, target, number, item),
        }
    }

    fn use_bottle(
        &mut self,
        player: PlayerId,
        from: Vec2,
        aim: Vec2,
        target: Option<u32>,
        item: &str,
    ) {
        if self.stock(item) == 0 {
            return;
        }

        let filled = target.and_then(|target| self.bottle_creature(player, target));
        let filled = filled.or_else(|| {
            let centre = from + self.middle;

            if centre.distance(aim) > crate::REACH {
                return None;
            }

            let full = if !self.map.tiles().is_empty() && !self.map.walkable(aim) {
                id::BOTTLED_WATER
            } else if target.is_some_and(|target| {
                self.map
                    .objects()
                    .iter()
                    .any(|object| object.id == target && object.name == RAINBOW_OBJECT)
            }) {
                BOTTLED_RAINBOW
            } else {
                return None;
            };

            self.tire_of(player, ACT_ENERGY);

            Some(full)
        });

        if let Some(full) = filled
            && self.use_up(item)
        {
            self.sound(match full {
                id::BOTTLED_WATER | BOTTLED_RAINBOW => Sfx::Liquid,
                MILK => Sfx::CowMilked,
                _ => Sfx::Critter,
            });

            // Milking is a pour and a pleased cow.
            if full == MILK {
                self.sound(Sfx::Liquid);
            }

            self.give(full, from);
        }
    }

    /// A dye or bottled rainbow on a thing or a creature.
    fn paint(
        &mut self,
        player: PlayerId,
        from: Vec2,
        target: Option<u32>,
        number: u16,
        item: &str,
    ) {
        let Some(target) = target.filter(|&target| {
            self.map
                .objects()
                .iter()
                .any(|object| object.id == target && !UNPAINTABLE.contains(&object.name.as_str()))
        }) else {
            return;
        };

        if self.stock(item) == 0 {
            return;
        }

        let colour = DYES
            .iter()
            .find(|&&(dye, _)| dye == number)
            .map(|&(_, colour)| colour);

        self.tire_of(player, ACT_ENERGY);
        self.sound(if number == REMOVER {
            Sfx::Unpaint
        } else {
            Sfx::Water
        });

        match number {
            BOTTLED_RAINBOW => {
                self.maintain(target, |upkeep| upkeep.rainbow = RAINBOW_TICKS);
                self.feat_done(feat::RAINBOW);
            }
            REMOVER => {
                self.maintain(target, |upkeep| {
                    upkeep.dye = None;
                    upkeep.rainbow = 0;
                });

                return;
            }
            _ => {
                if colour.is_none() {
                    return;
                }

                self.maintain(target, |upkeep| upkeep.dye = colour);
            }
        }

        if self.use_up(item) {
            self.give(id::BOTTLE, from);
        }
    }

    /// A dummy is taken down and becomes its item again.
    pub(crate) fn take_dummy(&mut self, target: u32) -> bool {
        let Some(object) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == target && object.name == DUMMY)
        else {
            return false;
        };
        let at = object.position;
        let Some(item) = object.structure.and_then(|number| {
            registry::items()
                .iter()
                .find(|item| item.structure == Some(number))
        }) else {
            return false;
        };

        self.remove_object(target);
        self.buildings.remove(&target);
        self.drop_item(item.key.to_owned(), 1, at);

        true
    }

    /// Takes up the ground under an obliterator pointed at land with nothing to
    /// select, no creature and no player on it, which gives landfill. Dirt, dig
    /// spots and floors there go with it. Says whether it did.
    pub(crate) fn unfill(&mut self, player: PlayerId, from: Vec2, aim: Vec2) -> bool {
        let at = cell(aim);
        let centre = (at.as_vec2() + 0.5) * TILE;
        let tile = crate::Area {
            min: at.as_vec2() * TILE,
            max: (at.as_vec2() + 1.0) * TILE,
        };
        // Enemies do not keep the ground there; only what is friendly does.
        let lived_on = self.map.objects().iter().any(|object| {
            (crate::build::is_creature(&object.name) || object.name == crate::husbandry::PET)
                && object.area().overlaps(tile)
        });
        let selected = self.pointed_object(from, aim).is_some_and(|id| {
            self.map
                .objects()
                .iter()
                .any(|object| object.id == id && object.name != crate::DIG_SPOT)
        });

        if !self.outdoors(from)
            || (from + self.middle).distance(aim) > crate::REACH
            || self.map.tiles().is_empty()
            || self.map.tile_at(at).ground == 0
            || self.map.bridged(at)
            || lived_on
            || selected
            || self
                .players
                .values()
                .any(|player| cell(player.position + self.middle) == at)
        {
            return false;
        }

        let spots: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == crate::DIG_SPOT && object.area().overlaps(tile))
            .map(|object| object.id)
            .collect();

        for spot in spots {
            self.remove_object(spot);
        }

        let before = self.map.tiles().to_vec();

        self.map.set_tile(at, crate::Tile::default());
        self.shape_ground(None);
        self.report_tiles(&before);

        if self.map.floor_at(at).is_some() {
            self.map.set_floor(at, None);
            self.changes.push(Change::Floor(at, None));
        }

        if self.map.dirt_at(at).is_some() {
            self.map.remove_dirt(at);
            self.changes.push(Change::Undug(at));
        }

        self.sound(Sfx::LandfillRemoved);
        self.drop_item(registry::key(id::LANDFILL).to_owned(), 1, centre);
        self.tire_of(player, ACT_ENERGY);

        if let Some(player) = self.players.get_mut(&player) {
            player.swing.left = OBLITERATE_TICKS / TICKS_PER_SECOND;
        }

        true
    }

    /// Whether any orb can still be spent on this.
    pub fn orb_offers(&self, orb: Orb) -> bool {
        match orb {
            Orb::Heart => self.vitals.max_hp < MOST_HEARTS,
            Orb::Stamina => self.vitals.max_energy < MOST_ENERGY,
            Orb::Wrath => true,
            Orb::Level => self.vitals.level < ORB_LEVEL_CAP,
        }
    }

    /// Spends a carried spirit orb.
    pub fn spend_orb(&mut self, player: PlayerId, orb: Orb) {
        let key = registry::key(SPIRIT_ORB);

        if !self.players.contains_key(&player) || !self.orb_offers(orb) || !self.use_up(key) {
            return;
        }

        match orb {
            Orb::Heart => {
                self.vitals.max_hp += 1;

                let everybody: Vec<PlayerId> = self.players.keys().copied().collect();

                for id in everybody {
                    self.heal(id, MOST_HEARTS);
                }
            }
            Orb::Stamina => {
                self.vitals.max_energy += ORB_ENERGY;
                self.vitals.energy = self.vitals.max_energy;
                self.vitals.energy_gain = 0.0;
            }
            Orb::Wrath => self.character.wrath += ORB_WRATH,
            Orb::Level => {
                self.vitals.level += 1;
                self.vitals.points += 1;
                self.vitals.next_level = (self.vitals.next_level * LEVEL_GROWTH).ceil();
            }
        }

        self.sound(Sfx::OrbSpent);

        if orb == Orb::Level {
            self.sound(Sfx::LevelUp);
        }

        self.save_wanted = true;
        self.report_inventory();
    }

    /// Lets an atomic bomb fall where the player stands, one at a time.
    pub(crate) fn drop_atomic(&mut self, player: PlayerId, item: &str) {
        let Some(at) = self.players.get(&player).map(|player| player.position) else {
            return;
        };

        if self.arena_atomic().is_none() && self.use_up(item) {
            *self.arena_atomic() = Some((at, 0));
            self.report_inventory();
        }
    }

    /// Where an atomic bomb on its way down is seen.
    pub fn atomic_bomb(&self) -> Option<Vec2> {
        let (at, age) = self.scene().atomic?;
        let height = (ATOMIC_HEIGHT - f32::from(age) * ATOMIC_FALL).max(0.0);

        Some(at - vec2(0.0, height))
    }

    pub(crate) fn run_atomic(&mut self) {
        let Some((at, age)) = *self.arena_atomic() else {
            return;
        };
        let age = age + 1;

        if f32::from(age) * ATOMIC_FALL <= ATOMIC_HEIGHT {
            *self.arena_atomic() = Some((at, age));

            return;
        }

        *self.arena_atomic() = None;
        self.sound(Sfx::AtomicBoom);

        let razed: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                let flattened = match object.kind {
                    Kind::Resource => true,
                    Kind::Plant => object.name != crate::MUSHROOM,
                    Kind::Other => false,
                };

                flattened && object.position.distance(at) <= ATOMIC_RADIUS
            })
            .map(|object| object.id)
            .collect();

        for target in razed {
            self.remove_object(target);
        }

        self.blight(at, ATOMIC_RADIUS, ATOMIC_HARM, ATOMIC_BURN);
        self.hurry_spawns();
    }

    /// Whether E does something with this thing, beyond doors and switches.
    pub fn handles(object: &Object) -> bool {
        crate::husbandry::can_collect(object)
            || object.name == crate::economy::BANK && object.upkeep.stored > 0
            || object.name == "objFishTrap" && object.upkeep.catch.is_some()
            || object.name == DUMMY
            || object.name == crate::fences::GATE
            || object.name == crate::locomotive::LOCOMOTIVE
    }

    /// What E does with such a thing.
    pub(crate) fn operate(&mut self, player: PlayerId, target: u32) -> bool {
        let Some(name) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == target)
            .map(|object| object.name.clone())
        else {
            return false;
        };

        match name.as_str() {
            crate::economy::BANK => self.empty_bank(target),
            "objFishTrap" => self.empty_trap(target),
            DUMMY => self.take_dummy(target),
            crate::fences::GATE => self.toggle_gate(target),
            crate::locomotive::LOCOMOTIVE => self.board(player, target),
            _ => self.collect_from(target),
        }
    }

    /// What a lure put down does at once.
    pub(crate) fn placed(&mut self, name: &str, at: Vec2) {
        if name == LURE {
            self.call_creatures(at);
        }
    }
}
