//! The head-up display of Forager 4.1.9: hearts, energy, buffs, coins, experience,
//! skill points, the run's time and what was picked up.

use std::cell::Cell;
use std::collections::BTreeMap;

use forager_sim::{BUFFS, Inventory, World};
use macroquad::prelude::*;

use crate::gui::{self, Align, Face, Gui, faded};
use crate::status::clock;
use crate::strings::Strings;

const HEART_SPRITE: &str = "sprHeart";
const ENERGY_SPRITE: &str = "sprEnergyBar";
const BUFF_SPRITE: &str = "sprBuffs";
const COIN_SPRITE: &str = "sprCoin";
const XP_SPRITE: &str = "sprXpBar";
const GRADIENT_SPRITE: &str = "sprGradient";
const HEARTS_PER_ROW: u8 = 6;
const HEART_STEP: f32 = 38.0;
const HEART_ROW: f32 = 32.0;
const HEART_CORNER: f32 = 24.0;
/// `global.Scale`, which the HUD is drawn by.
const SCALE: f32 = 2.0;
const XP_WIDTH: f32 = 800.0;
const TICKS_PER_SECOND: u16 = 60;
/// A buff pulses for this long before it ends, in ticks.
const ENDING_TICKS: u16 = 20 * TICKS_PER_SECOND;
/// Energy the trailing bar loses each tick.
const DRAIN: f32 = 0.1;
const TICK: f32 = 1.0 / 60.0;
/// What the HUD loses or gains each tick as a menu opens or closes.
const HIDING: f32 = 0.1;
const TOAST_SECONDS: f32 = 5.0;
const TOAST_FADE: f32 = 0.1;
const TOAST_GROW_TICKS: f32 = 60.0;
const TOAST_STEP: f32 = 54.0;
/// The off-white the game draws text in.
pub const CHALK: Color = Color::from_rgba(240, 255, 255, 255);
const SHADE: Color = Color::from_rgba(0, 0, 0, 128);

/// `Wave`: swings between `from` and `to` once every `seconds`.
pub fn wave(from: f32, to: f32, seconds: f32, now: f64) -> f32 {
    let radius = (to - from) * 0.5;
    let turn = (now / f64::from(seconds)).fract() as f32;

    from + radius + (turn * std::f32::consts::TAU).sin() * radius
}

thread_local! {
    /// The option that lets things bounce.
    static BOUNCING: Cell<bool> = const { Cell::new(true) };
}

pub fn set_bouncing(bouncing: bool) {
    BOUNCING.set(bouncing);
}

/// `ElasticEaseOutShortcut`: overshoots from `from` and settles on `to`, or is
/// there at once where nothing may bounce.
pub fn elastic(from: f32, to: f32, ticks: f32, length: f32) -> f32 {
    let share = (ticks / length).clamp(0.0, 1.0);

    if share >= 1.0 || !BOUNCING.get() {
        return to;
    }

    let swing = ((share - 0.075) * std::f32::consts::TAU / 0.3).sin();

    from + (to - from) * (2.0_f32.powf(-10.0 * share) * swing + 1.0)
}

struct Toast {
    item: String,
    count: u32,
    left: f32,
    alpha: f32,
    age: f32,
}

#[derive(Default)]
pub struct Hud {
    /// 1 while playing, 0 while a menu is open.
    shown: f32,
    drain: f32,
    toasts: Vec<Toast>,
    /// What drops lie about, and how much of each item the players have.
    drops: BTreeMap<u32, String>,
    stock: BTreeMap<String, u32>,
}

/// Every item the players have, in the inventory and in vaults.
fn held(world: &World) -> BTreeMap<String, u32> {
    let mut held = BTreeMap::new();
    let vaults = world
        .map()
        .objects()
        .iter()
        .flat_map(|object| object.storage.iter().flatten());
    let Inventory { slots, .. } = world.inventory();

    for (item, count) in slots.iter().flatten().chain(vaults) {
        *held.entry(item.clone()).or_default() += count;
    }

    held
}

impl Hud {
    pub fn new(world: &World) -> Self {
        Self {
            shown: 1.0,
            drain: world.vitals().energy,
            stock: held(world),
            ..Self::default()
        }
    }

