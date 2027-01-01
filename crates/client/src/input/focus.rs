//! Moving a pad's cursor between what a pointer could press.

use macroquad::prelude::*;

/// How much a step to the side counts against one straight ahead.
const ASIDE_WEIGHT: f32 = 2.0;
/// Less than this ahead is beside, in the screen's units.
const AHEAD: f32 = 1.0;

/// Where a screen sends a step its layout would not find: from, which way, to.
pub type Route = (Rect, Vec2, Rect);

/// Where a step in `direction` goes from `from`: where the screen says, else the
/// nearest spot that way, else round to the far end of the row or column.
pub fn step(spots: &[Rect], routes: &[Route], from: Vec2, direction: Vec2) -> Option<Vec2> {
    let here = spots.iter().find(|spot| spot.contains(from));
    let from = here.map_or(from, Rect::center);

    if let Some(here) = here
        && let Some((_, _, to)) = routes
            .iter()
            .find(|(area, way, _)| *way == direction && area.contains(here.center()))
    {
        return Some(to.center());
    }

    let ahead = spots
        .iter()
        .map(Rect::center)
        .filter_map(|centre| {
            let away = centre - from;
            let ahead = away.dot(direction);
            let aside = away.perp_dot(direction).abs();

            (ahead > AHEAD).then_some((ahead + aside * ASIDE_WEIGHT, centre))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, centre)| centre);

    ahead.or_else(|| {
        let here = here?;
        let across = here.size().dot(direction.perp().abs()) * 0.5;

        spots
            .iter()
            .map(Rect::center)
            .filter(|&centre| {
                let away = centre - from;

                away.dot(direction) < -AHEAD && away.perp_dot(direction).abs() <= across
            })
            .min_by(|a, b| a.dot(direction).total_cmp(&b.dot(direction)))
    })
}

/// Where a cursor on nothing goes: the middle of the nearest spot. `None` while it
/// is on one.
pub fn settle(spots: &[Rect], at: Vec2) -> Option<Vec2> {
    if spots.iter().any(|spot| spot.contains(at)) {
        return None;
    }

    spots
        .iter()
        .map(Rect::center)
        .min_by(|a, b| a.distance_squared(at).total_cmp(&b.distance_squared(at)))
}

#[cfg(test)]
mod tests;
