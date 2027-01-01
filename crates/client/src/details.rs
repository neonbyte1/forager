//! Small things Forager 4.1.9 draws besides an object's own picture: the pet as it
//! turns and walks, the head of a ballista, the warning over a nuclear machine
//! without fuel, the numbers of the damage secret and what an atomic bomb leaves in
//! the air.

use std::collections::BTreeMap;

use anyhow::Result;
use forager_assets::Assets;
use forager_sim::{BALLISTA, Object, PET, POWER_PLANT, World};
use macroquad::prelude::*;
use macroquad::rand::gen_range;

use crate::gui::{Face, Gui, faded};
use crate::hud::elastic;
use crate::placement::Lens;
use crate::scenery::Scenery;
use crate::sprite::Animation;

const TICKS_PER_SECOND: f32 = 60.0;
/// The pets there are, as their sprites spell them.
const PETS: [&str; 5] = ["Beet", "Giraffe", "Chicken", "Cat", "Dog"];
/// What their sprites are called after the name, by the way the pet faces: west,
/// south, east and north, standing and walking. West is east mirrored.
const FACINGS: [[&str; 2]; 4] = [
    ["EastIdle", "EastMove"],
    ["DownIdle", "DownMove"],
    ["EastIdle", "EastMove"],
    ["UpIdle", "UpMove"],
];
const WEST: usize = 0;
const SOUTH: usize = 1;
const PET_FRAMES_PER_SECOND: f64 = 15.0;
/// A sitting pet is drawn this much smaller.
const SITTING_SIZE: f32 = 0.75;
/// Seconds without moving after which a pet stands.
const STANDS_AFTER: f64 = 0.1;

const BALLISTA_HEADS: [&str; 3] = [
    "sprBallistaBow",
    "sprNuclearBallistaBow",
    "sprNuclearBallistaBowNeutral",
];
const HEAD_HEIGHT: f32 = 21.0;
/// The head shrinks to this at a shot and springs back.
const HEAD_KICK: f32 = 0.75;
const ELASTIC_TICKS: f32 = 60.0;
const GRADIENT: &str = "sprGradient";
const FUEL: &str = "sprFuelCell";
const NONE: &str = "sprUINone";
const WARNING_HEIGHT: f32 = 25.0;

/// How far an atomic bomb reaches.
const BLAST_REACH: f32 = 360.0;
const SMOKE: &str = "sprSmoke";
const PUFFS: usize = 3;
const PUFF_SIZE: f32 = 0.6;
const PUFF_FADE: f32 = 0.02;
/// Ticks the white of the blast holds, and what of it goes each tick after.
const WASH_HOLD: f32 = 15.0;
const WASH_FADE: f32 = 0.025;

/// What `objDamageNumber` starts with.
const NUMBER_RED: Color = Color::from_rgba(255, 0, 0, 255);
const NUMBER_SIZE: f32 = 0.35;
const NUMBER_HELD: f32 = 40.0;
const NUMBER_GRAVITY: f32 = 0.05;
const LEAST_DAMAGE: f32 = 0.01;

struct Walker {
    at: Vec2,
    facing: usize,
    moved: f64,
}

struct Number {
    text: String,
    at: Vec2,
    step: Vec2,
    turn: f32,
    size: f32,
    alpha: f32,
    age: f32,
}

struct Puff {
    at: Vec2,
    step: Vec2,
    alpha: f32,
}

/// Those who fade as they leave, and how much of them goes each tick.
const LEAVERS: [(&str, f32); 3] = [
    ("objTrader", 0.15),
    ("objWizrobChallenge", 0.05),
    ("objHopFrog", 0.05),
];

/// Someone who has left and is still fading.
struct Ghost {
    sprite: String,
    at: Vec2,
    alpha: f32,
    step: f32,
}

struct Aim {
    angle: f32,
    cooldown: u32,
    age: f32,
}

