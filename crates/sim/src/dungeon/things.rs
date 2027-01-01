//! What moves or can be taken: boss keys, minecarts, fire turrets and fairies.

use crate::Sfx;
use glam::{Vec2, vec2};

use super::plan::{DOWN, LEFT, Plan, RIGHT, UP, plan};
use super::{Piece, Thing, Tint};
use crate::map::Area;
use crate::{Object, PlayerId, ShotKind, World};

const CART_SPEED: f32 = 2.25;
/// Where a rider is put at the end of a path, and back at its start.
const ARRIVED: Vec2 = Vec2::new(0.0, 12.0);
const BOUNCED: Vec2 = Vec2::new(0.0, 8.0);
/// Walls the cart goes through.
pub(super) const TUNNEL: &str = "objTunnel";
/// A key this near its door is used up.
const KEY_AT_DOOR: f32 = 8.0;
/// A key closes this share of its way each tick.
const KEY_PACE: f32 = 30.0;
/// Seconds between two shots of a turret, the fewest and the most.
const GUN_SECONDS: (f32, f32) = (2.0, 4.0);
const TICKS_PER_SECOND: f32 = 60.0;
const MUZZLE: f32 = 16.0;
const TURRET_HEARTS: u8 = 1;
const BOTTLE: &str = "Forager.bottle";
const BOTTLED_FAIRY: &str = "Forager.bottledfairy";

/// Who a boss key follows.
#[derive(Clone, Copy)]
pub(crate) struct Carry {
    pub by: PlayerId,
    /// The door it flies to instead.
    pub door: Option<u32>,
}

/// How far behind whom it follows a key of each colour hangs: back and up.
const fn hang(colour: u8) -> Vec2 {
    match colour {
        c if c == Tint::Blue as u8 => Vec2::new(8.0, 12.0),
        c if c == Tint::Red as u8 => Vec2::new(-12.0, 4.0),
        c if c == Tint::Green as u8 => Vec2::new(-6.0, 8.0),
        _ => Vec2::new(4.0, 4.0),
    }
}

/// Where a minecart is on its path.
#[derive(Clone, Copy)]
pub(crate) struct Ride {
    /// The point it goes to, or goes to next.
    next: usize,
    onward: bool,
    moving: bool,
    /// Whether it ran into something and goes back.
    bounced: bool,
    rider: Option<PlayerId>,
}

impl Default for Ride {
    fn default() -> Self {
        Self {
            next: 1,
            onward: true,
            moving: false,
            bounced: false,
            rider: None,
        }
    }
}

/// When a turret shoots.
#[derive(Clone, Copy)]
pub(crate) struct Gun {
    /// Rolled when it is first seen to.
    period: u32,
    wait: u32,
}

impl World {
    /// A key under ice cannot be picked up.
    pub(super) fn take_key(&mut self, player: PlayerId, key: &Object) {
        if key.riddle.thawed >= crate::ICE {
            self.dungeon.carried.insert(
                key.id,
                Carry {
                    by: player,
                    door: None,
                },
            );
            self.sound(Sfx::KeyPickup);
        }
    }

    pub(super) fn follow_keys(&mut self, room: Area, pieces: &[Piece]) {
        for key in pieces.iter().filter(|piece| piece.thing == Thing::Key) {
            let Some(&carry) = self.dungeon.carried.get(&key.id) else {
                continue;
            };
            let Some(player) = self
                .players
                .get(&carry.by)
                .filter(|player| player.fighter.dead == 0 && room.contains(player.position))
            else {
                // Left where it was for the next who takes it.
                self.dungeon.carried.remove(&key.id);

                continue;
            };
            let hang = hang(key.frame);
            let door = carry
                .door
                .and_then(|door| pieces.iter().find(|piece| piece.id == door));
            let (aim, facing) = match door {
                Some(door) => (door.position, 1.0),
                None if player.facing_left => (player.position, -1.0),
                None => (player.position, 1.0),
            };
            let target = aim - vec2(hang.x * facing, hang.y);
            let step = key.position.distance(aim) / KEY_PACE;
            let to = vec2(
                crate::player::approach(key.position.x, target.x, step),
                crate::player::approach(key.position.y, target.y, step),
            );

            if to != key.position {
                self.move_object(key.id, to);
            }

            let Some(door) = door else {
                continue;
            };

            if key.area.at(to - key.position).gap(door.area) <= KEY_AT_DOOR {
                self.dungeon.carried.remove(&key.id);
                self.remove_object(key.id);
                self.remove_object(door.id);
                self.sound(Sfx::Secret);
            }
        }
    }

