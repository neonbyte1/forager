//! The ancient tomb's electricity: receptors powered by whatever carries a charge
//! and stay so, the barriers and watchers they lead to, and the wires that show it.

use std::collections::BTreeSet;

use super::plan::{Plan, plan};
use super::wires::WIRES;
use super::{BARRIER_OPEN, Piece, Thing};
use crate::map::Area;
use crate::{Change, Object, Species, World};

/// A receptor is powered by what is nearer than this.
const RECEPTOR_REACH: f32 = 24.0;
const LIT: u8 = 8;

impl World {
    /// What carries a charge in the room.
    fn conductors(&self, pieces: &[Piece]) -> Vec<Area> {
        let charged = pieces.iter().filter(|piece| piece.thing == Thing::Cube);
        let walking = self.enemies().iter().filter(|enemy| {
            matches!(
                enemy.species,
                Species::ThunderSpirit | Species::ElectricSpikes
            ) || enemy
                .instance
                .is_some_and(|instance| matches!(plan(instance), Some(Plan::ElectricWatcher)))
        });

        charged
            .map(|piece| piece.area)
            .chain(walking.map(crate::Enemy::area))
            .collect()
    }

    pub(super) fn conduct(&mut self, pieces: &[Piece]) {
        if !pieces.iter().any(|piece| piece.thing == Thing::Receptor) {
            return;
        }

        let conductors = self.conductors(pieces);
        let mut lit = BTreeSet::new();

        for receptor in pieces.iter().filter(|piece| piece.thing == Thing::Receptor) {
            // Once powered it stays so until the next visit.
            let powered = receptor.frame == LIT
                || conductors
                    .iter()
                    .any(|area| area.gap(receptor.area) < RECEPTOR_REACH);

            if powered {
                lit.insert(receptor.instance);
            }

            if powered {
                self.switch(receptor.id, LIT);
            }
        }

        for piece in pieces {
            match piece.thing {
                Thing::Barrier => {
                    let powered = matches!(
                        plan(piece.instance),
                        Some(Plan::Barrier(receptors))
                            if receptors.iter().any(|receptor| lit.contains(receptor))
                    );

                    if powered {
                        self.switch(piece.id, BARRIER_OPEN);
                    }
                }
                Thing::Wire => {
                    let Some(&(_, dark, bright, first, second)) =
                        WIRES.iter().find(|wire| wire.0 == piece.instance)
                    else {
                        continue;
                    };
                    let powered = lit.contains(&first) || lit.contains(&second);

                    self.switch(piece.id, if powered { bright } else { dark });
                }
                _ => {}
            }
        }

        self.still_watchers(&lit);
    }

    fn still_watchers(&mut self, lit: &BTreeSet<u32>) {
        let watchers: Vec<(u32, bool)> = self
            .enemies()
            .iter()
            .filter_map(|enemy| {
                let instance = enemy.instance?;
                let Some(Plan::Watcher(receptors)) = plan(instance) else {
                    return None;
                };

                Some((
                    instance,
                    receptors.iter().all(|receptor| lit.contains(receptor)),
                ))
            })
            .collect();

        for (instance, stilled) in watchers {
            self.set_stilled(instance, stilled);
        }
    }

    /// Puts a cube of a dungeon back where it was on entering.
    pub(crate) fn reset_cube(&mut self, cube: &Object) {
        let Some(start) = self
            .dungeon
            .template
            .iter()
            .find(|found| found.id == cube.id)
            .map(|found| found.position)
        else {
            return;
        };

        if cube.position == start {
            return;
        }

        self.riddles.sliding.remove(&cube.id);

        let change = Change::Moved(cube.id, start);

        self.apply(change.clone());
        self.changes.push(change);
    }
}