pub struct Details {
    /// By pet and facing: standing and walking.
    pets: BTreeMap<String, Animation>,
    heads: [Animation; 3],
    smoke: Animation,
    walkers: BTreeMap<u32, Walker>,
    numbers: Vec<Number>,
    /// Health of each enemy as last seen.
    health: BTreeMap<u32, f32>,
    puffs: Vec<Puff>,
    /// Those of [`LEAVERS`] who are there, by id.
    present: BTreeMap<u32, Ghost>,
    leaving: Vec<Ghost>,
    /// Where things stood that a falling atomic bomb is about to take.
    doomed: Vec<Vec2>,
    /// Ticks since an atomic bomb went off.
    washed: Option<f32>,
    pending: f32,
    /// Where each ballista's head last shot, its cooldown then and the ticks
    /// since that shot.
    aims: BTreeMap<u32, Aim>,
}

impl Details {
    pub fn load(assets: &mut Assets) -> Result<Self> {
        let mut pets = BTreeMap::new();

        for pet in PETS {
            for [standing, walking] in FACINGS {
                for way in [standing, walking] {
                    let name = format!("spr{pet}{way}");

                    if !pets.contains_key(&name) {
                        pets.insert(name.clone(), Animation::load(assets, &name)?);
                    }
                }
            }
        }

        let [plain, fuelled, empty] = BALLISTA_HEADS.map(|name| Animation::load(assets, name));

        Ok(Self {
            pets,
            heads: [plain?, fuelled?, empty?],
            smoke: Animation::load(assets, SMOKE)?,
            walkers: BTreeMap::new(),
            numbers: Vec::new(),
            health: BTreeMap::new(),
            puffs: Vec::new(),
            present: BTreeMap::new(),
            leaving: Vec::new(),
            doomed: Vec::new(),
            washed: None,
            pending: 0.0,
            aims: BTreeMap::new(),
        })
    }

    /// A number rising from what was hurt.
    pub fn harmed(&mut self, at: Vec2, amount: f32) {
        if amount <= LEAST_DAMAGE {
            return;
        }

        // GML's `string`: whole numbers bare, others to two places.
        let text = if amount.fract() == 0.0 {
            format!("{amount}")
        } else {
            format!("{amount:.2}")
        };

        self.numbers.push(Number {
            text,
            at,
            step: vec2(gen_range(-0.5, 0.5), -gen_range(0.8, 1.5)),
            turn: if gen_range(0, 2) == 0 { -15.0 } else { 15.0 },
            size: 0.0,
            alpha: 0.0,
            age: 0.0,
        });
    }

    /// `vcd` is set as an arrow leaves, which a cooldown that went up tells.
    fn follow_aim(&mut self, world: &World, object: &Object, elapsed: f32) {
        let aim = self.aims.entry(object.id).or_insert(Aim {
            angle: 0.0,
            cooldown: object.upkeep.cooldown,
            age: ELASTIC_TICKS,
        });

        aim.age += elapsed * TICKS_PER_SECOND;

        if object.upkeep.cooldown > aim.cooldown
            && let Some(target) = world.ballista_target(object.position)
        {
            let way = target - object.position;

            aim.angle = way.y.atan2(way.x);
            aim.age = 0.0;
        }

        aim.cooldown = object.upkeep.cooldown;
    }

    /// Follows the world; `numbers` says whether the damage secret is on.
    pub fn update(&mut self, world: &World, numbers: bool, elapsed: f32, now: f64) {
        for object in world.map().objects() {
            if object.name == BALLISTA {
                self.follow_aim(world, object, elapsed);
            }

            if object.name == PET {
                let walker = self.walkers.entry(object.id).or_insert(Walker {
                    at: object.position,
                    facing: SOUTH,
                    moved: 0.0,
                });
                let step = object.position - walker.at;

                if step != Vec2::ZERO {
                    walker.facing = if step.x.abs() >= step.y.abs() {
                        if step.x < 0.0 { WEST } else { 2 }
                    } else if step.y > 0.0 {
                        SOUTH
                    } else {
                        3
                    };
                    walker.at = object.position;
                    walker.moved = now;
                }
            }
        }

        self.watch_leavers(world);

        let mut seen = BTreeMap::new();

        for enemy in world.enemies() {
            if let Some(&before) = self.health.get(&enemy.id)
                && numbers
                && before - enemy.health > LEAST_DAMAGE
            {
                self.harmed(
                    vec2(enemy.position.x, enemy.area().min.y),
                    before - enemy.health,
                );
            }

            seen.insert(enemy.id, enemy.health);
        }

        self.health = seen;
        self.watch_blast(world);
        self.pending = (self.pending + elapsed * TICKS_PER_SECOND).min(TICKS_PER_SECOND);

        while self.pending >= 1.0 {
            self.pending -= 1.0;
            self.tick();
        }
    }