    /// Notices what was picked up: a drop that is gone and more of its item.
    /// `notices` is the option: `yes`, `new only` for items there were none of, or
    /// `no`.
    pub fn update(&mut self, world: &World, menu_open: bool, notices: &str, elapsed: f32) {
        let ticks = elapsed / TICK;
        let target = f32::from(u8::from(!menu_open));

        self.shown += (target - self.shown).clamp(-HIDING * ticks, HIDING * ticks);

        let energy = world.vitals().energy;

        self.drain += (energy - self.drain).clamp(-DRAIN * ticks, DRAIN * ticks);

        let drops: BTreeMap<u32, String> = world
            .drops()
            .iter()
            .map(|drop| (drop.id, drop.item.clone()))
            .collect();
        let stock = held(world);

        for (id, item) in &self.drops {
            let count = stock.get(item).copied().unwrap_or(0);

            let had = self.stock.get(item).copied().unwrap_or(0);
            // One already up goes on being counted.
            let wanted = match notices {
                "no" => false,
                "new only" => had == 0 || self.toasts.iter().any(|toast| toast.item == *item),
                _ => true,
            };

            if wanted && !drops.contains_key(id) && count > had {
                match self.toasts.iter_mut().find(|toast| toast.item == *item) {
                    Some(toast) => {
                        toast.count = count;
                        toast.left = TOAST_SECONDS;
                        toast.alpha = 1.0;
                    }
                    None => self.toasts.push(Toast {
                        item: item.clone(),
                        count,
                        left: TOAST_SECONDS,
                        alpha: 1.0,
                        age: 0.0,
                    }),
                }
            }
        }

        self.drops = drops;
        self.stock = stock;

        for toast in &mut self.toasts {
            toast.age += ticks;
            toast.left -= elapsed;

            if toast.left <= 0.0 {
                toast.alpha -= TOAST_FADE * ticks;
            }
        }

        self.toasts.retain(|toast| toast.alpha > 0.0);
    }

    /// `hp` and `max_hp` are the first local player's; `preview` is the energy an
    /// item pointed at in the inventory would give.
    pub fn draw(
        &self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        hp: u8,
        preview: Option<f32>,
    ) {
        let vitals = world.vitals();
        let now = get_time();
        let max_hp = vitals.max_hp;
        let size = gui::size();

        draw_hearts(
            gui,
            hp,
            max_hp,
            vec2(HEART_CORNER, HEART_CORNER),
            false,
            now,
        );

        let below = HEART_ROW * f32::from(u8::from(max_hp > HEARTS_PER_ROW))
            + HEART_ROW * f32::from(u8::from(max_hp > HEARTS_PER_ROW * 2));

        gui.rect(
            Rect::new(9.0, 47.0 + below, vitals.max_energy + 1.0, 25.0),
            BLACK,
        );

        let mut bar = |frame: usize, width: f32, tint: Color| {
            let width = width.max(0.0);

            gui.part(
                ENERGY_SPRITE,
                frame,
                Rect::new(0.0, 0.0, width, 24.0),
                Rect::new(10.0, 48.0 + below, width, 24.0),
                tint,
            );
        };

        bar(0, vitals.max_energy, WHITE);

        if let Some(energy) = preview {
            let from = if vitals.energy_gain > 0.0 {
                vitals.energy_gain
            } else {
                vitals.energy
            };
            let width = (from + energy).min(vitals.max_energy) - 5.0;

            bar(1, width, faded(WHITE, wave(0.35, 0.65, 1.0, now)));
        }

        bar(2, self.drain - 5.0, WHITE);
        bar(1, vitals.energy_gain - 5.0, WHITE);
        bar(3, vitals.energy - 5.0, WHITE);

        let running = (0..BUFFS).filter(|&buff| vitals.buffs[buff] > 0);

        for (place, buff) in running.enumerate() {
            let left = vitals.buffs[buff];
            let y = 92.0 + place as f32 * HEART_ROW + below;
            let alpha = if left < ENDING_TICKS {
                wave(0.3, 0.9, 1.0, now)
            } else {
                1.0
            };

            gui.sprite(BUFF_SPRITE, buff, vec2(24.0, y), 1.0, faded(WHITE, alpha));
            gui.text(
                Face::Plain,
                &clock(u32::from(left / TICKS_PER_SECOND)),
                vec2(56.0, y + 9.0),
                1.0,
                Align::Left,
                faded(WHITE, alpha),
            );
        }

        gui.sprite(
            COIN_SPRITE,
            0,
            vec2(12.0 * SCALE, size.y - 12.0 * SCALE),
            1.5 * SCALE,
            WHITE,
        );
        gui.text(
            Face::Plain,
            &strings.number(world.inventory().coins.max(0.0) as u64),
            vec2(34.0 * SCALE, size.y - 5.0 * SCALE),
            0.75 * SCALE,
            Align::Left,
            WHITE,
        );

        self.draw_experience(gui, strings, world, size, now);
        self.draw_run_time(gui, world, size);
        self.draw_toasts(gui, strings, size);
    }

