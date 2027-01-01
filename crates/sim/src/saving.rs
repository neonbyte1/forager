//! When the original's `SaveGame` refuses: asleep, inside a building, or on live
//! spikes.

use crate::{PlayerId, Species, World};

const SPIKES: &str = "objSpikes";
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

        // Of the Void only the character is written.
        if self.in_void() {
            return true;
        }

        if self.is_asleep(id) || alone && !self.outdoors(position) {
            return false;
        }

        // The spikes of the land fight as enemies do; a trap somebody built
        // stands on the map.
        let live = self.enemies().iter().any(|enemy| {
            enemy.species == Species::Spikes && enemy.position.distance(position) <= SPIKE_REACH
        });

        if live {
            return false;
        }

        let trap = self
            .map
            .objects()
            .iter()
            .find(|object| {
                object.name == SPIKES
                    && object.structure.is_some()
                    && object.position.distance(position) <= SPIKE_REACH
            })
            .map(|object| object.id);

        if let Some(trap) = trap {
            self.harm_structure(trap, f32::INFINITY);
        }

        true
    }
}
