//! The crystal cave's lasers: from the emitters and the laser cart to the first thing
//! in the way, on from mirrors, thawing what is frozen.

use std::collections::BTreeSet;

use glam::{Vec2, vec2};

use super::plan::{Plan, plan};
use super::{KEY, Piece, Thing};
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
/// Ticks a mirror cannot turn again.
const TURN_TICKS: u8 = 15;
/// Ticks something frozen keeps thawing after the light leaves it.
const THAW_TICKS: u16 = 5;
/// A beam is this much wider than a line where it meets a key, which is small.
const KEY_SLACK: f32 = 3.0;
const BEAM_TICKS: u16 = 2;

impl World {
    /// Turns a mirror a quarter on.
    pub(crate) fn turn_mirror(&mut self, id: u32) {
        let Some(frame) = self.map.object_by_id(id).map(|mirror| mirror.frame) else {
            return;
        };

        self.twitch(id);

        if self.dungeon.turned.contains_key(&id) {
            return;
        }

        self.dungeon.turned.insert(id, TURN_TICKS);
        self.switch(id, frame / LIT * LIT + (frame + 1) % LIT);
    }

    pub(super) fn shine(&mut self, room: Area, pieces: &[Piece]) {
        self.dungeon.turned.retain(|_, ticks| {
            *ticks -= 1;

            *ticks > 0
        });

        let mut rays: Vec<(u32, Vec2, u8)> = pieces
            .iter()
            .filter_map(|piece| match piece.thing {
                Thing::Emitter => Some((piece.id, piece.position, piece.frame)),
                Thing::Cart
                    if matches!(plan(piece.instance), Some(Plan::Cart { laser: true, .. })) =>
                {
                    Some((piece.id, piece.position, NORTH))
                }
                _ => None,
            })
            .collect();

        if rays.is_empty() {
            return;
        }

        let mut lit = BTreeSet::new();
        let mut warmed = Vec::new();

        while let Some((source, from, quarter)) = rays.pop() {
            let way = WAYS[usize::from(quarter % LIT)];
            let hit = self.first_in_way(room, from, way, source);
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
                continue;
            };

            match struck.thing {
                // A mirror lit once is not followed again, or two would go on forever.
                Thing::Mirror if lit.insert(struck.id) => {
                    rays.push((struck.id, struck.position, struck.frame % LIT));
                }
                Thing::Door | Thing::Key | Thing::FrozenChest => warmed.push(struck.id),
                _ => {}
            }
        }

        for mirror in pieces.iter().filter(|piece| piece.thing == Thing::Mirror) {
            let frame = mirror.frame % LIT + if lit.contains(&mirror.id) { LIT } else { 0 };

            self.switch(mirror.id, frame);
        }

        for id in warmed {
            self.warm(id);
        }
    }

    fn warm(&mut self, id: u32) {
        // Only ice doors melt among doors.
        let thaws = self.instance_of(id).is_some_and(|instance| {
            matches!(
                plan(instance),
                Some(Plan::IceDoor { .. } | Plan::Key { frozen: true, .. }) | None
            )
        });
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

    /// The first solid thing or key on a straight way through a room, along an axis,
    /// and how far it is.
    fn first_in_way(&self, room: Area, from: Vec2, way: Vec2, source: u32) -> Option<(u32, f32)> {
        self.map
            .objects()
            .iter()
            .filter(|object| object.id != source && room.contains(object.position))
            .filter_map(|object| entry(object, from, way).map(|distance| (object.id, distance)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }
}

/// How far along `way` a beam from `from` meets the object, if it does.
fn entry(object: &Object, from: Vec2, way: Vec2) -> Option<f32> {
    let slack = if object.name == KEY {
        KEY_SLACK
    } else if object.solid {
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
