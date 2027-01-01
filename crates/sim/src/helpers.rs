//! Small things the rules share: taking from slots and how what walks is stopped.

use crate::combat;
use crate::map::{Area, Map};
use crate::{Player, Vec2, vec2};

/// Removes up to `needed` of an item from `slots`, counting `needed` down. Emptied
/// slots are cleared. Says whether anything was taken.
pub(crate) fn take_from(slots: &mut [Option<(String, u32)>], item: &str, needed: &mut u32) -> bool {
    let mut taken = false;

    for slot in slots {
        if *needed == 0 {
            break;
        }

        let Some((held, count)) = slot else {
            continue;
        };

        if held != item || *count == 0 {
            continue;
        }

        let part = (*count).min(*needed);

        *count -= part;
        *needed -= part;
        taken = true;

        if *count == 0 {
            *slot = None;
        }
    }

    taken
}

/// Whether a player can be moved there: water and solid objects stop them. One who
/// already stands on water may leave in any direction.
pub(crate) fn free(map: &Map, body: Area, from: Vec2, to: Vec2) -> bool {
    (map.walkable(to) || !map.walkable(from)) && !map.obstructed(body, from, to)
}

/// Where a move ends for what does not walk like a player: water and solid objects
/// stop it, but it slides along them.
pub(crate) fn blocked(map: &Map, body: Area, from: Vec2, to: Vec2) -> Vec2 {
    [to, vec2(to.x, from.y), vec2(from.x, to.y)]
        .into_iter()
        .find(|&end| free(map, body, from, end))
        .unwrap_or(from)
}

/// The speed a roll starts with: the way the player moves, else the way they face,
/// a little above level.
pub(crate) fn roll_impulse(player: &Player, speed: f32) -> Vec2 {
    let asked = player.fighter.roll_way;
    let way = asked
        .or_else(|| player.velocity.try_normalize())
        .unwrap_or_else(|| {
            let (sin, cos) = combat::ROLL_TILT.to_radians().sin_cos();
            let side = if player.facing_left { -1.0 } else { 1.0 };

            vec2(cos, -sin) * side
        });

    way * speed
}
