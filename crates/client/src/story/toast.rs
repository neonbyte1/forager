//! `WorldControl_Draw_64`: the toast of an unlocked feat.

use forager_sim::World;
use macroquad::prelude::*;

use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::elastic;
use crate::strings::Strings;

const TICKS_PER_SECOND: f32 = 60.0;
const STAY: f32 = 5.0 * TICKS_PER_SECOND;
const POP: f32 = 60.0;
const FLASH: f32 = 60.0;
const SIZE: Vec2 = vec2(420.0, 130.0);
const ICON_SPRITE: &str = "sprFeats";
const REWARD_SPRITE: &str = "sprCosmeticItemIcons";

pub struct Toast {
    feat: u8,
    age: f32,
}

impl Toast {
    pub const fn new(feat: u8) -> Self {
        Self { feat, age: 0.0 }
    }

    /// `false` once it is over.
    pub fn draw(&mut self, gui: &mut Gui<'_>, strings: &Strings, elapsed: f32) -> bool {
        self.age += elapsed * TICKS_PER_SECOND;

        let pop = elastic(0.0, 1.0, self.age, POP);
        let size = gui::size();
        let centre = vec2(size.x * 0.5, SIZE.y * 0.5 * pop + 8.0);
        let area = Rect::new(
            centre.x - SIZE.x * 0.5 * pop,
            centre.y - SIZE.y * 0.5 * pop,
            SIZE.x * pop,
            SIZE.y * pop,
        );

        gui.round_rect(area, faded(BLACK, 0.75));
        gui.sprite(
            ICON_SPRITE,
            self.feat.into(),
            vec2(area.x + 48.0, centre.y),
            pop,
            WHITE,
        );

        let left = area.x + 96.0;

        gui.text(
            Face::Plain,
            strings.get(&format!("featName{}", self.feat)),
            vec2(left, centre.y - 36.0 * pop),
            1.25 * pop,
            Align::Left,
            GREEN,
        );

        let description = strings.get(&format!("featDesc{}", self.feat)).to_owned();

        gui.text(
            Face::Plain,
            &description,
            vec2(left, centre.y - 6.0 * pop),
            0.75 * pop,
            Align::Left,
            WHITE,
        );

        if World::feat_reward(self.feat).is_some() {
            let reward = format!("{}:", strings.get("uiReward"));

            gui.text(
                Face::Plain,
                &reward,
                vec2(left, centre.y + 40.0 * pop),
                pop,
                Align::Left,
                GREEN,
            );
            gui.sprite(
                REWARD_SPRITE,
                self.feat.into(),
                vec2(
                    left + gui.width(Face::Plain, &reward, pop) + 24.0,
                    centre.y + 40.0 * pop,
                ),
                2.0 * pop,
                WHITE,
            );
        }

        gui.rect(area, faded(WHITE, (1.0 - self.age / FLASH).max(0.0)));

        self.age < STAY
    }
}
