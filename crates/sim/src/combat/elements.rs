//! What fire, ice and lightning do to objects and enemies.

use super::Beam;
use super::BeamKind;
use super::Blow;
use super::victims;
use crate::Change;
use crate::Kind;
use crate::Object;
use crate::PlayerId;
use crate::Sfx;
use crate::World;
use crate::buff;
use crate::gather;
use glam::Vec2;
use std::collections::btree_map::Entry;

const BURN_PER_TICK: f32 = 0.02;
const BITE_TICKS: u16 = 20;
const BURN_BITE: f32 = 0.4;
/// How near an object the venomous poison it, for how long and what each bite takes.
const AURA_REACH: f32 = 16.0;
const AURA_TICKS: u16 = 120;
const AURA_BITE: f32 = 0.6;
const ZAP_TICKS: u16 = 10;
const ZAP_SHOWN: u16 = 10;
const CHAIN_PERCENT: u32 = 5;
const CHAIN_REACH: f32 = 48.0;

/// Lightning on its way to something.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Zap {
    target: ZapTarget,
    ticks: u16,
    links: u8,
    by: Option<PlayerId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ZapTarget {
    Enemy(u32),
    Object(u32),
}

impl World {
    /// Takes health from something that grows or can be mined, breaking it once
    /// none is left. Quiet until then, as it happens every tick.
    pub(super) fn wear_down(&mut self, id: u32, amount: f32) {
        let Some(index) = self
            .map
            .objects()
            .iter()
            .position(|object| object.id == id && gather::breakable(object))
        else {
            return;
        };
        let object = self.map.object_mut(index);

        object.health -= amount;

        if object.health <= 0.0 {
            self.damage_object(index, 0.0, false);
        }
    }

    /// Sets something on fire for a while.
    pub(crate) fn ignite_object(&mut self, id: u32, ticks: u16) {
        self.arena.burning.insert(id, ticks);
    }

    pub(super) fn burn_objects(&mut self) {
        let burning: Vec<(u32, f32)> = self
            .arena
            .burning
            .iter_mut()
            .map(|(&id, ticks)| {
                *ticks = ticks.saturating_sub(1);

                let bite = if ticks.is_multiple_of(BITE_TICKS) {
                    BURN_BITE
                } else {
                    0.0
                };

                (id, BURN_PER_TICK + bite)
            })
            .collect();

        self.arena.burning.retain(|_, ticks| *ticks > 0);

        for (id, harm) in burning {
            self.wear_down(id, harm);
        }
    }

    /// Whether venom takes to an object: what can be mined and is nobody's
    /// building (`parNatural`), and animals.
    pub(super) fn venom_takes(object: &Object) -> bool {
        victims::is_animal(object)
            || object.kind == Kind::Resource
                && object.structure.is_none()
                && gather::breakable(object)
    }

    /// Starts the venom on an object it is not yet working on.
    pub(super) fn envenom(&mut self, id: u32) {
        if let Entry::Vacant(slot) = self.arena.envenomed.entry(id) {
            slot.insert(AURA_TICKS);
            self.sound(Sfx::PoisonHit);
        }
    }

    /// The venomous poison whatever can be mined that they come near, which eats
    /// at it for a while.
    pub(super) fn spread_venom(&mut self) {
        if self.has_buff(buff::VENOMOUS) {
            let near: Vec<u32> = self
                .map
                .objects()
                .iter()
                .filter(|object| {
                    !victims::is_animal(object)
                        && Self::venom_takes(object)
                        && self.players.values().any(|player| {
                            object.area().gap(self.body.at(player.position)) <= AURA_REACH
                        })
                })
                .map(|object| object.id)
                .collect();

            for id in near {
                self.envenom(id);
            }
        }

        let mut bitten = Vec::new();

        self.arena.envenomed.retain(|&id, ticks| {
            *ticks = ticks.saturating_sub(1);

            if ticks.is_multiple_of(BITE_TICKS) {
                bitten.push(id);
            }

            *ticks > 0
        });

        for id in bitten {
            self.venom_bite(id, AURA_BITE);
        }

        self.arena.scene.envenomed.clear();
        self.arena
            .scene
            .envenomed
            .extend(self.arena.envenomed.keys());
    }

