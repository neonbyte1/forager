//! Finding a way around what is solid, on the grid of tiles.

use std::collections::VecDeque;

use glam::{IVec2, Vec2};

use crate::map::{Area, Map, TILE, cell};

/// Tiles to every side of the start that are searched.
const REACH: i32 = 12;
const SIDE: i32 = REACH * 2 + 1;
/// Pixels between the points a straight line is tried at.
const PROBE: f32 = 8.0;
const STEPS: [IVec2; 4] = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y];

/// Whether `body` can go straight from one place to the other.
pub(crate) fn clear(map: &Map, body: Area, from: Vec2, to: Vec2) -> bool {
    let away = to - from;
    let probes = (away.length() / PROBE).ceil() as u32;

    (1..=probes).all(|number| {
        let at = from + away * (number as f32 / probes as f32);

        map.walkable(at) && !map.obstructed(body, from, at)
    })
}

/// The places to walk through to get from `from` to `to`, the next one last. Empty
/// if there is no way within reach.
pub(crate) fn route(map: &Map, body: Area, from: Vec2, to: Vec2) -> Vec<Vec2> {
    let start = cell(from);
    let goal = cell(to);
    let corner = start - IVec2::splat(REACH);
    let index = |at: IVec2| {
        let local = at - corner;

        (local.cmpge(IVec2::ZERO).all() && local.cmplt(IVec2::splat(SIDE)).all())
            .then(|| (local.y * SIDE + local.x) as usize)
    };
    let (Some(first), Some(last)) = (index(start), index(goal)) else {
        return Vec::new();
    };
    let middle = |at: IVec2| (at.as_vec2() + 0.5) * TILE;
    let mut blocked: Vec<bool> = (0..SIDE * SIDE)
        .map(|number| !map.walkable(middle(corner + IVec2::new(number % SIDE, number / SIDE))))
        .collect();

    for object in map.objects().iter().filter(|object| object.solid) {
        let area = object.area();
        // Where the middle of a tile may not be for the body to stay clear.
        let (min, max) = (area.min - body.max, area.max - body.min);
        let low = cell(min).max(corner);
        let high = cell(max).min(corner + IVec2::splat(SIDE - 1));

        for y in low.y..=high.y {
            for x in low.x..=high.x {
                let at = IVec2::new(x, y);
                let centre = middle(at);

                if centre.cmpgt(min).all()
                    && centre.cmplt(max).all()
                    && (object.silhouette.is_none() || object.shape().overlaps(body.at(centre)))
                    && let Some(number) = index(at)
                {
                    blocked[number] = true;
                }
            }
        }
    }

    let mut came = vec![None; blocked.len()];
    let mut open = VecDeque::from([start]);

    came[first] = Some(start);

    while let Some(at) = open.pop_front() {
        if at == goal {
            break;
        }

        for next in STEPS.map(|step| at + step) {
            if let Some(number) = index(next)
                && came[number].is_none()
                && (!blocked[number] || next == goal)
            {
                came[number] = Some(at);
                open.push_back(next);
            }
        }
    }

    if came[last].is_none() {
        return Vec::new();
    }

    let mut way = vec![to];
    let mut at = goal;

    while let Some(previous) = index(at).and_then(|number| came[number])
        && previous != start
    {
        way.push(middle(previous));
        at = previous;
    }

    way
}
