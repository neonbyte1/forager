//! The crystal cave's lasers: from the emitters and the laser cart to the first thing
//! in the way, on from mirrors, and on again from what is frozen and struck, which is
//! the only way keys and chests thaw.

use crate::Sfx;
use std::collections::BTreeSet;

use glam::{Vec2, vec2};

use super::plan::{Plan, plan};
use super::{Piece, Thing};
use crate::map::Area;
use crate::{Beam, BeamKind, ICE, Object, World};

/// The ways of a quarter turn counterclockwise from east, on a screen whose y runs
/// down.
const WAYS: [Vec2; 4] = [
    vec2(1.0, 0.0),
    vec2(0.0, -1.0),
    vec2(-1.0, 0.0),
    vec2(0.0, 1.0),
];
const NORTH: u8 = 1;
/// A mirror's frame is the way it faces, and this more while it is lit.
const LIT: u8 = 4;
/// Ticks a mirror cannot turn again, and before it sends a mark on.
const TURN_TICKS: u8 = 15;
const SETTLE_TICKS: u8 = 20;
/// Ticks something frozen that was struck goes on sending rays.
const MARK_TICKS: u16 = 5;
/// A beam is this much wider than a line where it meets a key, which is small.
const KEY_SLACK: f32 = 3.0;
const BEAM_TICKS: u16 = 2;
/// Ticks an ice door's thaw goes on after the light leaves it.
const THAW_TICKS: u16 = 5;

impl World {
    /// Turns a mirror a quarter on.
    pub(crate) fn turn_mirror(&mut self, id: u32) {
        let Some(frame) = self.map.object_by_id(id).map(|mirror| mirror.frame) else {
            return;
        };

        if self.dungeon.turned.contains_key(&id) {
            return;
        }

        self.dungeon.turned.insert(id, TURN_TICKS);
        self.dungeon.unsettled.insert(id, SETTLE_TICKS);
        self.twitch(id);
        self.switch(id, frame / LIT * LIT + (frame + 1) % LIT);
        self.sound(Sfx::PillarDown);
    }

    /// A mirror that is struck shakes and takes a moment to send light on again.
    pub(crate) fn shake_mirror(&mut self, id: u32) {
        self.dungeon.unsettled.insert(id, SETTLE_TICKS);
        self.twitch(id);
    }

    fn settle(&mut self) {
        let run_down = |ticks: &mut u8| {
            *ticks -= 1;

            *ticks > 0
        };

        self.dungeon.turned.retain(|_, ticks| run_down(ticks));
        self.dungeon.unsettled.retain(|_, ticks| run_down(ticks));
    }

    pub(super) fn shine(&mut self, room: Area, pieces: &[Piece]) {
        self.settle();

        // Sources, the way they shine and whether they are the laser cart.
        let mut rays: Vec<(u32, Vec2, u8, bool)> = pieces
            .iter()
            .filter_map(|piece| match piece.thing {
                Thing::Emitter => Some((piece.id, piece.position, piece.frame, false)),
                Thing::Cart
                    if matches!(plan(piece.instance), Some(Plan::Cart { laser: true, .. })) =>
                {
                    Some((piece.id, piece.position, NORTH, true))
                }
                _ => None,
            })
            .collect();
        let mut lit = BTreeSet::new();
        let mut warmed = Vec::new();

        while let Some((source, from, quarter, cart)) = rays.pop() {
            let way = WAYS[usize::from(quarter % LIT)];
            let hit = self.first_in_way(room, from, way, source, false);
            let reach = hit.map_or_else(
                || (room.max - room.min).dot(way.abs()),
                |(_, distance)| distance,
            );

            self.arena_beam(Beam {
                kind: BeamKind::Laser,
                from,
                to: from + way * reach,
                ticks: BEAM_TICKS,
            });

            let Some(struck) = hit.and_then(|(id, _)| pieces.iter().find(|piece| piece.id == id))
            else {
                // The laser cart marks mirrors and ice alone.
                if !cart && let Some((id, _)) = hit {
                    self.mark(id);
                }

                continue;
            };
            let settled = !self.dungeon.unsettled.contains_key(&source);

            match struck.thing {
                // A mirror lit once is not followed again, or two would go on forever.
                Thing::Mirror => {
                    if settled && lit.insert(struck.id) && !struck.frozen {
                        rays.push((struck.id, struck.position, struck.frame % LIT, false));
                    }
                }
                Thing::Door => warmed.push(struck.id),
                _ if !cart => self.mark(struck.id),
                _ => {}
            }
        }

        self.relay(room, pieces, &mut lit, &mut warmed);

        for mirror in pieces.iter().filter(|piece| piece.thing == Thing::Mirror) {
            let shines = lit.contains(&mirror.id) && !mirror.frozen;
            let frame = mirror.frame % LIT + if shines { LIT } else { 0 };

            self.switch(mirror.id, frame);
        }

        for id in warmed {
            self.warm(id);
        }
    }

