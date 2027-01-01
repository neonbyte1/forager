//! The locomotive and the way it finds along the rails, as in Forager 4.1.9.

use glam::{IVec2, Vec2, vec2};

use crate::Sfx;
use crate::build::RAILROAD;
use crate::gather::Change;
use crate::map::{Object, TILE, cell};
use crate::{PlayerId, World};

pub const LOCOMOTIVE: &str = "objLocomotive";
const SPEED: f32 = 2.25;
/// Ticks between two turns of direction.
const TURN_WAIT: u8 = 15;
/// The most rail tiles one stretch of the way takes.
const LONGEST: usize = 100;
/// A way of no more points than this does not move the train.
const SHORTEST: usize = 2;
const STEP_OFF_RINGS: i32 = 100;

/// Where a train is headed, in the game's numbering: east, south, west and north.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heading {
    East,
    South,
    West,
    North,
}

impl Heading {
    const fn step(self) -> IVec2 {
        match self {
            Self::East => IVec2::X,
            Self::South => IVec2::Y,
            Self::West => IVec2::NEG_X,
            Self::North => IVec2::NEG_Y,
        }
    }

    /// The heading of a direction held, if any.
    pub fn of(direction: Vec2) -> Option<Self> {
        if direction.x < 0.0 {
            Some(Self::West)
        } else if direction.x > 0.0 {
            Some(Self::East)
        } else if direction.y < 0.0 {
            Some(Self::North)
        } else if direction.y > 0.0 {
            Some(Self::South)
        } else {
            None
        }
    }
}

/// A player at the controls.
#[derive(Clone, Debug)]
pub(crate) struct Drive {
    train: u32,
    /// Places still to pass, the next one last.
    way: Vec<Vec2>,
    /// The heading to take up next.
    turn: Option<Heading>,
    /// The heading of the way under way.
    heading: Heading,
    wait: u8,
}

/// The shape of the rail in a tile: straight across, straight up, and the bends to
/// north-east, north-west, south-east and south-west.
fn shape(east: bool, north: bool, west: bool, south: bool) -> u8 {
    match (east, north, west, south) {
        (false, true, false, false) | (false, false, false, true) | (false, true, false, true) => 2,
        (true, true, false, false) => 3,
        (false, true, true, false) => 4,
        (true, false, false, true) => 5,
        (false, false, true, true) => 6,
        _ => {
            let (sideways, upright) = (east || west, north || south);
            let mut shape = if upright { 2 } else { 1 };

            if sideways {
                shape = 1;
            }

            if west && south {
                shape = 6;
            }

            if east && south {
                shape = 5;
            }

            if west && north {
                shape = 4;
            }

            if east && north {
                shape = 3;
            }

            shape
        }
    }
}

/// Where the first step from a tile of this shape goes, and the heading after it.
/// `None` for a heading the shape does not let leave.
fn leave(shape: u8, heading: Heading) -> Option<IVec2> {
    use Heading::{East, North, South, West};

    let fits = match shape {
        1 => matches!(heading, East | West),
        2 => matches!(heading, South | North),
        3 => matches!(heading, North | East),
        4 => matches!(heading, West | North),
        5 => matches!(heading, South | East),
        // The game lets no train out of this bend to the west.
        6 => heading == South,
        _ => false,
    };

    fits.then(|| heading.step())
}

/// How a bend turns a train that runs into it.
fn turn(shape: u8, heading: Heading) -> (Heading, IVec2) {
    use Heading::{East, North, South, West};

    let next = match (shape, heading) {
        (3, West) | (4, East) => Some(North),
        (3, South) | (5, North) => Some(East),
        (4, South) | (6, North) => Some(West),
        (5, West) | (6, East) => Some(South),
        _ => None,
    };

    match next {
        Some(next) => (next, next.step()),
        // Straights carry on, and a bend met the other way climbs on north.
        None => match shape {
            1 => (
                heading,
                if matches!(heading, East | West) {
                    heading.step()
                } else {
                    IVec2::ZERO
                },
            ),
            2 => (
                heading,
                if matches!(heading, North | South) {
                    heading.step()
                } else {
                    IVec2::ZERO
                },
            ),
            3 | 4 => (heading, IVec2::NEG_Y),
            _ => (heading, IVec2::ZERO),
        },
    }
}

impl World {
    fn rail_at(&self, at: IVec2) -> bool {
        self.map.floor_at(at) == Some(RAILROAD)
    }

    fn rail_shape(&self, at: IVec2) -> Option<u8> {
        self.rail_at(at).then(|| {
            shape(
                self.rail_at(at + IVec2::X),
                self.rail_at(at + IVec2::NEG_Y),
                self.rail_at(at + IVec2::NEG_X),
                self.rail_at(at + IVec2::Y),
            )
        })
    }

    /// The places along the rails from a position, in the order passed.
    pub(crate) fn railway(&self, from: Vec2, heading: Heading) -> Vec<Vec2> {
        let start = cell(from);
        let mut way = vec![from];
        let Some(step) = self
            .rail_shape(start)
            .and_then(|shape| leave(shape, heading))
        else {
            return way;
        };
        let mut at = start + step;
        let mut heading = heading;
        let mut first = None;

        for _ in 0..LONGEST {
            let Some(shape) = self.rail_shape(at) else {
                break;
            };

            way.push((at.as_vec2() + 0.5) * TILE);

            let first = *first.get_or_insert(at);
            let (next, step) = turn(shape, heading);

            heading = next;
            at += step;

            if at == first {
                break;
            }
        }

        way
    }

