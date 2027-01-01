//! What the Void shows beyond the ordinary: the growing portal and the falling
//! chest, the time left with the enemies, the arrow towards them, the card of each
//! level and the screen at the end of a run.

use std::collections::BTreeMap;

use anyhow::Result;
use forager_assets::Assets;
use forager_sim::{
    CHEST_EVERY, LEVEL_TICKS, Object, Species, TRADER, VOID_CHEST, VOID_PORTAL, World,
};
use macroquad::prelude::*;

use crate::gui::{self, Align, Face, Gui, faded};
use crate::scenery::Scenery;
use crate::sprite::Animation;
use crate::strings::Strings;

const SHADOW_SPRITE: &str = "sprShadow";
/// How far from a player the pointers stand: the height of their sprite.
/// The height of the player's sprite, as `objPlayer` places the pointers.
const POINTER_AWAY: f32 = 20.0;
const POINTER_BEAT: f64 = 0.3;
/// The gear that points at the trader and at fallen stars.
const TRADER_FINDER: u16 = 301;
const STAR_FINDER: u16 = 302;
const STARFALL: &str = "objStarfall";
const ARROW_SPRITE: &str = "sprArrowSmall";
/// Water, the trader and a fallen star, a frame each.
const POINTERS_SPRITE: &str = "sprArrowPointers";
const BAR_SPRITE: &str = "sprGearBars2";
const TICKS_PER_SECOND: f64 = 60.0;
/// Seconds a portal takes to grow, and a chest to show and then to drop.
const GROWING: f64 = 5.0;
const CHEST_SHOWING: f64 = 1.0;
const CHEST_DROPPING: f64 = 0.2;
const CHEST_HEIGHT: f32 = 48.0;
const CHEST_SIZE: f32 = 0.75;
/// Pictures a second of the chest's sprite.
const OPENING_SPEED: f64 = 15.0;
/// The share of a growth the elastic's swing lasts.
const PERIOD: f32 = 0.3;
const BAR_WIDTH: f32 = 335.0;
const SPENT: Color = Color::from_rgba(64, 64, 64, 255);
const PRIZE_ARROW: Color = Color::from_rgba(128, 0, 128, 255);
const ARROW_SCALE: f32 = 0.35;
const ARROW_AWAY: f32 = 20.0;
const TITLE: Color = Color::from_rgba(132, 0, 128, 255);
/// Seconds the card of a level and its track are shown.
const CARD_SECONDS: f64 = 8.0;
const CARD_Y: f32 = 128.0;
const NODE_GAP: f32 = 40.0;
/// Seconds the warning of the first level stays before it fades.
const WARNING_SECONDS: f64 = 4.0;
const FADE_SECONDS: f64 = 1.0 / 6.0;

/// Overshoots and settles, from `from` to `to`.
fn elastic(from: f32, to: f32, share: f32) -> f32 {
    if share >= 1.0 {
        return to;
    }

    let turn = (share - PERIOD / 4.0) * std::f32::consts::TAU / PERIOD;

    from + (to - from) * (2.0_f32.powf(-10.0 * share.max(0.0)) * turn.sin() + 1.0)
}

/// Draws an arrow `away` from a player, turned that way.
fn arrow_at(
    arrow: &Animation,
    frame: usize,
    player: Vec2,
    away: Vec2,
    color: Color,
    view: Rect,
    scale: f32,
) {
    let at = player + away - view.point();
    let bounds = arrow.bounds(Vec2::ZERO);
    let side = bounds.size() * ARROW_SCALE;
    let corner = (at + bounds.point() * ARROW_SCALE) * scale;

    arrow.draw_frame_rotated(
        frame,
        Rect::new(corner.x, corner.y, side.x * scale, side.y * scale),
        at * scale,
        away.y.atan2(away.x),
        color,
    );
}

pub struct Voidland {
    shadow: Animation,
    arrow: Animation,
    pointers: Animation,
    /// When each portal and chest was first seen, and each chest seen open.
    seen: BTreeMap<u32, f64>,
    opened: BTreeMap<u32, f64>,
    /// The level whose card is shown, and since when.
    card: Option<(u32, f64)>,
    /// Since when the run is over.
    ended: Option<f64>,
    /// The original's words before its first level, out of its program.
    warning: Option<String>,
}

impl Voidland {
    pub fn load(assets: &mut Assets) -> Result<Self> {
        Ok(Self {
            shadow: Animation::load(assets, SHADOW_SPRITE)?,
            arrow: Animation::load(assets, ARROW_SPRITE)?,
            pointers: Animation::load(assets, POINTERS_SPRITE)?,
            seen: BTreeMap::new(),
            opened: BTreeMap::new(),
            card: None,
            ended: None,
            warning: assets.void_warning(),
        })
    }