    /// A bite of venom, which makes no sound until it kills.
    fn venom_bite(&mut self, id: u32, amount: f32) {
        let lenient = self.leniency.animals;
        let Some(animal) = self
            .map
            .object_by_id(id)
            .filter(|object| victims::is_animal(object))
        else {
            self.wear_down(id, amount);

            return;
        };

        if lenient {
            return;
        }

        animal.health -= amount;

        if animal.health <= 0.0 {
            self.hurt_animal(id, 0.0);
        }
    }

    /// Sends a zap after something random within reach. Says whether there was
    /// anything.
    pub(super) fn zap_near(
        &mut self,
        around: Vec2,
        reach: f32,
        by: Option<PlayerId>,
        links: u8,
    ) -> bool {
        let targets: Vec<(ZapTarget, Vec2)> = self
            .arena
            .scene
            .enemies
            .iter()
            .filter(|enemy| enemy.alive() && !enemy.species.unbreakable())
            .map(|enemy| (ZapTarget::Enemy(enemy.id), enemy.centre()))
            .chain(
                self.map
                    .objects()
                    .iter()
                    .filter(|object| object.structure.is_none() && gather::breakable(object))
                    .map(|object| (ZapTarget::Object(object.id), object.position)),
            )
            .filter(|(_, at)| at.distance(around) <= reach)
            .collect();

        if targets.is_empty() {
            return false;
        }

        let (target, at) = targets[self.rng.range(0, targets.len() as u32 - 1) as usize];

        self.arena.zaps.push(Zap {
            target,
            ticks: ZAP_TICKS,
            links,
            by,
        });
        self.arena.scene.beams.push(Beam {
            kind: BeamKind::Lightning,
            from: around,
            to: at,
            ticks: ZAP_SHOWN,
        });

        true
    }

    fn zap_position(&self, target: ZapTarget) -> Option<Vec2> {
        match target {
            ZapTarget::Enemy(id) => self
                .arena
                .scene
                .enemies
                .iter()
                .find(|enemy| enemy.id == id)
                .map(super::Enemy::centre),
            ZapTarget::Object(id) => self
                .map
                .objects()
                .iter()
                .find(|object| object.id == id)
                .map(|object| object.position),
        }
    }

    /// Zaps arrive a moment after they are sent, and may leap on meanwhile.
    pub(super) fn run_zaps(&mut self) {
        for mut zap in std::mem::take(&mut self.arena.zaps) {
            let Some(at) = self.zap_position(zap.target) else {
                continue;
            };

            if zap.links > 0 && self.rng.percent(CHAIN_PERCENT) {
                zap.links -= 1;
                self.zap_near(at, CHAIN_REACH, zap.by, zap.links);
                zap.links = 0;
            }

            zap.ticks -= 1;

            if zap.ticks > 0 {
                self.arena.zaps.push(zap);

                continue;
            }

            let holder = zap.by.or_else(|| self.players.keys().next().copied());
            let damage = holder.map_or(0.0, |id| self.damage_of(id));
            let damage = (damage / 3.0).ceil();

            self.sound(Sfx::Zap);

            match zap.target {
                ZapTarget::Enemy(id) => {
                    if let Some(index) = self
                        .arena
                        .scene
                        .enemies
                        .iter()
                        .position(|enemy| enemy.id == id)
                    {
                        let blow = Blow {
                            by: zap.by,
                            ..Blow::NOBODY
                        };

                        self.damage_enemy(index, damage, blow);
                    }
                }
                ZapTarget::Object(id) => self.wear_down(id, damage),
            }
        }
    }

    /// Lets ice go of what it holds, and says so once it has.
    pub(crate) fn thaw_objects(&mut self) {
        let mut free = Vec::new();

        for &id in &self.arena.chilled {
            let Some(object) = self.map.object_by_id(id) else {
                free.push(id);

                continue;
            };

            object.riddle.frozen = object.riddle.frozen.saturating_sub(1);

            if object.riddle.frozen == 0 {
                free.push(id);
                self.changes.push(Change::Riddle(id, object.riddle.clone()));
            }
        }

        for id in free {
            self.arena.chilled.remove(&id);
        }
    }

    /// Puts ice over an object, which cannot be used until it is gone.
    pub(crate) fn freeze_object(&mut self, id: u32, ticks: u16) {
        let Some(object) = self.map.object_by_id(id) else {
            return;
        };

        if object.name == crate::MIRROR {
            return;
        }

        object.riddle.frozen = ticks;

        if object.name == crate::CHEST_SMALL {
            object.riddle.burn = 0;
        }

        self.changes.push(Change::Riddle(id, object.riddle.clone()));
        self.arena.chilled.insert(id);
    }
}
