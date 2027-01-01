//! The museum's bundles: donating into them and what a full one gives.

use crate::map::Area;
use crate::registry::{self, Bundle};
use crate::{CHEST, Change, Object, PlayerId, Sfx, Vec2, World};

pub const BUNDLE_SLOTS: usize = 10;
pub const MUSEUM_BUNDLE: &str = "objMuseumBundle";
/// Where a reward chest appears, from the room's corner.
const REWARD_CHEST: Vec2 = Vec2::new(208.0, 208.0);
/// "Donate all" tries this often.
const MOST_AT_ONCE: u32 = 999;
/// The feat each bundle earns, by its number.
const BUNDLE_FEATS: [u8; 8] = [67, 70, 68, 69, 73, 71, 72, 74];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BundleState {
    /// Donated items by slot.
    pub counts: [u8; BUNDLE_SLOTS],
    pub complete: bool,
    /// Whether its reward chest was opened.
    pub collected: bool,
}

impl BundleState {
    /// The slot that still takes an item.
    pub fn wants(&self, bundle: &Bundle, item: u16) -> Option<usize> {
        bundle
            .slots
            .iter()
            .zip(self.counts)
            .position(|(&(wanted, need), held)| wanted == item && held < need)
    }

    fn full(&self, bundle: &Bundle) -> bool {
        bundle
            .slots
            .iter()
            .zip(self.counts)
            .all(|(&(_, need), held)| held >= need)
    }
}

impl World {
    pub const fn bundles(&self) -> &[BundleState; 8] {
        &self.story.bundles
    }

    pub fn set_bundles(&mut self, bundles: [BundleState; 8]) {
        self.story.bundles = bundles;
    }

    pub(crate) fn set_bundle(&mut self, number: u8, state: BundleState) {
        if let Some(bundle) = self.story.bundles.get_mut(usize::from(number)) {
            *bundle = state;
        }
    }

    /// Which bundle a pedestal of the museum is.
    pub fn bundle_of(&self, object: &Object) -> Option<usize> {
        let corner = self.map.region(object.position).min;
        let place = object.position - corner;

        registry::bundles()
            .iter()
            .position(|bundle| Vec2::from(bundle.position) == place)
    }

    pub(super) fn bundle_open(&self, object: &Object) -> bool {
        self.bundle_of(object)
            .and_then(|number| self.story.bundles.get(number))
            .is_some_and(|bundle| !bundle.complete)
    }

    /// Gives one, or all, of an inventory slot to a bundle of the room the player is
    /// in.
    pub fn donate(&mut self, player: PlayerId, number: u8, slot: u8, all: bool) {
        let Some(at) = self.players.get(&player).map(|player| player.position) else {
            return;
        };
        let room = self.map.region(at);
        let there = self.map.objects().iter().any(|object| {
            object.name == MUSEUM_BUNDLE
                && room.contains(object.position)
                && self.bundle_of(object) == Some(usize::from(number))
        });

        if !there {
            return;
        }

        let Some(bundle) = registry::bundles().get(usize::from(number)) else {
            return;
        };

        for _ in 0..if all { MOST_AT_ONCE } else { 1 } {
            if !self.donate_one(usize::from(number), bundle, usize::from(slot), room) {
                break;
            }
        }
    }

    fn donate_one(&mut self, number: usize, bundle: &Bundle, slot: usize, room: Area) -> bool {
        let Some(Some((item, _))) = self.inventory.slots.get(slot) else {
            return false;
        };
        let Some(item) = registry::item_of(item) else {
            return false;
        };
        let state = self.story.bundles[number];

        if state.complete {
            return false;
        }

        let Some(wanted) = state.wants(bundle, item.number) else {
            return false;
        };

        if let Some(Some((_, held))) = self.inventory.slots.get_mut(slot) {
            *held -= 1;

            if *held == 0 {
                self.inventory.slots[slot] = None;
            }
        }

        let state = &mut self.story.bundles[number];

        state.counts[wanted] += 1;

        let slot_full = state.counts[wanted] >= bundle.slots[wanted].1;

        state.complete = state.full(bundle);

        let state = *state;
        let report = u8::try_from(number).unwrap_or_default();

        self.report_inventory();
        self.changes.push(Change::Bundle(report, state));

        if slot_full {
            self.sound(Sfx::Built);
            self.sound(Sfx::ChooseSkill);
        }

        if state.complete {
            self.bundle_chest(report, room);
            self.feat_done(BUNDLE_FEATS[number]);
            self.request_save();
        }

        true
    }

    fn bundle_chest(&mut self, bundle: u8, room: Area) {
        let at = room.min + REWARD_CHEST;

        if let Some(chest) = self.spawn_with(CHEST, at, 0, |_| {}) {
            self.story.bundle_chests.insert(chest, bundle);
        }

        self.changes.push(Change::Solved(at));
        self.sound(Sfx::Secret);
    }

    /// Sets out again the chests of complete bundles nobody collected.
    pub(super) fn restock_museum(&mut self, room: Area) {
        let waiting: Vec<u8> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == MUSEUM_BUNDLE && room.contains(object.position))
            .filter_map(|object| u8::try_from(self.bundle_of(object)?).ok())
            .filter(|&number| {
                let state = self.story.bundles[usize::from(number)];
                let present = self
                    .story
                    .bundle_chests
                    .iter()
                    .any(|(&chest, &of)| of == number && self.place_of(chest).is_some());

                state.complete && !state.collected && !present
            })
            .collect();

        for number in waiting {
            self.bundle_chest(number, room);
        }
    }

    /// Notes that the reward of a bundle was taken, if the chest was one.
    pub(crate) fn collect_bundle(&mut self, chest: u32) {
        if let Some(number) = self.story.bundle_chests.remove(&chest) {
            let state = &mut self.story.bundles[usize::from(number)];

            state.collected = true;

            let state = *state;

            self.changes.push(Change::Bundle(number, state));
        }
    }

    /// Whether the seal of the museum is owned, which its front shows.
    pub fn museum_done(&self) -> bool {
        self.owns(super::talk::SEAL_NINE)
    }
}
