//! When the original's `SaveGame` refuses: asleep, inside a building, or on live
//! spikes.

use crate::{PlayerId, Species, World};

/// How near spikes have to be to matter.
const SPIKE_REACH: f32 = 16.0;

impl World {
    /// Whether the world may be written now for the save's player, `id`. With
    /// company, their being indoors does not hold it back, so that the others'
    /// progress is kept. A trap of the players' own under them is taken apart
    /// first, as the original does.
    pub fn prepare_save(&mut self, id: PlayerId, alone: bool) -> bool {
        let Some(position) = self.players.get(&id).map(|player| player.position) else {
            return true;
        };

        if alone && !self.outdoors(position) {
            return false;
        }

        // The spikes of the land fight as enemies do; a trap somebody built
        // stands on the map.
        let live = self.enemies().iter().any(|enemy| {
            enemy.species == Species::Spikes && enemy.position.distance(position) <= SPIKE_REACH
        });

        !live
    }

    pub(crate) fn request_save(&mut self) {
        self.save_wanted = true;
    }

    /// Whether something happened after which the game saves at once.
    pub fn take_save_request(&mut self) -> bool {
        std::mem::take(&mut self.save_wanted)
    }
}