    /// Notes what turned up and went.
    pub fn update(&mut self, world: &World, now: f64) {
        let level = world.void_view().map(|run| run.level);

        if level != self.card.map(|(level, _)| level) {
            self.card = level.map(|level| (level, now));
            self.seen.clear();
            self.opened.clear();
        }

        self.ended = world
            .void_view()
            .filter(|run| run.over)
            .map(|_| self.ended.unwrap_or(now));

        for object in world.map().objects() {
            if object.name == VOID_PORTAL || object.name == VOID_CHEST {
                // A portal that was there before the screen was opened is grown.
                self.seen.entry(object.id).or_insert(now);
            }

            if object.name == VOID_CHEST && object.frame > 0 {
                self.opened.entry(object.id).or_insert(now);
            }
        }
    }

    /// Draws a portal or a chest. `false` for anything else.
    pub fn draw_object(
        &self,
        scenery: &Scenery,
        object: &Object,
        view: Rect,
        scale: f32,
        now: f64,
    ) -> bool {
        let chest = object.name == VOID_CHEST;

        if !chest && object.name != VOID_PORTAL {
            return false;
        }

        let Some(animation) = scenery.animation(object) else {
            return false;
        };
        let age = self.seen.get(&object.id).map_or(0.0, |&born| now - born);
        let at = object.position - view.point();
        let (size, lift, frame) = if chest {
            let size = elastic(0.0, CHEST_SIZE, (age / CHEST_SHOWING) as f32);
            let dropped = ((age - CHEST_SHOWING) / CHEST_DROPPING).clamp(0.0, 1.0) as f32;
            let frame = self
                .opened
                .get(&object.id)
                .map_or(0, |&since| ((now - since) * OPENING_SPEED) as usize);
            let last = 7;

            (size, CHEST_HEIGHT * (1.0 - dropped), frame.min(last))
        } else {
            (elastic(0.0, 1.0, (age / GROWING) as f32), 0.0, 0)
        };
        let base = if chest { CHEST_SIZE } else { 1.0 };

        self.shadow.draw(
            0,
            at + vec2(0.0, 12.0),
            scale,
            false,
            faded(WHITE, 0.5 * (size / base).clamp(0.0, 1.0)),
        );

        let bounds = animation.bounds(Vec2::ZERO);
        let corner = (at - vec2(0.0, lift) + bounds.point() * size) * scale;
        let area = Rect::new(
            corner.x,
            corner.y,
            bounds.w * size * scale,
            bounds.h * size * scale,
        );

        animation.draw_stretched(frame, area, WHITE);

        true
    }

    /// The arrow around each player towards the nearest enemy, or the prize once
    /// there is none.
    pub fn draw_arrows(&self, world: &World, players: &[Vec2], view: Rect, scale: f32, now: f64) {
        let Some(run) = world.void_view().filter(|run| !run.over) else {
            return;
        };

        for &player in players {
            let enemy = world
                .enemies()
                .iter()
                .filter(|enemy| enemy.species != Species::ToxicCrystal)
                .map(|enemy| enemy.position)
                .min_by(|a, b| a.distance(player).total_cmp(&b.distance(player)));
            let Some((target, color, beat)) = enemy
                .map(|at| (at, WHITE, 0.3))
                .or_else(|| run.prize.map(|at| (at, PRIZE_ARROW, 0.15)))
            else {
                continue;
            };
            let Some(way) = (target - player).try_normalize() else {
                continue;
            };
            let sway = (now / beat).sin() as f32 * 3.0;

            arrow_at(
                &self.arrow,
                0,
                player,
                way * (ARROW_AWAY + sway),
                color,
                view,
                scale,
            );
        }
    }

    /// The arrows of `theSeeker` towards open water, of the gear that finds the
    /// trader and of the one that finds fallen stars.
    pub fn draw_pointers(
        &self,
        world: &World,
        players: &[Vec2],
        seeking: bool,
        view: Rect,
        scale: f32,
        now: f64,
    ) {
        if world.in_void() {
            return;
        }

        let named = |name: &'static str| {
            world
                .map()
                .objects()
                .iter()
                .filter(move |object| object.name == name)
                .map(|object| object.position)
        };
        let sway = (now / POINTER_BEAT).sin() as f32 * 3.0;

