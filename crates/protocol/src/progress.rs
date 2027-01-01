//! What was bought and learned, on the wire.

use forager_sim::{POOLS, Progress};
use serde::{Deserialize, Serialize};

/// Far above the ten layouts a biome has.
const MAX_POOL: usize = 64;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct ProgressData {
    lands: u64,
    pool: [Vec<u8>; POOLS],
    skills: Vec<i8>,
    learned: u8,
    structures: Vec<u8>,
    scaling: Vec<f64>,
}

impl From<&Progress> for ProgressData {
    fn from(progress: &Progress) -> Self {
        Self {
            lands: progress.lands,
            pool: progress.pool.clone(),
            skills: progress.skills.clone(),
            learned: progress.learned,
            structures: progress.structures.iter().copied().collect(),
            scaling: progress.scaling.clone(),
        }
    }
}

impl ProgressData {
    /// `None` unless there is a state for every skill and a finite scaling for
    /// every structure.
    pub fn into_progress(self) -> Option<Progress> {
        let fresh = Progress::default();
        let sound = self.skills.len() == fresh.skills.len()
            && self.scaling.len() == fresh.scaling.len()
            && self.scaling.iter().all(|scaling| scaling.is_finite())
            && self.structures.len() <= fresh.scaling.len()
            && self.pool.iter().all(|pool| pool.len() <= MAX_POOL);

        sound.then(|| Progress {
            lands: self.lands,
            pool: self.pool,
            skills: self.skills,
            learned: self.learned,
            structures: self.structures.into_iter().collect(),
            scaling: self.scaling,
        })
    }
}
