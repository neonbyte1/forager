//! The ground of a level of the Void and what stands on it (`VoidControl`).

use glam::{IVec2, Vec2};

use super::VOID_PORTAL;
use crate::combat::Species;
use crate::land::shape;
use crate::map::{Map, Tile, cell};
use crate::registry;
use crate::rng::Rng;
use crate::{World, vec2};

/// Tiles along the side of the square the floor is drawn in.
const FIELD: i32 = 60;
const ROOMS: (u32, u32) = (12, 15);
const ROOM_SIDE: (u32, u32) = (7, 15);
const LINE_WIDTH: (u32, u32) = (3, 7);
/// Percent of floor tiles that are decorated, and the decorations.
const DETAIL_PERCENT: u32 = 12;
const DETAILS: u32 = 24;
/// The tiles a player is put on when the one they came from is not floor.
const LANDING: (u32, u32) = (2, 58);
/// Side of the room the original's Void lies in.
const ROOM_PIXELS: u32 = 1344;
const RESOURCES_BASE: f32 = 80.0;
const RESOURCES_PER_LEVEL: f32 = 1.5;
const RESOURCE_LEVEL_CAP: u32 = 150;
const ENEMIES_BASE: f32 = 10.0;
const ENEMIES_PER_LEVEL: f32 = 2.2;
/// Failed tries after which no more of a sort turn up.
const FAILURES: usize = 180;
/// Spawn entries that stock a level: void roses, volcano rocks, void stone,
/// crystals and dig spots, in the shares of the original's list.
const RESOURCES: [u8; 10] = [37, 37, 28, 28, 27, 38, 38, 22, 22, 32];
/// Uranium joins them from this level on.
const URANIUM: (u32, u8) = (6, 47);
/// The enemies up to each level, by spawn entry; the last for all further ones.
const ENEMIES: [(u32, &[u8]); 8] = [
    (4, &[13, 36, 12, 35]),
    (9, &[13, 36, 12, 18, 39, 35]),
    (14, &[13, 36, 12, 18, 39, 40, 35]),
    (19, &[36, 12, 18, 39, 40, 26, 41, 35]),
    (24, &[36, 12, 18, 39, 40, 26, 41, 45, 35]),
    (29, &[36, 12, 18, 39, 40, 26, 41, 45, 42, 35]),
    (34, &[12, 18, 39, 40, 26, 41, 45, 42, 43, 35]),
    (u32::MAX, &[40, 41, 45, 42, 43, 44, 35]),
];

/// The floor of a fresh level, as whether each cell of the field has any.
fn floor(rng: &mut Rng) -> Vec<bool> {
    let mut floor = vec![false; (FIELD * FIELD) as usize];
    let rooms = rng.range(ROOMS.0, ROOMS.1) as usize;
    let mut centres: Vec<Vec2> = Vec::with_capacity(rooms);
    let mut links = Vec::with_capacity(rooms);

    for room in 0..rooms {
        let side = rng.range(ROOM_SIDE.0, ROOM_SIDE.1) as f32;
        let half = side / 2.0;
        let mut along = || (rng.range(0, FIELD as u32) as f32).clamp(half, FIELD as f32 - half);
        let centre = vec2(along(), along());
        let corner = (centre - half).floor().as_ivec2();

        for column in corner.x..corner.x + side as i32 {
            for row in corner.y..corner.y + side as i32 {
                set(&mut floor, IVec2::new(column, row));
            }
        }

        if room > 0 {
            links.push((room, rng.range(0, room as u32 - 1) as usize));
        }

        centres.push(centre);
    }

    for (from, to) in links {
        let width = rng.range(LINE_WIDTH.0, LINE_WIDTH.1) as f32;

        line(&mut floor, centres[from], centres[to], width);
    }

    floor
}

fn index(at: IVec2) -> Option<usize> {
    (at.cmpge(IVec2::ZERO).all() && at.cmplt(IVec2::splat(FIELD)).all())
        .then(|| (at.x * FIELD + at.y) as usize)
}

fn set(floor: &mut [bool], at: IVec2) {
    if let Some(index) = index(at) {
        floor[index] = true;
    }
}