    fn watch_leavers(&mut self, world: &World) {
        let there: BTreeMap<u32, Ghost> = world
            .map()
            .objects()
            .iter()
            .filter_map(|object| {
                let &(_, step) = LEAVERS.iter().find(|&&(name, _)| name == object.name)?;
                let ghost = Ghost {
                    sprite: object.sprite.clone()?,
                    at: object.position,
                    alpha: 1.0,
                    step,
                };

                Some((object.id, ghost))
            })
            .collect();
        let gone = std::mem::replace(&mut self.present, there);

        self.leaving.extend(
            gone.into_iter()
                .filter(|(id, _)| !self.present.contains_key(id))
                .map(|(_, ghost)| ghost),
        );
    }

    /// What is left of those who went.
    pub fn draw_leaving(&self, scenery: &Scenery, view: Rect, scale: f32) {
        for ghost in &self.leaving {
            if let Some(animation) = scenery.sprite(&ghost.sprite) {
                animation.draw(
                    0,
                    ghost.at - view.point(),
                    scale,
                    false,
                    faded(WHITE, ghost.alpha),
                );
            }
        }
    }

    /// Smoke rises where an atomic bomb took something, and the view turns white.
    fn watch_blast(&mut self, world: &World) {
        if let Some((at, _)) = world.scene().atomic {
            let near = |position: &Vec2| position.distance(at) <= BLAST_REACH;

            self.doomed = world
                .map()
                .objects()
                .iter()
                .filter(|object| object.structure.is_none())
                .map(|object| object.position)
                .chain(world.enemies().iter().map(|enemy| enemy.position))
                .filter(near)
                .collect();

            return;
        }

        if self.doomed.is_empty() {
            return;
        }

        self.washed = Some(0.0);

        for at in std::mem::take(&mut self.doomed) {
            for _ in 0..PUFFS {
                self.puffs.push(Puff {
                    at: at - vec2(0.0, 2.0),
                    step: vec2(gen_range(-0.5, 0.5), gen_range(-0.5, 0.2)),
                    alpha: 1.0,
                });
            }
        }
    }

    fn tick(&mut self) {
        self.numbers.retain_mut(|number| {
            number.at += number.step;
            number.step.y += NUMBER_GRAVITY;
            number.turn -= number.turn.clamp(-0.5, 0.5);
            number.size += (NUMBER_SIZE - number.size) * 0.15;
            number.alpha = if number.age <= NUMBER_HELD {
                (number.alpha + 0.3).min(1.0)
            } else {
                number.alpha - 0.15
            };
            number.age += 1.0;

            number.alpha > 0.0
        });

        self.leaving.retain_mut(|ghost| {
            ghost.alpha -= ghost.step;

            ghost.alpha > 0.0
        });

        self.puffs.retain_mut(|puff| {
            puff.at += puff.step;
            puff.alpha -= PUFF_FADE;

            puff.alpha > 0.0
        });

        self.washed = self
            .washed
            .map(|ticks| ticks + 1.0)
            .filter(|&ticks| (ticks - WASH_HOLD) * WASH_FADE < 1.0);
    }

