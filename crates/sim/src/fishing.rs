//! The fishing rod and fish traps. Waits, odds and yields are those of Forager
//! 4.1.9.

use crate::story::feat;
use glam::{Vec2, vec2};

use crate::Sfx;
use crate::map::{Biome, TILE};
use crate::registry::{self, id};
use crate::stats::skill;
use crate::{PlayerId, TICKS_PER_SECOND, World};

/// The fish and finds that count towards the feat for catching.
const CATCHES: [u16; 4] = [67, 79, 80, 81];
const CATCH_WORTH: f64 = 2.0;
const FISH_TRAP: &str = "objFishTrap";
const RAW_FISH: u16 = 67;
const ORDINARY: [u16; 4] = [RAW_FISH, RAW_FISH, 68, id::SAND];
/// Rare catches by biome: grass, desert, graveyard, snow and volcano.
const RARE: [u16; 5] = [50, 51, 79, 80, 81];
/// A rare catch turns up in this many percent, once enough lands are owned.
const RARE_PERCENT: f32 = 1.0;
const RARE_LANDS: u32 = 4;
pub(crate) const NET: u16 = 300;
/// Below this share of all energy nothing but fish comes up.
const HUNGRY: f32 = 0.2;
/// The bobber flies and reels in by steps of sixtieths of its way.
const LANDED: u16 = 60;
const OUT_STEP: u16 = 2;
const BACK_STEP: u16 = 3;
/// How high the cast arcs, in pixels.
const ARC: f32 = 42.0;
/// Where the line starts, ahead of the player.
const ROD_TIP: f32 = 12.0;
/// The cast looks for water this far, a tile at a time.
const CAST_REACH: f32 = 128.0;
/// Walking this far from the cast hauls the line in.
const LEASH: f32 = 16.0;
/// Seconds before a fish bites, what the fishing skill takes off in ticks, and how
/// long the bite lasts.
const BITE_WAIT: (f32, f32) = (15.0, 30.0);
const BITE_SKILL: f32 = 5.0;
const BITE_LASTS: (f32, f32) = (0.8, 1.2);
/// The same for a trap.
const TRAP_WAIT: (f32, f32) = (120.0, 160.0);
const TRAP_SKILL: f32 = 45.0;
const TRAP_SPEED: f32 = 30.0;
const TRAP_LEAST: f32 = 15.0;
const TRAP_PERIOD: u32 = 20;

/// A line somebody has out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bobber {
    pub owner: PlayerId,
    /// Where it was cast from.
    pub origin: Vec2,
    /// Where it comes down.
    pub target: f32,
    /// How far out it is, in sixtieths of the way.
    pub out: u16,
    pub reeling: bool,
    /// It came down on water.
    pub wet: bool,
    /// Ticks until a bite, how long the bite lasts and ticks into either.
    wait: u32,
    window: u32,
    waited: u32,
    /// What is on the hook, by item number.
    pub catch: Option<u16>,
}

impl Bobber {
    pub const fn shown(owner: PlayerId, origin: Vec2, target: f32, out: u16) -> Self {
        Self {
            owner,
            origin,
            target,
            out,
            reeling: false,
            wet: true,
            wait: 0,
            window: 0,
            waited: 0,
            catch: None,
        }
    }

    /// Where the float is now.
    pub fn position(&self) -> Vec2 {
        let share = f32::from(self.out.min(LANDED)) / f32::from(LANDED);
        let height = (std::f32::consts::PI * share).sin() * -ARC;

        vec2(
            self.origin.x + (self.target - self.origin.x) * share,
            self.origin.y + height,
        )
    }
}

impl World {
    fn fish_for(&mut self, at: Vec2) -> u16 {
        let ordinary = self.rng.pick(&ORDINARY).unwrap_or(RAW_FISH);

        if self.rng.between(0.0, 100.0) > RARE_PERCENT {
            return ordinary;
        }

        if self.character.is_single_island() {
            self.rng.pick(&RARE).unwrap_or(ordinary)
        } else if self.character.lands >= RARE_LANDS {
            let biome = usize::from(crate::creation::biome_number(Biome::at(at)));

            RARE[biome.min(RARE.len() - 1)]
        } else {
            ordinary
        }
    }

    fn bite_times(&mut self) -> (u32, u32) {
        let mut wait = self.rng.between(BITE_WAIT.0, BITE_WAIT.1) * TICKS_PER_SECOND;

        if self.character.has(skill::FISHING) {
            wait -= BITE_SKILL;
        }

        let window = self.rng.between(BITE_LASTS.0, BITE_LASTS.1) * TICKS_PER_SECOND;

        (wait as u32, window as u32)
    }

    fn open_water(&self, at: Vec2) -> bool {
        !self.map.walkable(at)
            && !self
                .map
                .objects()
                .iter()
                .any(|object| object.shape().contains(at))
    }

    /// Casts the rod the way the player faces, or reels the line in.
    pub(crate) fn fish(&mut self, player: PlayerId) {
        if let Some(bobber) = self
            .arena_bobbers_mut()
            .iter_mut()
            .find(|bobber| bobber.owner == player)
        {
            bobber.reeling = true;
            bobber.out = bobber.out.min(LANDED);
            self.sound(Sfx::ReelIn);

            return;
        }

        let Some((position, facing_left)) = self
            .players
            .get(&player)
            .map(|player| (player.position, player.facing_left))
        else {
            return;
        };

        if !self.outdoors(position) {
            return;
        }

        let way = if facing_left { -1.0 } else { 1.0 };
        let column = ((position.x + TILE) / TILE).floor() * TILE;
        let steps = (CAST_REACH / TILE) as u16;
        let Some(water) = (0..steps)
            .map(|step| vec2(column + f32::from(step) * TILE * way, position.y))
            .find(|&at| self.open_water(at))
        else {
            return;
        };
        let (wait, window) = self.bite_times();
        let origin = position + vec2(ROD_TIP * way, 0.0);
        let mut bobber = Bobber::shown(player, origin, water.x + TILE * 0.5 * way, 0);

        bobber.wet = false;
        bobber.wait = wait;
        bobber.window = window;
        self.arena_bobbers_mut().push(bobber);
        self.sound(Sfx::CastOut);
    }

