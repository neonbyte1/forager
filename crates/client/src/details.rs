//! Small things Forager 4.1.9 draws besides an object's own picture: the pet as it
//! turns and walks, the head of a ballista, the warning over a nuclear machine
//! without fuel, the numbers of the damage secret and what an atomic bomb leaves in
//! the air.

use std::collections::BTreeMap;

use anyhow::Result;
use forager_assets::Assets;
use forager_sim::{Object, World};
use macroquad::prelude::*;
use macroquad::rand::gen_range;

use crate::gui::{Face, Gui, faded};
use crate::placement::Lens;
use crate::scenery::Scenery;
use crate::sprite::Animation;

const TICKS_PER_SECOND: f32 = 60.0;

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

pub struct Details {
    smoke: Animation,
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
}

impl Details {
    pub fn load(assets: &mut Assets) -> Result<Self> {
        Ok(Self {
            smoke: Animation::load(assets, SMOKE)?,
            numbers: Vec::new(),
            health: BTreeMap::new(),
            puffs: Vec::new(),
            present: BTreeMap::new(),
            leaving: Vec::new(),
            doomed: Vec::new(),
            washed: None,
            pending: 0.0,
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

    /// Follows the world; `numbers` says whether the damage secret is on.
    pub fn update(&mut self, world: &World, numbers: bool, elapsed: f32) {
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

    /// What lies over an object that has just been drawn.
    pub fn draw_over(&self, gui: &mut Gui<'_>, object: &Object, view: Rect, scale: f32) {
        if object.structure.is_none() {
            return;
        }

        let upkeep = object.upkeep;
        let empty = upkeep.nuclear && upkeep.fuel_timer <= 0 && upkeep.fuel_cells == 0;

        if !empty {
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
