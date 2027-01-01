//! The blood altar, which trades a heart for one of two boons, and the slime portal.
//! Amounts are those of Forager 4.1.9.

use crate::story::feat;
use glam::Vec2;

use crate::Sfx;
use crate::combat::Species;
use crate::vitals::buff;
use crate::{Object, PlayerId, World, registry, vec2};

pub const ALTAR: &str = "objBloodAltar";
pub(crate) const SLIME_PORTAL: &str = "objSlimePortal";
/// The boons, numbered as the game does.
pub const BOONS: u8 = 8;
const GLUTTONY: u8 = 0;
const AVARICE: u8 = 1;
const WRATH: u8 = 2;
const MADNESS: u8 = 3;
const TERMINATION: u8 = 4;
const DOOM: u8 = 5;
const HERMETICS: u8 = 6;
const CHALLENGE: u8 = 7;
const FOODS: (u32, u32) = (69, 77);
const FOOD_STACKS: u8 = 3;
const FOOD_COUNT: u32 = 25;
const COINS: (u16, u32) = (111, 100);
const GEMS: [u16; 4] = [34, 31, 32, 33];
const GEM_COUNT: u32 = 10;
const DROID: u16 = 113;
const GRENADES: (u16, u32) = (86, 10);
const DEMON_GIFTS: [u16; 2] = [102, 19];
const DEMON_GIFT_COUNT: u32 = 15;
const POTIONS: [u16; 9] = [88, 93, 89, 90, 94, 96, 95, 91, 92];
const POTION_COUNT: u32 = 5;
const LEVELS: u8 = 3;
const LEVEL_GROWTH: f32 = 1.2;
const TOP_LEVEL: u32 = 65;
const CHALLENGERS: (u32, u32) = (30, 50);
const CHALLENGE_KINDS: [Species; 4] = [
    Species::Demon,
    Species::Boar,
    Species::Slime,
    Species::Skeleton,
];
const CHALLENGE_REACH: f32 = 32.0;
const PORTAL_PRICE: u32 = 9999;
const PORTAL_ITEM: &str = "Forager.jelly";

impl World {
    /// Makes the altar show two boons. Somebody with a single heart is left alone.
    pub(crate) fn open_altar(&mut self, altar: &Object) -> bool {
        if self.vitals.max_hp <= 1 {
            return false;
        }

        self.sound(Sfx::UseStructure);

        if altar.upkeep.offer.is_some() {
            return true;
        }

        let top = self.vitals.level >= TOP_LEVEL;
        let mut offer = [0; 2];

        loop {
            for place in &mut offer {
                *place = self.rng.range(0, u32::from(BOONS) - 1) as u8;
            }

            let [first, second] = offer;
            let twice = first == second && first != TERMINATION;
            let useless = top && offer.contains(&MADNESS);

            if !twice && !useless {
                break;
            }
        }

        self.maintain(altar.id, |upkeep| upkeep.offer = Some(offer));

        true
    }

    /// Takes one of the two boons an altar in reach offers, for a heart.
    pub(crate) fn take_altar_boon(&mut self, player: PlayerId, altar: u32, boon: u8) -> bool {
        let offered = self.map.objects().iter().any(|object| {
            object.id == altar
                && object
                    .upkeep
                    .offer
                    .is_some_and(|offer| offer.contains(&boon))
                && self.within_reach(player, object)
        });

        if !offered || self.vitals.max_hp <= 1 {
            return false;
        }

        let Some((at, hp)) = self
            .players
            .get(&player)
            .map(|found| (found.position, found.fighter.hp))
        else {
            return false;
        };

        if hp == self.vitals.max_hp {
            self.set_hp(player, hp - 1);
        }

        self.vitals.max_hp -= 1;

        let everybody: Vec<(PlayerId, u8)> = self
            .players
            .iter()
            .map(|(&id, player)| (id, player.fighter.hp.min(self.vitals.max_hp)))
            .collect();

        for (id, hp) in everybody {
            self.set_hp(id, hp);
        }

        self.maintain(altar, |upkeep| upkeep.offer = None);
        self.sound(Sfx::BloodSacrifice);
        self.feat_done(feat::OCCULT);
        self.bestow(boon, at);
        self.request_save();

        true
    }

    fn bestow(&mut self, boon: u8, at: Vec2) {
        let drop = |world: &mut Self, item: u16, count: u32| {
            world.drop_item(registry::key(item).to_owned(), count, at);
        };

        match boon {
            GLUTTONY => {
                for _ in 0..FOOD_STACKS {
                    let food = self.rng.range(FOODS.0, FOODS.1) as u16;

                    drop(self, food, FOOD_COUNT);
                }
            }
            AVARICE => {
                drop(self, COINS.0, COINS.1);

                for gem in GEMS {
                    drop(self, gem, GEM_COUNT);
                }
            }
            WRATH => self.character.wrath += 1.0,
            MADNESS => self.jump_levels(),
            TERMINATION => {
                drop(self, DROID, 1);
                drop(self, GRENADES.0, GRENADES.1);
            }
            DOOM => {
                for gift in DEMON_GIFTS {
                    drop(self, gift, DEMON_GIFT_COUNT);
                }
            }
            HERMETICS => {
                for potion in POTIONS {
                    drop(self, potion, POTION_COUNT);
                }
            }
            CHALLENGE => self.challenge(at),
            _ => {}
        }
    }

    fn jump_levels(&mut self) {
        self.sound(Sfx::LevelUp);

        for _ in 0..LEVELS {
            if self.vitals.level < TOP_LEVEL {
                self.vitals.level += 1;
                self.vitals.points += 1;
                self.vitals.next_level = (self.vitals.next_level * LEVEL_GROWTH).ceil();
            }
        }

        if self.vitals.buffs[buff::WISE] > 0 {
            self.vitals.energy = self.vitals.max_energy;

            let everybody: Vec<PlayerId> = self.players.keys().copied().collect();

            for id in everybody {
                self.heal(id, u8::MAX);
            }
        }
    }

    fn challenge(&mut self, around: Vec2) {
        for _ in 0..self.rng.range(CHALLENGERS.0, CHALLENGERS.1) {
            let Some(species) = self.rng.pick(&CHALLENGE_KINDS) else {
                return;
            };
            let at = around
                + vec2(
                    self.rng.between(-CHALLENGE_REACH, CHALLENGE_REACH),
                    self.rng.between(-CHALLENGE_REACH, CHALLENGE_REACH),
                );

            self.raise(species, at.clamp(Vec2::ZERO, self.map.size()), false);
        }
    }

    /// The slime portal takes a hoard of jelly, once.
    pub(crate) fn feed_portal(&mut self) -> bool {
        if self.slime_ritual || self.stock(PORTAL_ITEM) < PORTAL_PRICE {
            return false;
        }

        self.take(PORTAL_ITEM, PORTAL_PRICE);
        self.report_inventory();
        self.slime_ritual = true;
        self.sound(Sfx::Secret);

        true
    }

    /// Whether the slime portal was fed, which the save keeps.
    pub const fn slime_ritual(&self) -> bool {
        self.slime_ritual
    }

    pub const fn set_slime_ritual(&mut self, fed: bool) {
        self.slime_ritual = fed;
    }

    pub(crate) fn request_save(&mut self) {
        self.save_wanted = true;
    }

    /// Whether something happened after which the game saves at once.
    pub fn take_save_request(&mut self) -> bool {
        std::mem::take(&mut self.save_wanted)
    }
}