    /// One tick of every line out.
    pub(crate) fn run_bobbers(&mut self) {
        if self.arena_bobbers_mut().is_empty() {
            return;
        }

        let bobbers = std::mem::take(self.arena_bobbers_mut());

        for mut bobber in bobbers {
            let holding = self.players.get(&bobber.owner).is_some_and(|player| {
                matches!(
                    self.tool_for(player.position, player.selected),
                    crate::Tool::Fishing
                )
            });

            // Another thing in hand takes the line with it.
            if !holding {
                continue;
            }

            let gone = self
                .players
                .get(&bobber.owner)
                .is_some_and(|player| player.position.distance(bobber.origin) > LEASH);

            if gone || bobber.reeling && bobber.out == 0 {
                self.land_catch(bobber);

                continue;
            }

            if bobber.reeling {
                bobber.out = bobber.out.saturating_sub(BACK_STEP);
            } else {
                self.drift_bobber(&mut bobber);
            }

            self.arena_bobbers_mut().push(bobber);
        }
    }

    fn drift_bobber(&mut self, bobber: &mut Bobber) {
        let flying = bobber.out <= LANDED;

        bobber.out = bobber.out.saturating_add(OUT_STEP).min(LANDED + 1);

        if flying {
            if bobber.out > LANDED {
                bobber.wet = self.open_water(vec2(bobber.target, bobber.origin.y));

                if bobber.wet {
                    self.sound(Sfx::Splash);
                }
            }

            return;
        }

        if !bobber.wet {
            return;
        }

        bobber.waited += 1;

        if bobber.catch.is_none() {
            if bobber.waited > bobber.wait {
                let at = vec2(bobber.target, bobber.origin.y);

                bobber.catch = Some(self.fish_for(at));
                bobber.waited = 0;
                self.sound(Sfx::Bite);
            }
        } else if bobber.waited > bobber.window {
            (bobber.wait, bobber.window) = self.bite_times();
            bobber.waited = 0;
            bobber.catch = None;
            self.sound(Sfx::Missed);
        }
    }

    fn net(&self) -> bool {
        self.wears_item(NET)
    }

    /// What a hook or a trap gives, in items on the ground.
    fn haul(&mut self, item: u16, at: Vec2, collect: bool) {
        let hungry = self.vitals.energy < self.vitals.max_energy * HUNGRY;
        let item = if hungry { RAW_FISH } else { item };
        let count = self.yield_at(1.0, at);

        if CATCHES.contains(&item) {
            self.feat_add(feat::FISHING, CATCH_WORTH);
        }

        self.scatter(registry::key(item), count, at, None, collect);
    }

    fn land_catch(&mut self, bobber: Bobber) {
        if let Some(item) = bobber.catch {
            self.sound(Sfx::CatchTaken);
            self.haul(item, bobber.origin, false);
        }
    }

    /// Takes the fish out of a trap.
    pub(crate) fn empty_trap(&mut self, id: u32) -> bool {
        let Some((item, at)) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == id && object.name == FISH_TRAP)
            .and_then(|object| Some((object.upkeep.catch?, object.position)))
        else {
            return false;
        };
        let net = self.net();

        self.sound(Sfx::FishTaken);
        self.maintain(id, |upkeep| upkeep.catch = None);
        self.haul(item, at, net);

        true
    }

    /// One round of every trap.
    pub(crate) fn run_traps(&mut self) {
        if !self.ticks.is_multiple_of(TRAP_PERIOD) {
            return;
        }

        let traps: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == FISH_TRAP)
            .map(|object| object.id)
            .collect();

        for id in traps {
            let Some(object) = self.map.objects().iter().find(|object| object.id == id) else {
                continue;
            };
            let (at, holding) = (object.position, object.upkeep.catch.is_some());
            let left = self.buildings.get(&id).map_or(0, |building| building.fish);

            if left > 0 {
                if !holding && let Some(building) = self.buildings.get_mut(&id) {
                    building.fish = building.fish.saturating_sub(TRAP_PERIOD);
                }

                continue;
            }

            let Some(boosted) = self.spend_boost(id) else {
                continue;
            };
            let speed = self
                .map
                .objects()
                .iter()
                .find(|object| object.id == id)
                .map_or(1.0, |object| self.craft_speed(object, boosted));
            let mut wait =
                self.rng.between(TRAP_WAIT.0, TRAP_WAIT.1) * TICKS_PER_SECOND - speed * TRAP_SPEED;

            if self.character.has(skill::FISHING) {
                wait -= TRAP_SKILL;
            }

            let catch = self.fish_for(at);

            self.buildings.entry(id).or_default().fish = wait.max(TRAP_LEAST) as u32;

            self.maintain(id, |upkeep| upkeep.catch = Some(catch));
            self.sound(Sfx::Bite);

            if self.net() {
                self.empty_trap(id);
            }
        }
    }
}
