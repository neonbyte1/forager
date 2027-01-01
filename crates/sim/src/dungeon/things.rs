//! What moves or can be taken: boss keys, minecarts, fire turrets and fairies.

use glam::{Vec2, vec2};

use super::plan::{DOWN, LEFT, Plan, RIGHT, UP, plan};
use super::{Piece, Thing};
use crate::map::Area;
use crate::{Object, PlayerId, ShotKind, World};

/// A key stays this near its player, and closes this share of the rest each tick.
const FOLLOW: f32 = 16.0;
const FOLLOW_SHARE: f32 = 0.12;
const CART_SPEED: f32 = 2.25;
/// How far ahead of its middle a cart meets what is in the way.
const CART_NOSE: f32 = 8.0;
/// Ticks between two shots of a turret, the lowest and the highest.
const GUN_TICKS: (u32, u32) = (120, 240);
const MUZZLE: f32 = 16.0;
const TURRET_HEARTS: u8 = 1;
const BOTTLE: &str = "Forager.bottle";
const BOTTLED_FAIRY: &str = "Forager.bottledfairy";

/// Where a minecart is on its path.
#[derive(Clone, Copy)]
pub(crate) struct Ride {
    /// The point it goes to, or goes to next.
    next: usize,
    onward: bool,
    moving: bool,
    rider: Option<PlayerId>,
}

impl Default for Ride {
    fn default() -> Self {
        Self {
            next: 1,
            onward: true,
            moving: false,
            rider: None,
        }
    }
}

/// When a turret shoots.
#[derive(Clone, Copy)]
pub(crate) struct Gun {
    /// Rolled once, the first time somebody comes.
    period: u16,
    wait: u16,
}

impl World {
    /// A frozen key can be carried too, which is how it gets into a laser: none
    /// can reach where the crystal cave's lies.
    pub(super) fn take_key(&mut self, player: PlayerId, key: &Object) {
        self.dungeon.carried.insert(key.id, player);
    }

    pub(super) fn follow_keys(&mut self, room: Area, pieces: &[Piece]) {
        for key in pieces.iter().filter(|piece| piece.thing == Thing::Key) {
            let Some(&carrier) = self.dungeon.carried.get(&key.id) else {
                continue;
            };
            let Some(player) = self
                .players
                .get(&carrier)
                .filter(|player| player.fighter.dead == 0 && room.contains(player.position))
            else {
                // Left where it was for the next who takes it.
                self.dungeon.carried.remove(&key.id);

                continue;
            };
            let away = player.position - key.position;
            let excess = away.length() - FOLLOW;

            if excess > 0.5 {
                let step = away.normalize() * excess * FOLLOW_SHARE.max(1.0 / excess);

                self.move_object(key.id, key.position + step);
            }
        }
    }

    /// Gets into a standing cart, which sets off.
    pub(super) fn ride(&mut self, player: PlayerId, cart: &Object) {
        let ride = self.dungeon.carts.entry(cart.id).or_default();

        if !ride.moving {
            ride.moving = true;
            ride.rider = Some(player);

            if let Some(player) = self.players.get_mut(&player) {
                player.fighter.riding = true;
            }
        }
    }

