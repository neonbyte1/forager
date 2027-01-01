//! Beds: whoever lies down at night lies on one until day. While everybody does,
//! the night passes fast and nothing stirs; with company awake it does neither,
//! so that one player's rest does not skip the others' night.

use glam::Vec2;

use crate::clock::DAY;
use crate::{Object, PlayerId, World};

pub const BED: &str = "objBed";

/// A bed somebody lies on, and where they lay down from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Slumber {
    bed: u32,
    back: Vec2,
}

impl World {
    pub fn is_asleep(&self, id: PlayerId) -> bool {
        self.players
            .get(&id)
            .is_some_and(|player| player.fighter.sleep.is_some())
    }

    /// Whether everybody lies in bed, which is what the original's single sleeper
    /// means for the world.
    pub fn all_asleep(&self) -> bool {
        !self.players.is_empty()
            && self
                .players
                .values()
                .all(|player| player.fighter.sleep.is_some())
    }

    /// Whether a bed takes somebody now: at night, and never in the Void.
    pub(crate) fn bed_open(&self, bed: &Object) -> bool {
        !self.in_void() && self.clock.is_night() && self.outdoors(bed.position)
    }

    pub(crate) fn lie_down(&mut self, id: PlayerId, bed: &Object) -> bool {
        if !self.bed_open(bed) {
            return false;
        }

        let Some(player) = self.players.get_mut(&id) else {
            return false;
        };

        player.fighter.sleep = Some(Slumber {
            bed: bed.id,
            back: player.position,
        });
        player.position = bed.position;
        player.velocity = Vec2::ZERO;

        true
    }

    /// Holds sleepers on their beds, hurries the night while nobody is awake and
    /// gets everybody up at day.
    pub(crate) fn tend_sleepers(&mut self) {
        if self.all_asleep() {
            self.clock.hurry();
        }

        let day = self.clock.state() == DAY;
        let map = &self.map;

        for player in self.players.values_mut() {
            let Some(slumber) = player.fighter.sleep else {
                continue;
            };
            let Some(bed) = map.objects().iter().find(|object| object.id == slumber.bed) else {
                // A bed broken under somebody wakes them where they lie; the
                // night stays hurried.
                player.fighter.sleep = None;

                continue;
            };

            if day {
                player.fighter.sleep = None;
                player.position = slumber.back;
            } else {
                player.position = bed.position;
            }

            player.velocity = Vec2::ZERO;
        }
    }
}