    /// Notes something frozen as struck by light, which makes it a source itself.
    fn mark(&mut self, id: u32) {
        let frozen = self
            .map
            .object_by_id(id)
            .is_some_and(|object| object.riddle.frozen > 0);

        if frozen {
            self.dungeon.marked.insert(id, MARK_TICKS);
        }
    }

    /// Whatever is frozen and marked shines the four ways. What that strikes is
    /// marked in turn, and a frozen chest or key loses a tick of its ice.
    fn relay(
        &mut self,
        room: Area,
        pieces: &[Piece],
        lit: &mut BTreeSet<u32>,
        warmed: &mut Vec<u32>,
    ) {
        self.dungeon.marked.retain(|_, ticks| {
            *ticks = ticks.saturating_sub(1);

            *ticks > 0
        });

        let sources: Vec<(u32, Vec2)> = self
            .map
            .objects()
            .iter()
            .filter(|object| room.contains(object.position))
            .filter(|object| {
                // A key once struck shines on until it is free.
                object.riddle.frozen > 0 && self.dungeon.marked.contains_key(&object.id)
                    || self.dungeon.lit_keys.contains(&object.id) && object.riddle.thawed < ICE
            })
            .map(|object| (object.id, object.position))
            .collect();

        for (source, from) in sources {
            for way in WAYS {
                let hit = self.first_in_way(room, from, way, source, true);
                let reach = hit.map_or_else(
                    || (room.max - room.min).dot(way.abs()),
                    |(_, distance)| distance,
                );

                self.arena_beam(Beam {
                    kind: BeamKind::Laser,
                    from,
                    to: from + way * reach,
                    ticks: BEAM_TICKS,
                });

                let Some((id, _)) = hit else {
                    continue;
                };

                match pieces
                    .iter()
                    .find(|piece| piece.id == id)
                    .map(|piece| piece.thing)
                {
                    Some(Thing::Mirror) => {
                        lit.insert(id);
                    }
                    Some(Thing::Door) => warmed.push(id),
                    Some(Thing::FrozenChest) => self.thaw_by_light(id),
                    Some(Thing::Key) => {
                        self.dungeon.lit_keys.insert(id);
                        self.thaw_by_light(id);
                    }
                    _ => self.mark(id),
                }
            }
        }
    }

    /// Takes a tick's worth of ice off a frozen key or chest.
    fn thaw_by_light(&mut self, id: u32) {
        let Some(object) = self.map.object_by_id(id) else {
            return;
        };

        if object.riddle.thawed >= ICE {
            return;
        }

        object.riddle.thawed = (object.riddle.thawed + 1.0).min(ICE);

        let thawed = object.riddle.thawed;
        let found = [super::KEY, super::FROZEN_SMALL].contains(&object.name.as_str());

        // A key or chest out of its ice is a find.
        if thawed >= ICE && found {
            self.sound(Sfx::Secret);
        }

        if thawed >= ICE || thawed % 18.0 == 0.0 {
            self.remember(id, |_| {});
        }
    }

    fn warm(&mut self, id: u32) {
        // Only ice doors melt among doors.
        let thaws = self
            .instance_of(id)
            .is_some_and(|instance| matches!(plan(instance), Some(Plan::IceDoor { .. })));
        let Some(object) = self.map.object_by_id(id) else {
            return;
        };

        if !thaws || object.riddle.thawed >= ICE {
            return;
        }

        if object.riddle.burn == 0 {
            self.remember(id, |riddle| riddle.burn = THAW_TICKS);
        } else {
            object.riddle.burn = THAW_TICKS;
        }
    }

    /// The first solid thing on a straight way through a room, along an axis, and
    /// how far it is. A relay's rays also stop at frozen keys.
    fn first_in_way(
        &self,
        room: Area,
        from: Vec2,
        way: Vec2,
        source: u32,
        keys: bool,
    ) -> Option<(u32, f32)> {
        self.map
            .objects()
            .iter()
            .filter(|object| object.id != source && room.contains(object.position))
            .filter_map(|object| entry(object, from, way, keys).map(|far| (object.id, far)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }
}

/// How far along `way` a beam from `from` meets the object, if it does.
fn entry(object: &Object, from: Vec2, way: Vec2, keys: bool) -> Option<f32> {
    let slack = if keys && object.name == crate::KEY && object.riddle.thawed < ICE {
        KEY_SLACK
    } else if object.solid && !super::lets_through(object) {
        0.0
    } else {
        return None;
    };
    let area = object.area();
    let (across, low, high) = if way.y == 0.0 {
        (from.y, area.min.y, area.max.y)
    } else {
        (from.x, area.min.x, area.max.x)
    };

    if across < low - slack || across >= high + slack {
        return None;
    }

    let distance = if way.x > 0.0 {
        area.min.x - from.x
    } else if way.x < 0.0 {
        from.x - area.max.x
    } else if way.y > 0.0 {
        area.min.y - from.y
    } else {
        from.y - area.max.y
    };

    (distance >= 0.0).then_some(distance)
}