        for &player in players.iter().filter(|&&at| {
            world
                .map()
                .rooms()
                .iter()
                .all(|room| !room.area.contains(at))
        }) {
            let nearest =
                |name| named(name).min_by(|a, b| a.distance(player).total_cmp(&b.distance(player)));
            let targets = [
                seeking.then(|| world.nearest_water(player)).flatten(),
                world
                    .owns_item(TRADER_FINDER)
                    .then(|| nearest(TRADER))
                    .flatten(),
                world
                    .owns_item(STAR_FINDER)
                    .then(|| nearest(STARFALL))
                    .flatten(),
            ];

            for (frame, target) in targets.into_iter().enumerate() {
                let Some(way) = target.and_then(|at| (at - player).try_normalize()) else {
                    continue;
                };

                arrow_at(
                    &self.pointers,
                    frame,
                    player,
                    way * (POINTER_AWAY + sway),
                    WHITE,
                    view,
                    scale,
                );
            }
        }
    }

    /// The time and enemies of the level and its card. Returns whether the screen
    /// at the end of the run is to be left.
    pub fn draw_hud(
        &mut self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        confirmed: bool,
        now: f64,
    ) -> bool {
        let Some(run) = world.void_view() else {
            return false;
        };
        let size = gui::size();

        if run.over {
            let alpha = self
                .ended
                .map_or(0.0, |since| ((now - since) / FADE_SECONDS).min(1.0) as f32);

            gui.rect(crate::lui::screen(), faded(BLACK, alpha / 1.25));
            gui.text(
                Face::Menu,
                strings.get("uiFinishedVoid"),
                vec2(size.x * 0.5, 40.0),
                3.0 * alpha,
                Align::Centre,
                faded(TITLE, alpha),
            );

            for (text, down, grown) in [
                (
                    format!("{} {}", strings.get("uiVoidLevel"), run.level),
                    104.0,
                    1.25,
                ),
                // The leaderboards are Steam's, without which the original shows this.
                ("???".to_owned(), size.y * 0.5, 3.0),
                (strings.get("uiReturn").to_owned(), size.y - 40.0, 1.5),
            ] {
                gui.text(
                    Face::Menu,
                    &text,
                    vec2(size.x * 0.5, down),
                    grown * alpha,
                    Align::Centre,
                    faded(WHITE, alpha),
                );
            }

            return confirmed && alpha >= 1.0;
        }

        let cleared = run.prize.is_some();
        let seconds = run.left / TICKS_PER_SECOND as u32;
        let enemies = world
            .enemies()
            .iter()
            .filter(|enemy| {
                enemy.species != Species::ToxicCrystal && enemy.species != Species::Spikes
            })
            .count();
        let colour = if cleared { SPENT } else { WHITE };

        gui.text(
            Face::Menu,
            &format!(
                "{:02}:{:02}\n{}: {enemies}",
                seconds / 60,
                seconds % 60,
                strings.get("uiEnemiesLeft")
            ),
            vec2(size.x * 0.5 + 11.25, size.y - 110.0),
            1.25,
            Align::Centre,
            colour,
        );

        let bar = vec2(size.x * 0.5 - BAR_WIDTH * 0.5, size.y - 75.0);
        let filled = (run.left as f32 / LEVEL_TICKS as f32 * BAR_WIDTH).floor();

        gui.sprite(BAR_SPRITE, 0, bar, 1.0, WHITE);
        gui.part(
            BAR_SPRITE,
            1,
            Rect::new(0.0, 0.0, filled, 8.0),
            Rect::new(bar.x, bar.y, filled, 8.0),
            colour,
        );
        self.draw_card(gui, strings, now);

        false
    }

    fn draw_card(&self, gui: &mut Gui<'_>, strings: &Strings, now: f64) {
        let Some((level, since)) = self.card else {
            return;
        };
        let age = now - since;
        let size = gui::size();

        if age < CARD_SECONDS {
            let alpha = ((CARD_SECONDS - age) as f32).min(1.0);
            let grown = elastic(0.0, 3.0, (age / 1.2) as f32);

            gui.rect(
                Rect::new(0.0, CARD_Y - 24.0, size.x, 48.0),
                faded(BLACK, 0.5 * alpha),
            );
            gui.text(
                Face::Menu,
                &format!("{} {level}", strings.get("uiLevel")),
                vec2(size.x * 0.5, CARD_Y + 5.0),
                grown,
                Align::Centre,
                faded(WHITE, alpha),
            );

            // How far the next chest is.
            let step = (level - 1) % CHEST_EVERY + 1;

            for node in 1..=CHEST_EVERY {
                let across = (node as f32 - (CHEST_EVERY + 1) as f32 * 0.5) * NODE_GAP;
                let colour = if node <= step { WHITE } else { SPENT };

                gui.circle(
                    vec2(size.x * 0.5 + across, CARD_Y + 48.0),
                    8.0,
                    faded(colour, alpha),
                );
            }
        }

        let Some(warning) = self.warning.as_deref().filter(|_| level == 1) else {
            return;
        };
        let alpha = (1.0 - (age - WARNING_SECONDS) / FADE_SECONDS).clamp(0.0, 1.0) as f32;

        if alpha <= 0.0 {
            return;
        }

        gui.rect(crate::lui::screen(), faded(BLACK, alpha * 0.5));
        gui.text(
            Face::Menu,
            warning,
            size * 0.5,
            elastic(1.0, 3.0, age as f32) / 1.7,
            Align::Centre,
            faded(WHITE, alpha),
        );
    }
}
