//! Hearts, energy, level and buffs in the corner of the window.

use anyhow::Result;
use forager_assets::Assets;
use forager_sim::Vitals;
use macroquad::prelude::*;

use crate::font::Font;
use crate::sprite::Animation;

const HEART_SPRITE: &str = "sprHeart";
const BUFF_SPRITE: &str = "sprBuffs";
/// The frames of the heart picture.
const FULL_HEART: usize = 0;
const EMPTY_HEART: usize = 1;
const CORNER: Vec2 = vec2(12.0, 40.0);
const HEART_SCALE: f32 = 1.0;
const GAP: f32 = 4.0;
const BAR: Vec2 = vec2(220.0, 16.0);
const BAR_BACK: Color = Color::from_rgba(0, 0, 0, 160);
const ENERGY: Color = Color::from_rgba(250, 200, 60, 255);
/// Energy that is on its way.
const COMING: Color = Color::from_rgba(250, 200, 60, 90);
const EXPERIENCE: Color = Color::from_rgba(120, 190, 250, 255);
const THIN_BAR: f32 = 6.0;
const TEXT_SCALE: f32 = 1.0;
const ICON_SCALE: f32 = 1.5;
const ICON: f32 = 48.0;
const TICKS_PER_SECOND: u16 = 60;
/// A buff blinks for this long before it ends, in seconds.
const BLINK_SECONDS: u16 = 20;
const BLINKS_PER_SECOND: f64 = 4.0;

pub struct Status {
    heart: Animation,
    buffs: Animation,
}

impl Status {
    pub fn load(assets: &mut Assets) -> Result<Self> {
        Ok(Self {
            heart: Animation::load(assets, HEART_SPRITE)?,
            buffs: Animation::load(assets, BUFF_SPRITE)?,
        })
    }

    /// The picture of a buff with its top left corner at `at`, in screen pixels.
    pub fn draw_buff(&self, id: usize, at: Vec2, scale: f32) {
        self.buffs.draw_frame(id, at / scale, scale);
    }

    pub fn draw(&self, vitals: &Vitals, font: &Font) {
        let heart = self.heart.bounds(Vec2::ZERO).size() * HEART_SCALE;

        for number in 0..vitals.max_hp {
            let frame = if number < vitals.hp {
                FULL_HEART
            } else {
                EMPTY_HEART
            };
            let at = CORNER + vec2(f32::from(number) * (heart.x + GAP), 0.0);

            self.heart.draw_frame(frame, at / HEART_SCALE, HEART_SCALE);
        }

        let energy = CORNER + vec2(0.0, heart.y + GAP);
        let share = |value: f32| (value / vitals.max_energy.max(1.0)).clamp(0.0, 1.0) * BAR.x;

        draw_rectangle(energy.x, energy.y, BAR.x, BAR.y, BAR_BACK);
        draw_rectangle(energy.x, energy.y, share(vitals.energy_gain), BAR.y, COMING);
        draw_rectangle(energy.x, energy.y, share(vitals.energy), BAR.y, ENERGY);
        font.draw(
            &format!("{:.0}/{:.0}", vitals.energy.ceil(), vitals.max_energy),
            energy + BAR * 0.5,
            TEXT_SCALE,
            WHITE,
        );

        let experience = energy + vec2(0.0, BAR.y + GAP);
        let learnt = (vitals.experience / vitals.next_level).clamp(0.0, 1.0);

        draw_rectangle(experience.x, experience.y, BAR.x, THIN_BAR, BAR_BACK);
        draw_rectangle(
            experience.x,
            experience.y,
            BAR.x * learnt,
            THIN_BAR,
            EXPERIENCE,
        );

        let level = format!("LVL {}", vitals.level);

        font.draw(
            &level,
            experience
                + vec2(
                    BAR.x + font.width(&level, TEXT_SCALE) * 0.5 + GAP * 2.0,
                    0.0,
                ),
            TEXT_SCALE,
            WHITE,
        );
        self.draw_running(vitals, font, experience + vec2(0.0, THIN_BAR + GAP * 2.0));
    }

    fn draw_running(&self, vitals: &Vitals, font: &Font, corner: Vec2) {
        let running = vitals
            .buffs
            .iter()
            .enumerate()
            .filter(|&(_, &ticks)| ticks > 0);

        for (place, (id, &ticks)) in running.enumerate() {
            let at = corner + vec2(place as f32 * (ICON + GAP * 2.0), 0.0);
            let seconds = ticks.div_ceil(TICKS_PER_SECOND);
            let hidden =
                seconds <= BLINK_SECONDS && (get_time() * BLINKS_PER_SECOND) as u64 % 2 == 1;

            if !hidden {
                self.draw_buff(id, at, ICON_SCALE);
            }

            font.draw(
                &clock(u32::from(seconds)),
                at + vec2(ICON * 0.5, ICON + GAP * 2.0),
                TEXT_SCALE,
                WHITE,
            );
        }
    }
}

/// Seconds as minutes and seconds.
pub fn clock(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