    /// Gets into a cart standing at an end of its path, which sets off.
    pub(super) fn ride(&mut self, player: PlayerId, cart: &Object) {
        let laser = matches!(
            self.instance_of(cart.id).and_then(plan),
            Some(Plan::Cart { laser: true, .. })
        );
        let ride = self.dungeon.carts.entry(cart.id).or_default();

        if !ride.moving {
            ride.moving = true;
            ride.bounced = false;
            // The laser cart carries nobody.
            ride.rider = (!laser).then_some(player);

            if let Some(player) = ride.rider.and_then(|id| self.players.get_mut(&id)) {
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
            let blocked = !ride.bounced
                && self.map.objects().iter().any(|object| {
                    object.id != id
                        && object.solid
                        && object.name != TUNNEL
                        && object.area().contains(to)
                });

            if blocked {
                // Back the way it came.
                ride.bounced = true;
                self.sound(Sfx::PillarFail);
                ride.next = if ride.onward {
                    ride.next - 1
                } else {
                    ride.next + 1
                };
                ride.onward = !ride.onward;
                self.carry(&mut ride, id);
            } else {
                self.move_object(id, to);

                let end = if ride.onward { path.len() - 1 } else { 0 };

                if to != target {
                    self.carry(&mut ride, id);
                } else if ride.next == end {
                    let set_down = if ride.bounced { BOUNCED } else { ARRIVED };

                    ride.moving = false;
                    ride.onward = !ride.onward;
                    ride.next = if ride.onward {
                        ride.next + 1
                    } else {
                        ride.next - 1
                    };
                    self.carry(&mut ride, id);
                    self.set_down(&mut ride, id, set_down);
                } else {
                    ride.next = if ride.onward {
                        ride.next + 1
                    } else {
                        ride.next - 1
                    };
                    self.carry(&mut ride, id);
                }
            }

            self.dungeon.carts.insert(id, ride);
        }
    }

    /// Takes the rider along.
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
        player.fighter.riding = true;
    }

    /// Puts the rider off beside a cart that has arrived.
    fn set_down(&mut self, ride: &mut Ride, cart: u32, beside: Vec2) {
        let at = self.map.object_by_id(cart).map(|cart| cart.position);

        if let Some(rider) = ride.rider.take()
            && let Some(player) = self.players.get_mut(&rider)
            && let Some(at) = at
        {
            player.position = at + beside;
            player.fighter.riding = false;
        }
    }

    /// Turrets run all the time and shoot when a player is in their part.
    pub(super) fn fire_turrets(&mut self, pieces: &[Piece]) {
        for turret in pieces.iter().filter(|piece| piece.thing == Thing::Turret) {
            let mut gun = match self.dungeon.turrets.get(&turret.id) {
                Some(&gun) => gun,
                None => {
                    let seconds = self.rng.between(GUN_SECONDS.0, GUN_SECONDS.1);
                    let period = (seconds * TICKS_PER_SECOND) as u32;

                    Gun {
                        period,
                        wait: period,
                    }
                }
            };

            gun.wait -= 1;

            if gun.wait == 0 {
                gun.wait = gun.period;

                if self.watched(turret.position) {
                    let way = match turret.frame {
                        UP => vec2(0.0, -1.0),
                        DOWN => vec2(0.0, 1.0),
                        LEFT => vec2(-1.0, 0.0),
                        RIGHT => vec2(1.0, 0.0),
                        _ => Vec2::ZERO,
                    };

                    self.sound(Sfx::Fireball);
                    self.hurl(
                        ShotKind::Fireball,
                        turret.position + way * MUZZLE,
                        way * ShotKind::FIRE_START,
                        TURRET_HEARTS,
                    );
                }
            }

            self.dungeon.turrets.insert(turret.id, gun);
        }
    }

    /// Whether a player is in the part of a dungeon a position is in.
    fn watched(&self, position: Vec2) -> bool {
        self.zone_of(position).is_some_and(|zone| {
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
            self.sound(Sfx::Critter);

            if self.stow(BOTTLED_FAIRY, 1) {
                self.sound_gain(BOTTLED_FAIRY);
            } else {
                self.drop_item(BOTTLED_FAIRY.to_owned(), 1, at);
            }

            self.report_inventory();
        } else if hp < self.vitals.max_hp {
            self.heal(player, self.vitals.max_hp.div_ceil(2));
            self.sound(Sfx::Heal);
        } else {
            return;
        }

        self.remove_object(fairy.id);
    }
}