    fn draw_experience(
        &self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        size: Vec2,
        now: f64,
    ) {
        let vitals = world.vitals();
        let shown = self.shown;
        let middle = size.x * 0.5;

        if shown <= 0.0 {
            return;
        }

        gui.sprite(
            XP_SPRITE,
            0,
            vec2(middle, 20.0 * shown),
            1.0,
            faded(WHITE, shown),
        );

        let width = vitals.experience / vitals.next_level.max(1.0) * XP_WIDTH + 4.0;

        gui.part(
            XP_SPRITE,
            2,
            Rect::new(0.0, 0.0, width, 30.0),
            Rect::new(middle - XP_WIDTH * 0.5, 5.0 * shown, width, 30.0),
            faded(WHITE, shown),
        );
        gui.text(
            Face::Plain,
            &format!(
                "{} {} ({}/{})",
                strings.get("uiLevel"),
                vitals.level,
                (vitals.experience * 10.0).round() / 10.0,
                vitals.next_level,
            ),
            vec2(middle + 9.0, 29.0 * shown + 9.0),
            1.0,
            Align::Centre,
            faded(WHITE, shown),
        );

        if vitals.points > 0 {
            let pulse = wave(1.0, 1.2, 4.0, now);

            gui.sprite_ext(
                GRADIENT_SPRITE,
                0,
                vec2(middle, 56.0),
                vec2(5.0, 2.0) * pulse,
                0.0,
                faded(WHITE, 0.25 * shown),
            );
            gui.text(
                Face::Experience,
                &format!("{}: {}", strings.get("uiSkillPoints"), vitals.points),
                vec2(middle, 56.0 * pulse),
                1.0,
                Align::Centre,
                faded(YELLOW, shown),
            );
        }
    }

    /// The time of a speedrun or single island game, as `SecondsToClock` writes it.
    fn draw_run_time(&self, gui: &mut Gui<'_>, world: &World, size: Vec2) {
        const SINGLE_ISLAND: u8 = 1;
        const SPEEDRUN: u8 = 2;

        if ![SINGLE_ISLAND, SPEEDRUN].contains(&world.character().mode) {
            return;
        }

        let ticks = world.clock().run();
        let seconds = ticks / 60;
        let hundredths = ticks % 60 * 100 / 60;
        let minutes = seconds / 60;
        let tail = format!(":{:02}.{hundredths:02}", seconds % 60);
        let text = if minutes < 60 {
            format!("{minutes}{tail}")
        } else {
            format!("{}:{:02}{tail}", minutes / 60, minutes % 60)
        };

        gui.text(
            Face::Plain,
            &text,
            vec2(size.x - 48.0, size.y - 19.0),
            2.0,
            Align::Right,
            WHITE,
        );
    }

    fn draw_toasts(&self, gui: &mut Gui<'_>, strings: &Strings, size: Vec2) {
        let count = self.toasts.len();

        for (place, toast) in self.toasts.iter().enumerate() {
            let name = strings.item(&toast.item);
            let amount = format!(" ({})", strings.number(toast.count.max(1).into()));
            let grown = elastic(0.0, 1.0, toast.age, TOAST_GROW_TICKS);
            let x = size.x
                - 45.0
                - gui.width(Face::Plain, &name, 1.0)
                - 32.0 * toast.alpha
                - gui.width(Face::Plain, &amount, 1.0);
            let y = size.y - 128.0 - TOAST_STEP * (count - 1 - place) as f32;

            gui.round_rect(
                Rect::new(x - 20.0, y - 20.0 * grown, size.x - x + 40.0, 40.0 * grown),
                faded(SHADE, toast.alpha),
            );
            gui.item(
                &toast.item,
                vec2(x, y),
                4.0 * grown,
                faded(WHITE, toast.alpha),
            );
            gui.text(
                Face::Plain,
                &format!("{name}{amount}"),
                vec2(x + 40.0, y + 8.0),
                grown,
                Align::Left,
                faded(CHALK, toast.alpha),
            );
        }
    }
}

/// A row of hearts for each six, growing leftwards from `corner` if `mirrored`.
pub fn draw_hearts(gui: &mut Gui<'_>, hp: u8, max_hp: u8, corner: Vec2, mirrored: bool, now: f64) {
    for number in 0..max_hp {
        let column = f32::from(number % HEARTS_PER_ROW);
        let row = f32::from(number / HEARTS_PER_ROW);
        let across = if mirrored { -column } else { column };
        let at = corner + vec2(across * HEART_STEP, row * HEART_ROW);
        let last = hp > 0 && number + 1 == hp && hp == max_hp;
        let scale = SCALE * 0.5
            + if last {
                wave(0.0, SCALE / 8.0, 1.0, now)
            } else {
                0.0
            };

        gui.sprite(HEART_SPRITE, 1, at, scale, WHITE);

        if hp > number {
            gui.sprite(HEART_SPRITE, 0, at, scale, WHITE);
        }
    }
}
