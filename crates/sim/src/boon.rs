//! Obelisks and shrines, and what the shrine boons do at once. Times and amounts are
//! those of Forager 4.1.9.

use crate::Sfx;
use crate::gather::Change;
use crate::map::{LANDS, Object, Upkeep};
use crate::stats::skill;
use crate::vitals::buff;
use crate::{PlayerId, TICKS_PER_SECOND, Vec2, World, registry};

pub(crate) const OBELISK: &str = "objObelisk";
/// The structure that offers boons.
pub const SHRINE: &str = "objShrine";
const OBELISK_SECONDS: u16 = 600;
const BOON_SECONDS: u16 = 150;
/// The industrious boon is shorter, and boosts every building as long.
const INDUSTRIOUS_SECONDS: u16 = 60;
/// What an industrious boost leaves alone.
const UNBOOSTED: [&str; 4] = ["objBridge", "objVault", "objBrazier", "objTorch"];
/// How long a shrine rests after a boon, and with the skill that halves it.
const SHRINE_SECONDS: u32 = 45 * 60;
const BOONS: std::ops::RangeInclusive<usize> = buff::HOARDER..=buff::MERCHANT;
/// An obelisk's sprite says which buff it gives.
const OBELISKS: [(&str, usize); 5] = [
    ("sprObeliskForaging", buff::FORAGING),
    ("sprObeliskLumberjacking", buff::LUMBERJACKING),
    ("sprObeliskMining", buff::MINING),
    ("sprObeliskCrafting", buff::CRAFTING),
    ("sprObeliskCombat", buff::COMBAT),
];
/// The items the scholar boon drops, by number; the last of the range is swapped
/// for the star scroll.
const SCROLLS: (u32, u32) = (97, 103);
const STAR_SCROLL: u16 = 245;
const FEWEST_SCROLLS: u32 = 5;
const MOST_SCROLLS: u32 = 10;

impl World {
    /// Takes the buff of an obelisk, which only works while no other one's runs.
    pub(crate) fn pray(&mut self, obelisk: &Object) -> bool {
        let busy = (buff::FORAGING..=buff::COMBAT).any(|id| self.vitals.buffs[id] > 0);
        let gift = OBELISKS
            .iter()
            .find(|&&(sprite, _)| obelisk.sprite.as_deref() == Some(sprite));
        let Some(&(_, id)) = gift.filter(|_| !busy) else {
            return false;
        };

        self.grant(id, OBELISK_SECONDS);
        self.sound(Sfx::PillarDown);
        self.sound(Sfx::NewBuff);

        true
    }

    /// Makes a rested shrine show the two boons it offers. Until one is taken it
    /// keeps offering the same two.
    pub(crate) fn open_shrine(&mut self, shrine: &Object) -> bool {
        if shrine.upkeep.cooldown > 0 {
            return false;
        }

        self.sound(Sfx::UseStructure);

        if shrine.upkeep.offer.is_some() {
            return true;
        }

        // A single island is all the land there is.
        let every_land =
            self.character.is_single_island() || self.character.lands as usize >= LANDS * LANDS;
        let mut boons: Vec<usize> = BOONS
            .filter(|&id| !(every_land && id == buff::COLONIST))
            .collect();
        let mut offer = [0; 2];

        for place in &mut offer {
            let Some(id) = self.rng.pick(&boons) else {
                return false;
            };

            boons.retain(|&other| other != id);
            *place = id as u8;
        }

        self.maintain(shrine.id, |upkeep| upkeep.offer = Some(offer));

        true
    }

    /// Takes one of the two boons a shrine or blood altar in reach offers.
    pub fn choose_boon(&mut self, player: PlayerId, shrine: u32, boon: u8) -> bool {
        let altar = self
            .map
            .objects()
            .iter()
            .any(|object| object.id == shrine && object.name == crate::ALTAR);

        if altar {
            return self.take_altar_boon(player, shrine, boon);
        }

        let Some(at) = self.players.get(&player).map(|player| player.position) else {
            return false;
        };
        let offered = self.map.objects().iter().any(|object| {
            object.id == shrine
                && object.upkeep.cooldown == 0
                && object
                    .upkeep
                    .offer
                    .is_some_and(|offer| offer.contains(&boon))
                && self.within_reach(player, object)
        });

        if !offered {
            return false;
        }

        let rest = if self.character.has(skill::DEVOTION) {
            SHRINE_SECONDS / 2
        } else {
            SHRINE_SECONDS
        };

        self.maintain(shrine, |upkeep| {
            upkeep.offer = None;
            upkeep.cooldown = rest * TICKS_PER_SECOND as u32;
        });

        let seconds = if usize::from(boon) == buff::INDUSTRIOUS {
            INDUSTRIOUS_SECONDS
        } else {
            BOON_SECONDS
        };

        self.grant(usize::from(boon), seconds);
        self.sound(Sfx::ShrineBoon);

        match usize::from(boon) {
            buff::SCHOLAR => self.scatter_scrolls(at),
            buff::EXCAVATOR => self.spawn_dig_spots(at),
            buff::INDUSTRIOUS => self.boost_buildings(seconds),
            _ => {}
        }

        true
    }

    fn boost_buildings(&mut self, seconds: u16) {
        let ticks = self.buff_ticks(seconds);
        let buildings: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                object.structure.is_some() && !UNBOOSTED.contains(&object.name.as_str())
            })
            .map(|object| object.id)
            .collect();

        for building in buildings {
            self.maintain(building, |upkeep| upkeep.boost = ticks);
        }
    }

    fn scatter_scrolls(&mut self, around: Vec2) {
        for _ in 0..self.rng.range(FEWEST_SCROLLS, MOST_SCROLLS) {
            let item = self.rng.range(SCROLLS.0, SCROLLS.1);
            let item = if item == SCROLLS.1 {
                STAR_SCROLL
            } else {
                item as u16
            };

            self.drop_item(registry::key(item).to_owned(), 1, around);
        }
    }

    /// Changes what is kept about a structure and reports it.
    pub(crate) fn maintain(&mut self, id: u32, change: impl FnOnce(&mut Upkeep)) {
        let Some(object) = self.map.object_by_id(id) else {
            return;
        };

        change(&mut object.upkeep);

        let upkeep = object.upkeep;

        self.changes.push(Change::Upkeep(id, upkeep));
    }

    /// Boosts and rests run out. A boosted or droid-tended shrine rests faster.
    pub(crate) fn run_timers(&mut self) {
        for object in self.map.objects_mut() {
            // A ballista counts its own rounds.
            let shoots = object.name == crate::BALLISTA;
            let upkeep = &mut object.upkeep;

            upkeep.rainbow = upkeep.rainbow.saturating_sub(1);

            if upkeep.cooldown > 0 && !shoots {
                let speed = 1 + u32::from(upkeep.boost > 0) + u32::from(upkeep.droid.is_some());

                upkeep.cooldown = upkeep.cooldown.saturating_sub(speed);
            }

            upkeep.boost = upkeep.boost.saturating_sub(1);
        }
    }
}
