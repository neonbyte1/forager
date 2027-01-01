//! The ancient tomb's electricity: receptors powered by whatever carries a charge for
//! as long as it does, the barriers and watchers they lead to, and the wires that
//! show it.

use crate::Sfx;
use std::collections::BTreeSet;

use super::plan::{Plan, plan};
use super::wires::WIRES;
use super::{BARRIER_OPEN, Piece, Thing};
use crate::map::Area;
use crate::vitals::buff;
use crate::{Species, World};

/// A receptor is powered by what is no farther than this.
const RECEPTOR_REACH: f32 = 24.0;
const LIT: u8 = 8;
/// A barrier's picture plays at half the world's pace.
const BARRIER_PACE: u32 = 2;

impl World {
    /// What carries a charge in the room.
    fn conductors(&self, pieces: &[Piece]) -> Vec<Area> {
        let charged = pieces.iter().filter(|piece| piece.thing == Thing::Cube);
        let electric = self.enemies().iter().filter(|enemy| {
            matches!(
                enemy.species,
                Species::ThunderSpirit | Species::ElectricSpikes
            ) || enemy.species == Species::Watcher
                && enemy
                    .instance
                    .is_none_or(|instance| !self.arena.stilled.contains(&instance))
        });
        let thunderbound = self
            .players
            .values()
            .filter(|_| self.has_buff(buff::THUNDERBOUND))
            .map(|player| self.body.at(player.position));

        charged
            .map(|piece| piece.area)
            .chain(electric.map(crate::Enemy::area))
            .chain(thunderbound)
            .collect()
    }

    pub(super) fn conduct(&mut self, pieces: &[Piece]) {
        if !pieces.iter().any(|piece| piece.thing == Thing::Receptor) {
            return;
        }

        let conductors = self.conductors(pieces);
        let mut lit = BTreeSet::new();

        for receptor in pieces.iter().filter(|piece| piece.thing == Thing::Receptor) {
            let powered = self.riddles.charged.contains_key(&receptor.id)
                || conductors
                    .iter()
                    .any(|area| area.gap(receptor.area) <= RECEPTOR_REACH);

            if powered {
                lit.insert(receptor.instance);
            }

            if powered != (receptor.frame == LIT) {
                self.sound(if powered {
                    Sfx::ReceptorOn
                } else {
                    Sfx::ReceptorOff
                });
            }

            self.switch(receptor.id, if powered { LIT } else { 0 });
        }

        for piece in pieces {
            match piece.thing {
                Thing::Barrier => {
                    let powered = matches!(
                        plan(piece.instance),
                        Some(Plan::Barrier(receptors))
                            if receptors.iter().any(|receptor| lit.contains(receptor))
                    );

                    self.move_barrier(piece, powered);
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

        self.power_watchers(&lit);
    }

    /// Opens while powered, closes while not; it stays open round a player.
    fn move_barrier(&mut self, barrier: &Piece, powered: bool) {
        if !self.ticks.is_multiple_of(BARRIER_PACE) {
            return;
        }

        let occupied = self
            .players
            .values()
            .any(|player| self.body.at(player.position).overlaps(barrier.area));
        let frame = if powered {
            (barrier.frame + 1).min(BARRIER_OPEN)
        } else if occupied {
            barrier.frame
        } else {
            barrier.frame.saturating_sub(1)
        };

        self.switch(barrier.id, frame);
    }

    /// A watcher with receptors only works while one of them is powered.
    fn power_watchers(&mut self, lit: &BTreeSet<u32>) {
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
                    receptors.iter().any(|receptor| lit.contains(receptor)),
                ))
            })
            .collect();

        for (instance, powered) in watchers {
            self.set_stilled(instance, !powered);
        }
    }
}