/// A thick line: every cell whose middle is within half the width of it.
fn line(floor: &mut [bool], from: Vec2, to: Vec2, width: f32) {
    let along = to - from;

    for column in 0..FIELD {
        for row in 0..FIELD {
            let middle = vec2(column as f32 + 0.5, row as f32 + 0.5);
            let share = (middle - from).dot(along) / along.length_squared();

            if (0.0..=1.0).contains(&share) && middle.distance(from + along * share) <= width / 2.0
            {
                set(floor, IVec2::new(column, row));
            }
        }
    }
}

/// The map of a fresh level and where the players stand on it, who came from
/// `from`.
pub(super) fn ground(rng: &mut Rng, from: Vec2) -> (Map, Vec2) {
    let mut floor = floor(rng);
    let is_floor = |floor: &[bool], at: IVec2| index(at).is_some_and(|index| floor[index]);
    let mut stand = cell(from);

    while !is_floor(&floor, stand) {
        let mut along = || rng.range(LANDING.0, LANDING.1) as i32;

        stand = IVec2::new(along(), along());
    }

    for offset in [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE] {
        set(&mut floor, stand + offset);
    }

    let side = crate::map::MAP_TILES as i32;
    let mut tiles = vec![Tile::default(); (side * side) as usize];

    for column in 0..FIELD {
        for row in 0..FIELD {
            let at = IVec2::new(column, row);

            if !is_floor(&floor, at) {
                continue;
            }

            let detail = if rng.range(0, 100) <= DETAIL_PERCENT {
                rng.range(0, DETAILS) as u8
            } else {
                0
            };

            tiles[(column * side + row) as usize] = Tile {
                ground: shape(|across, down| is_floor(&floor, at + IVec2::new(across, down))),
                detail,
            };
        }
    }

    (Map::void_zone(tiles), World::void_cell(stand))
}

impl World {
    /// Puts the resources and enemies of a level on its floor.
    pub(super) fn stock_void(&mut self, level: u32) {
        let mut wanted =
            (RESOURCES_BASE + level.min(RESOURCE_LEVEL_CAP) as f32 * RESOURCES_PER_LEVEL) as u32;
        let mut failures = 0;

        while wanted > 0 && failures < FAILURES {
            let extra = level >= URANIUM.0;
            let pick =
                self.rng
                    .range(0, RESOURCES.len() as u32 - u32::from(!extra)) as usize;
            let entry = RESOURCES.get(pick).copied().unwrap_or(URANIUM.1);

            if self.spawn_void(entry) {
                wanted -= 1;
            } else {
                failures += 1;
            }
        }

        let pool = ENEMIES
            .iter()
            .find(|&&(below, _)| level < below)
            .map_or(ENEMIES[ENEMIES.len() - 1].1, |&(_, pool)| pool);
        let mut wanted = (ENEMIES_BASE + level as f32 * ENEMIES_PER_LEVEL) as u32;
        let mut failures = 0;

        while wanted > 0 && failures < FAILURES {
            let entry = self.rng.pick(pool).unwrap_or(pool[0]);

            if self.spawn_void(entry) {
                wanted -= 1;
            } else {
                failures += 1;
            }
        }

        // A crowded floor gets the rest on top of those already there.
        if failures >= FAILURES {
            for _ in 0..wanted.div_ceil(2) {
                let enemies = self.enemies();

                if enemies.is_empty() {
                    break;
                }

                let last = enemies.len() as u32 - 1;
                let pick = self.rng.range(0, last) as usize;
                let (species, at) = (self.enemies()[pick].species, self.enemies()[pick].position);

                self.spawn_void_enemy(species, at);
            }
        }
    }

    fn spawn_void_enemy(&mut self, species: Species, at: Vec2) {
        let id = self.appear(species, at);

        // There is no day to bury them.
        self.harden_skeleton(id, false);
    }

    /// `ResourceSpawn` in the Void: anywhere in the room, off the floor not at all.
    fn spawn_void(&mut self, entry: u8) -> bool {
        let Some(name) = registry::spawns()
            .get(usize::from(entry))
            .map(|spawn| spawn.object)
        else {
            return false;
        };
        let mut along = || self.rng.range(0, ROOM_PIXELS) as f32;
        let at = Self::void_cell(cell(vec2(along(), along())));

        if !self.void_ground(at) || !self.clear_for_spawn(name, at, 0) {
            return false;
        }

        match Species::of(name) {
            Some(species) => {
                self.spawn_void_enemy(species, at);

                true
            }
            None => name != VOID_PORTAL && self.create(name, at).is_some(),
        }
    }
}
