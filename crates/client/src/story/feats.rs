//! `rmFeats`: every feat, how far along it is and what it gives.

use forager_sim::{FEATS, World};
use macroquad::prelude::*;

use crate::gui::{self, Align, Face, Gui, faded};
use crate::input::{self, action};
use crate::lui;
use crate::strings::Strings;

const COLUMNS: usize = 3;
const FIRST_ROW: f32 = 250.0;
const ROW_STEP: f32 = 200.0;
const LOWEST: f32 = -6500.0;
const WHEEL: f32 = 50.0;
const KEYS: f32 = 25.0;
const BOX_SPRITE: &str = "sprTextBox";
const LOCKED_BOX_SPRITE: &str = "sprTextBoxDisabled";
const ICON_SPRITE: &str = "sprFeats";
const LOCKED_SPRITE: &str = "sprFeatsLocked";
const BAR_SPRITE: &str = "sprFeatBar";
const REWARD_SPRITE: &str = "sprCosmeticItemIcons";
const BAR_WIDTH: f32 = 360.0;
const UNKNOWN: &str = "????";

#[derive(Default)]
pub struct FeatList {
    /// Units scrolled, never above zero.
    scroll: f32,
}

impl FeatList {
    pub fn screen(&mut self, gui: &mut Gui<'_>, strings: &Strings, world: &World) -> bool {
        let size = gui::size();
        let controls = input::menu();
        let (_, wheel) = mouse_wheel();

        if wheel != 0.0 {
            self.scroll += WHEEL * wheel.signum();
        }

        for (direction, by) in [(action::UP, KEYS), (action::DOWN, -KEYS)] {
            if controls.down(direction) {
                self.scroll += by;
            }
        }

        self.scroll = self.scroll.clamp(LOWEST, 0.0);
        gui.rect(lui::screen(), BLACK);

        let feats = world.feats();

        for id in 0..FEATS {
            let centre = vec2(
                size.x / 6.0 - 10.0 + size.x / 3.0 * (id % COLUMNS) as f32,
                self.scroll + FIRST_ROW + ROW_STEP * (id / COLUMNS) as f32,
            );

            if centre.y < -ROW_STEP || centre.y > size.y + ROW_STEP {
                continue;
            }

            entry(
                gui,
                strings,
                id,
                centre,
                feats.unlocked[id],
                feats.progress[id],
            );
        }

        gui.text(
            Face::Plain,
            &format!(
                "{} {}/{FEATS}",
                strings.get("uiFeatsAchieved"),
                feats.completed()
            ),
            vec2(size.x * 0.5, 32.0),
            1.5,
            Align::Centre,
            WHITE,
        );

        true
    }
}

fn entry(
    gui: &mut Gui<'_>,
    strings: &Strings,
    id: usize,
    centre: Vec2,
    unlocked: bool,
    progress: f64,
) {
    let (x, y) = (centre.x, centre.y);
    let alpha = if unlocked { 1.0 } else { 0.75 };
    let tint = faded(WHITE, alpha);
    let grey = Color::from_rgba(128, 128, 128, 255);
    let (sprite, icon, text, name_colour) = if unlocked {
        (BOX_SPRITE, ICON_SPRITE, WHITE, GREEN)
    } else {
        (LOCKED_BOX_SPRITE, LOCKED_SPRITE, grey, DARKGRAY)
    };

    gui.nine(
        sprite,
        2,
        Rect::new(x - 190.0, y - 60.0, 375.0, 110.0),
        tint,
    );
    gui.round_rect(
        Rect::new(x - 190.0, y - 20.0, 374.0, 50.0),
        faded(BLACK, alpha * 0.35),
    );
    gui.sprite(icon, id, vec2(x - 150.0, y + 5.0), 1.0, faded(text, alpha));

    let name = if unlocked {
        strings.get(&format!("featName{id}")).replace('\n', " ")
    } else {
        UNKNOWN.to_owned()
    };

    gui.fitted(
        Face::Plain,
        &name,
        vec2(x + 20.0, y - 38.0),
        1.5,
        260.0,
        name_colour,
    );

    let description = strings.get(&format!("featDesc{id}")).to_owned();
    let wrapped = gui.wrap(Face::Plain, &description, 1.0, 270.0);

    gui.text(
        Face::Plain,
        &wrapped,
        vec2(x + 20.0, y + 5.0),
        1.0,
        Align::Centre,
        text,
    );

    let width = BAR_WIDTH * (progress / 100.0).clamp(0.0, 1.0) as f32;

    gui.sprite(BAR_SPRITE, 0, vec2(x - 180.0, y + 48.0), 1.0, tint);
    gui.part(
        BAR_SPRITE,
        1,
        Rect::new(0.0, 0.0, width, 15.0),
        Rect::new(x - 180.0, y + 48.0, width, 15.0),
        tint,
    );

    let rewarded = u8::try_from(id).is_ok_and(|id| World::feat_reward(id).is_some());

    if unlocked && rewarded {
        gui.text(
            Face::Plain,
            &format!("{}:", strings.get("uiReward")),
            vec2(x - 20.0, y + 75.0),
            1.0,
            Align::Centre,
            name_colour,
        );
        gui.sprite(REWARD_SPRITE, id, vec2(x + 45.0, y + 75.0), 2.0, tint);
    }
}