    /// Boards a train, or steps off it.
    pub(crate) fn board(&mut self, player: PlayerId, train: u32) -> bool {
        if self.drives.contains_key(&player) {
            return self.step_off(player);
        }

        if self.drives.values().any(|drive| drive.train == train) {
            return false;
        }

        let Some(at) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == train && object.name == LOCOMOTIVE)
            .map(|object| object.position)
        else {
            return false;
        };
        let Some(rider) = self.players.get_mut(&player) else {
            return false;
        };

        rider.fighter.riding = true;
        rider.position = at;
        self.sound(Sfx::LocomotiveBoard);
        self.drives.insert(
            player,
            Drive {
                train,
                way: Vec::new(),
                turn: None,
                heading: Heading::East,
                wait: 0,
            },
        );

        true
    }

    /// Whether a player drives a train.
    pub fn is_driving(&self, player: PlayerId) -> bool {
        self.drives.contains_key(&player)
    }

    /// Stops the train and puts the driver on the nearest free ground.
    pub(crate) fn step_off(&mut self, player: PlayerId) -> bool {
        let Some(drive) = self.drives.remove(&player) else {
            return false;
        };
        let train = self.map.object_by_id(drive.train).map(|object| {
            object.solid = true;

            object.position
        });
        let Some(at) = train.or_else(|| self.players.get(&player).map(|rider| rider.position))
        else {
            return false;
        };
        let open = |to: Vec2| {
            self.map.walkable(to)
                && !self
                    .map
                    .objects()
                    .iter()
                    .any(|object| object.solid && object.area().contains(to))
        };
        let beside = (1..=STEP_OFF_RINGS)
            .flat_map(|ring| {
                let far = ring as f32 * TILE;

                [
                    at + vec2(0.0, -far),
                    at + vec2(-far, 0.0),
                    at + vec2(0.0, far),
                    at + vec2(far, 0.0),
                ]
            })
            .find(|&to| open(to))
            .unwrap_or(at);

        if let Some(rider) = self.players.get_mut(&player) {
            rider.fighter.riding = false;
            rider.position = beside;
            rider.velocity = Vec2::ZERO;
        }

        true
    }

    /// The held direction of a driver, which is where the train turns to.
    pub(crate) fn steer_train(&mut self, player: PlayerId, direction: Vec2) {
        let Some(drive) = self.drives.get_mut(&player) else {
            return;
        };

        if drive.wait == 0
            && let Some(heading) = Heading::of(direction)
        {
            drive.turn = Some(heading);
            drive.wait = TURN_WAIT;
        }
    }

    /// One tick of every train somebody drives.
    pub(crate) fn run_trains(&mut self) {
        let riders: Vec<PlayerId> = self.drives.keys().copied().collect();

        for player in riders {
            let Some(mut drive) = self.drives.remove(&player) else {
                continue;
            };

            if !self.players.contains_key(&player) {
                continue;
            }

            let Some(at) = self
                .map
                .objects()
                .iter()
                .find(|object| object.id == drive.train)
                .map(|object: &Object| object.position)
            else {
                if let Some(rider) = self.players.get_mut(&player) {
                    rider.fighter.riding = false;
                }

                continue;
            };

            drive.wait = drive.wait.saturating_sub(1);

            if let Some(heading) = drive.turn.take() {
                let mut way = self.railway(at, heading);

                drive.heading = heading;

                if way.len() > SHORTEST {
                    way.reverse();
                    way.pop();
                    drive.way = way;
                } else {
                    // It keeps trying until another heading is chosen.
                    drive.way.clear();
                    drive.turn = Some(heading);
                }
            }

            let moved = self.roll_train(drive.train, at, &mut drive.way);

            if moved && drive.way.is_empty() {
                drive.turn = Some(drive.heading);
            }

            if let Some(rider) = self.players.get_mut(&player) {
                rider.position = self
                    .map
                    .objects()
                    .iter()
                    .find(|object| object.id == drive.train)
                    .map_or(at, |object| object.position);
                rider.fighter.riding = true;
            }

            self.drives.insert(player, drive);
        }
    }

    fn roll_train(&mut self, train: u32, from: Vec2, way: &mut Vec<Vec2>) -> bool {
        let mut left = SPEED;
        let mut at = from;

        while left > 0.0 {
            let Some(&next) = way.last() else {
                break;
            };
            let away = next - at;
            let distance = away.length();

            if distance <= left {
                at = next;
                left -= distance;
                way.pop();
            } else {
                at += away / distance * left;
                left = 0.0;
            }
        }

        if at == from {
            return false;
        }

        let Some(object) = self.map.object_by_id(train) else {
            return false;
        };
        // The picture looks back the way it came: east, north, west and south.
        let back = from - at;
        let frame = if back.x.abs() >= back.y.abs() {
            if back.x >= 0.0 { 0 } else { 2 }
        } else if back.y < 0.0 {
            1
        } else {
            3
        };

        object.position = at;
        object.solid = false;
        self.changes.push(Change::Moved(train, at));
        self.switch(train, frame);

        true
    }
}