    /// Draws the pet, as the one `pickAFriend` names if it names one. `false` for
    /// anything else.
    pub fn draw_pet(&self, object: &Object, friend: u32, view: Rect, scale: f32, now: f64) -> bool {
        if object.name != PET {
            return false;
        }

        let Some(pet) = object
            .sprite
            .as_deref()
            .and_then(|sprite| PETS.iter().find(|pet| sprite.contains(*pet)))
        else {
            return false;
        };
        let (facing, walking) = self
            .walkers
            .get(&object.id)
            .map_or((SOUTH, false), |walker| {
                (walker.facing, now - walker.moved < STANDS_AFTER)
            });
        let picked = friend.checked_sub(1).map_or(*pet, |friend| {
            PETS[usize::try_from(friend).map_or(PETS.len() - 1, |at| at.min(PETS.len() - 1))]
        });
        let name = format!("spr{picked}{}", FACINGS[facing][usize::from(walking)]);
        let Some(animation) = self.pets.get(&name) else {
            return false;
        };
        let size = if object.upkeep.sitting {
            SITTING_SIZE
        } else {
            1.0
        };
        let frame = (now * PET_FRAMES_PER_SECOND) as usize;
        let bounds = animation.bounds(Vec2::ZERO);
        let mirrored = facing == WEST;
        let left = if mirrored {
            -(bounds.x + bounds.w)
        } else {
            bounds.x
        };
        let corner = (object.position - view.point() + vec2(left, bounds.y) * size) * scale;

        animation.draw_mirrored(
            frame,
            Rect::new(
                corner.x,
                corner.y,
                bounds.w * size * scale,
                bounds.h * size * scale,
            ),
            mirrored,
        );

        true
    }

    /// What lies over an object that has just been drawn.
    pub fn draw_over(&self, gui: &mut Gui<'_>, object: &Object, view: Rect, scale: f32) {
        if object.structure.is_none() {
            return;
        }

        let upkeep = object.upkeep;
        let empty = upkeep.nuclear && upkeep.fuel_timer <= 0 && upkeep.fuel_cells == 0;

        if object.name == BALLISTA {
            let head = match (upkeep.nuclear, upkeep.fuel_cells) {
                (false, _) => 0,
                (true, 0) => 2,
                (true, _) => 1,
            };
            let at = object.position - vec2(0.0, HEAD_HEIGHT);
            let (angle, grown) = self.aims.get(&object.id).map_or((0.0, 1.0), |aim| {
                (aim.angle, elastic(HEAD_KICK, 1.0, aim.age, ELASTIC_TICKS))
            });

            self.heads[head].draw_turned(
                0,
                (at - view.point()) / grown,
                scale * grown,
                angle,
                false,
            );
        }

        if !empty || object.name == POWER_PLANT {
            return;
        }

        // The gui draws in its own units, which the world is scaled into.
        let above = (object.position - vec2(0.0, WARNING_HEIGHT) - view.point()) * scale
            / crate::gui::unit();
        let zoom = scale / crate::gui::unit();

        gui.sprite(GRADIENT, 0, above, 0.3 * zoom, faded(WHITE, 0.75));
        gui.sprite(FUEL, 0, above, 0.75 * zoom, WHITE);
        gui.sprite(NONE, 0, above, 0.75 * zoom, faded(WHITE, 0.8));
    }

    /// The smoke of a blast, over the world.
    pub fn draw_smoke(&self, view: Rect, scale: f32) {
        for puff in &self.puffs {
            let bounds = self.smoke.bounds(Vec2::ZERO);
            let corner = (puff.at - view.point() + bounds.point() * PUFF_SIZE) * scale;

            self.smoke.draw_stretched(
                0,
                Rect::new(
                    corner.x,
                    corner.y,
                    bounds.w * PUFF_SIZE * scale,
                    bounds.h * PUFF_SIZE * scale,
                ),
                faded(WHITE, puff.alpha),
            );
        }
    }

    /// The white of a blast over the view, and the numbers of damage.
    pub fn draw_top(&self, gui: &mut Gui<'_>, lens: Lens) {
        for number in &self.numbers {
            gui.turned_text(
                Face::Plain,
                &number.text,
                lens.on_screen(number.at),
                number.size * lens.zoom(),
                number.turn.to_radians(),
                faded(NUMBER_RED, number.alpha),
            );
        }

        if let Some(ticks) = self.washed {
            let alpha = 1.0 - (ticks - WASH_HOLD).max(0.0) * WASH_FADE;

            gui.rect(crate::lui::screen(), faded(WHITE, alpha.clamp(0.0, 1.0)));
        }
    }
}
