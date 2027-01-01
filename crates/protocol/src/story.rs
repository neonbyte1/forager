//! People, feats, cosmetics and the museum, on the wire.

use forager_sim::{FEATS, Feats, World};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeatsData {
    progress: Vec<f64>,
    unlocked: Vec<bool>,
    most_ever: u8,
}

impl From<&Feats> for FeatsData {
    fn from(feats: &Feats) -> Self {
        Self {
            progress: feats.progress.to_vec(),
            unlocked: feats.unlocked.to_vec(),
            most_ever: feats.most_ever,
        }
    }
}

impl FeatsData {
    /// `None` unless there is a finite progress and a flag for every feat.
    pub fn into_feats(self) -> Option<Feats> {
        let progress: [f64; FEATS] = self.progress.try_into().ok()?;
        let unlocked: [bool; FEATS] = self.unlocked.try_into().ok()?;

        progress
            .iter()
            .all(|value| value.is_finite())
            .then_some(Feats {
                progress,
                unlocked,
                most_ever: self.most_ever,
            })
    }
}

/// All of it, for a guest who joins.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct StoryData {
    feats: FeatsData,
}

impl StoryData {
    pub(crate) fn of(world: &World) -> Self {
        Self {
            feats: world.feats().into(),
        }
    }

    /// `None` if the values make no sense.
    pub(crate) fn tell(self, world: &mut World) -> Option<()> {
        world.set_feats(self.feats.into_feats()?);

        Some(())
    }
}