    pub(super) fn move_carts(&mut self) {
        let moving: Vec<(u32, Ride)> = self
            .dungeon
            .carts
            .iter()
            .filter(|(_, ride)| ride.moving)
            .map(|(&id, &ride)| (id, ride))
            .collect();

        for (id, mut ride) in moving {
            let Some(Plan::Cart { path, .. }) = self.instance_of(id).and_then(plan) else {
                continue;
            };
            let Some(from) = self.map.object_by_id(id).map(|cart| cart.position) else {
                continue;
            };
            let target = self.corner_of(from) + path[ride.next];
            let away = target - from;
            let to = if away.length() <= CART_SPEED {
                target
            } else {
                from + away.normalize() * CART_SPEED
            };

            // Only what lies on the rails counts: the cart passes under mirrors.
            let nose = to + away.normalize_or_zero() * CART_NOSE;
            let blocked = self
                .map
                .objects()
                .iter()
                .any(|object| object.id != id && object.solid && object.area().contains(nose));

            if blocked {
                // Back the way it came next time.
                ride.moving = false;
                ride.next = if ride.onward {
                    ride.next - 1
                } else {
                    ride.next + 1
                };
                ride.onward = !ride.onward;
            } else {
                self.move_object(id, to);

                if to == target {
                    let end = if ride.onward { path.len() - 1 } else { 0 };

                    if ride.next == end {
                        ride.moving = false;
                        ride.onward = !ride.onward;
                    }

                    ride.next = if ride.onward {
                        ride.next + 1
                    } else {
                        ride.next - 1
                    };
                }
            }

            self.carry(&mut ride, id);
            self.dungeon.carts.insert(id, ride);
        }
    }

    /// Takes the rider along, or lets them off.
    fn carry(&mut self, ride: &mut Ride, cart: u32) {
        let Some(rider) = ride.rider else {
            return;
        };
        let Some(at) = self.map.object_by_id(cart).map(|cart| cart.position) else {
            return;
        };
        let Some(player) = self.players.get_mut(&rider) else {
            ride.rider = None;

            return;
        };

        if player.fighter.dead > 0 {
            player.fighter.riding = false;
            ride.rider = None;

            return;
        }

        player.position = at;
        player.fighter.riding = ride.moving;

        if !ride.moving {
            ride.rider = None;
        }
    }

    /// Turrets shoot while a player is in their part of the dungeon.
    pub(super) fn fire_turrets(&mut self, pieces: &[Piece]) {
        for turret in pieces.iter().filter(|piece| piece.thing == Thing::Turret) {
            if !self.watched(turret.position) {
                continue;
            }

            let mut gun = match self.dungeon.turrets.get(&turret.id) {
                Some(&gun) => gun,
                None => {
                    let period = self.rng.range(GUN_TICKS.0, GUN_TICKS.1) as u16;

                    Gun {
                        period,
                        wait: period,
                    }
                }
            };

            gun.wait -= 1;

            if gun.wait == 0 {
                gun.wait = gun.period;

                let way = match turret.frame {
                    UP => vec2(0.0, -1.0),
                    DOWN => vec2(0.0, 1.0),
                    LEFT => vec2(-1.0, 0.0),
                    RIGHT => vec2(1.0, 0.0),
                    _ => Vec2::ZERO,
                };

                self.hurl(
                    ShotKind::Fireball,
                    turret.position + way * MUZZLE,
                    way * ShotKind::FIRE_START,
                    TURRET_HEARTS,
                );
            }

            self.dungeon.turrets.insert(turret.id, gun);
        }
    }

    /// Whether a player is in the part of a dungeon a position is in.
    fn watched(&self, position: Vec2) -> bool {
        self.map
            .rooms()
            .iter()
            .flat_map(|room| &room.zones)
            .filter(|zone| zone.contains(position))
            .any(|zone| {
                self.players
                    .values()
                    .any(|player| zone.contains(player.position))
            })
    }

    /// A fairy goes into an empty bottle held out to it, else heals.
    pub(super) fn touch_fairy(&mut self, player: PlayerId, fairy: &Object) {
        let Some(found) = self.players.get(&player) else {
            return;
        };
        let (selected, hp, at) = (found.selected, found.fighter.hp, found.position);

        if self.held_item(at, selected) == Some(BOTTLE) && self.use_up(BOTTLE) {
            if !self.stow(BOTTLED_FAIRY, 1) {
                self.drop_item(BOTTLED_FAIRY.to_owned(), 1, at);
            }

            self.report_inventory();
        } else if hp < self.vitals.max_hp {
            self.heal(player, self.vitals.max_hp.div_ceil(2));
        } else {
            return;
        }

        self.remove_object(fairy.id);
    }
}
