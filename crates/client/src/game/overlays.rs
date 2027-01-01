//! What the game screen lays over the world: death, running crafts and the
//! frame rate.

use forager_sim::{GAME_OVER_LEAD, GAME_OVER_TICKS, Map, Species, World};
use macroquad::prelude::*;

use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::elastic;
use crate::input::{Controls, action};
use crate::lui;
use crate::placement::Lens;
use crate::session::Fall;
use crate::strings::Strings;

/// How big what a station is making is shown on it, and its count's scale.
const JOB_ICON_SCALE: f32 = 0.75;
const JOB_TEXT_SCALE: f32 = 0.3;
const JOB_TEXT_AT: Vec2 = vec2(10.666_67, 8.0);
const KNOCKED_OUT: &str = "KNOCKED OUT";
const DEATH_SHADE: Color = Color::from_rgba(40, 0, 0, 150);
const DEATH_SCALE: f32 = 4.0;
/// How much of `objGameOver` comes in each tick, and its title's size and speed.
const OVER_FADE: f32 = 0.05;
const OVER_SHADE: f32 = 1.0 / 1.5;
const OVER_SCALE: f32 = 3.0;
const OVER_POP_TICKS: f32 = 60.0;
/// The boss lines against the title's size.
const OVER_LINE_SCALE: f32 = 0.4;

/// Whether a press asks the game over screen to leave.
pub(super) fn skipped(controls: Controls) -> bool {
    [action::MENU, action::INTERACT, action::ATTACK, action::MISC]
        .into_iter()
        .any(|action| controls.pressed(action))
        || !controls.pad && gui::clicked()
}

/// `objGameOver` for a lone player, with how often each boss of a sigil can still
/// be faced; with company the player is only out for a moment.
pub(super) fn draw_death(gui: &mut Gui<'_>, strings: &Strings, world: &World, fall: Option<Fall>) {
    let size = gui::size();
    let middle = size * 0.5;
    let Some(fall) = fall else {
        gui.rect(lui::screen(), DEATH_SHADE);
        gui.text(
            Face::Plain,
            KNOCKED_OUT,
            middle,
            DEATH_SCALE,
            Align::Centre,
            WHITE,
        );

        return;
    };
    let title = if fall.in_dungeon {
        "uiDungeonFailed"
    } else {
        "uiGameOver"
    };
    let age = f32::from((GAME_OVER_TICKS + GAME_OVER_LEAD).saturating_sub(fall.left));
    let alpha = (age * OVER_FADE).min(1.0);
    let scale = elastic(0.0, OVER_SCALE, age, OVER_POP_TICKS);

    gui.rect(lui::screen(), faded(BLACK, alpha * OVER_SHADE));
    gui.text(
        Face::Menu,
        strings.get(title),
        middle - vec2(0.0, 100.0 * alpha),
        scale,
        Align::Centre,
        faded(RED, alpha),
    );

    for (line, (species, left)) in world.boss_lives().enumerate() {
        let name = strings.get(boss_name(species));
        let text = match left {
            0 => strings.get("uiDespawning").replace('@', name),
            1 => format!("1 {}", strings.get("uiDespawnSingle").replace('@', name)),
            _ => format!("{left} {}", strings.get("uiDespawn").replace('@', name)),
        };

        gui.text(
            Face::Menu,
            &text,
            middle + vec2(0.0, line as f32 * 30.0 - 75.0 * alpha),
            scale * OVER_LINE_SCALE,
            Align::Centre,
            faded(WHITE, alpha),
        );
    }
}

/// The language files' key of a sigil's boss.
const fn boss_name(species: Species) -> &'static str {
    match species {
        Species::SlimeKing => "bossName3",
        Species::SkeletonKing => "bossName4",
        Species::DarkBeet => "bossName5",
        _ => "bossName6",
    }
}

/// What each station is making and how many are left, on the station.
pub(super) fn draw_jobs(gui: &mut Gui<'_>, strings: &Strings, map: &Map, lens: Lens) {
    for object in map.objects() {
        let Some(job) = object.job.as_ref().filter(|job| job.remaining > 0) else {
            continue;
        };

        gui.item(
            &job.item,
            lens.on_screen(object.position),
            JOB_ICON_SCALE * lens.zoom(),
            WHITE,
        );
        gui.text(
            Face::Plain,
            &format!("x{}", strings.number(job.remaining.into())),
            lens.on_screen(object.position + JOB_TEXT_AT),
            JOB_TEXT_SCALE * lens.zoom(),
            Align::Centre,
            WHITE,
        );
    }
}

/// The frames of the last second, coloured where they are few.
pub(super) fn draw_fps(gui: &mut Gui<'_>) {
    let fps = get_fps();
    let colour = match fps {
        ..=30 => RED,
        31..=45 => ORANGE,
        _ => WHITE,
    };

    gui.text(
        Face::Plain,
        &fps.to_string(),
        vec2(gui::size().x - 16.0, 24.0),
        1.0,
        Align::Right,
        colour,
    );
}
