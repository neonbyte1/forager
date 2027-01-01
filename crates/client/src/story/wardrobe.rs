//! `objCosmeticItemMenu`.

use forager_assets::Assets;
use forager_protocol::MenuAction;
use forager_sim::World;
use forager_sim::registry::Slot;
use macroquad::prelude::*;

use super::costume::{Costume, Stance};
use crate::audio::ui;
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::CHALK;
use crate::input::{self, action};
use crate::lui;
use crate::player_menu::Order;
use crate::strings::Strings;

const SHADE: f32 = 0.5;
const ARROW_SPRITE: &str = "sprArrow";
const FIRE_HEAD: u8 = 9;
const FIRE_HEAD_SPRITE: &str = "sprFireHeadSample";
const SLOTS: [Slot; 4] = [Slot::Head, Slot::Body, Slot::Backpack, Slot::Wings];
const ROW_STEP: f32 = 100.0;
const PREVIEW_SCALE: f32 = 15.0;
const ARROW_HALF: f32 = 28.0;
const FRAMES_PER_SECOND: f32 = 10.0;

#[derive(Default)]
pub struct Wardrobe {
    row: usize,
    costume: Costume,
}

/// The next unlocked cosmetic of a slot, `step` places on, wrapping.
fn cycled(world: &World, slot: Slot, worn: u8, step: isize) -> Option<u8> {
    let choices: Vec<u8> = world.wardrobe(slot).collect();
    let at = choices
        .iter()
        .position(|&number| number == worn)
        .unwrap_or(0);
    let count = choices.len() as isize;

    (count > 0).then(|| choices[(at as isize + step).rem_euclid(count) as usize])
}

impl Wardrobe {
    pub fn screen(
        &mut self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        orders: &mut Vec<Order>,
    ) -> bool {
        let size = gui::size();
        let worn = world.outfit().worn;
        let controls = input::menu();
        let mut wear: Vec<u8> = Vec::new();

        gui.rect(lui::screen(), faded(BLACK, SHADE));

        let area = Rect::new(size.x * 0.5 + 100.0, size.y * 0.5 - 230.0, 525.0, 460.0);

        gui.nine(lui::BOX_SPRITE, 2, area, WHITE);

        if controls.stepped(action::UP) {
            self.row = (self.row + SLOTS.len() - 1) % SLOTS.len();
            gui.play(ui::DIALOGUE);
        }

        if controls.stepped(action::DOWN) {
            self.row = (self.row + 1) % SLOTS.len();
            gui.play(ui::DIALOGUE);
        }

        for (row, slot) in SLOTS.into_iter().enumerate() {
            let y = size.y * 0.5 - 150.0 + ROW_STEP * row as f32;
            let label = vec2(size.x * 0.5 + 200.0, y);
            let chosen = self.row == row;
            let colour = if chosen { YELLOW } else { CHALK };

            gui.text(
                Face::Menu,
                strings.get(&format!("uiCustomization{row}")),
                label,
                1.25,
                Align::Centre,
                colour,
            );

            let name = strings
                .get(&format!("cosmeticItem{}", worn[row]))
                .to_owned();

            gui.fitted(
                Face::Menu,
                &name,
                label + vec2(250.0, 0.0),
                1.25,
                170.0,
                colour,
            );

            let mut step = 0;

            if chosen && controls.stepped(action::LEFT) {
                step -= 1;
            }

            if chosen && controls.stepped(action::RIGHT) {
                step += 1;
            }

            for (across, direction) in [(-130.0, -1), (370.0, 1)] {
                let at = label + vec2(across - (label.x - size.x * 0.5 - 200.0), 0.0);
                let button = Rect::new(
                    at.x - ARROW_HALF,
                    at.y - ARROW_HALF,
                    ARROW_HALF * 2.0,
                    ARROW_HALF * 2.0,
                );

                gui.sprite_ext(
                    ARROW_SPRITE,
                    0,
                    at,
                    vec2(direction as f32 * 2.0, 2.0),
                    0.0,
                    WHITE,
                );

                if gui.point_at(button, ui::HOVER) && gui::clicked() {
                    step += direction;
                }
            }

            if step != 0
                && let Some(number) = cycled(world, slot, worn[row], step)
            {
                self.row = row;
                gui.play(ui::TURN);
                wear.push(number);
            }
        }

        if controls.pressed(action::MISC) {
            for slot in SLOTS {
                let choices: Vec<u8> = world.wardrobe(slot).collect();

                if !choices.is_empty() {
                    wear.push(choices[macroquad::rand::gen_range(0, choices.len())]);
                }
            }

            gui.play(ui::SELECT);
        }

        self.preview(
            gui.assets,
            worn,
            vec2(size.x * 0.5 - 300.0, size.y * 0.5 + 100.0),
        );
        orders.extend(
            wear.into_iter()
                .map(|number| Order::Menu(MenuAction::Wear(number))),
        );

        true
    }

    /// Draws the player large, in screen pixels.
    fn preview(&mut self, assets: &mut Assets, mut worn: [u8; 4], at: Vec2) {
        let unit = gui::unit();
        let scale = PREVIEW_SCALE * unit;
        let stance = Stance {
            walking: false,
            frame: (get_time() as f32 * FRAMES_PER_SECOND) as usize,
            at: at / PREVIEW_SCALE,
            scale,
            flipped: false,
        };
        let head = worn[Slot::Head as usize];
        let sample = (head == FIRE_HEAD)
            .then(|| crate::sprite::Animation::load(assets, FIRE_HEAD_SPRITE).ok())
            .flatten();

        if sample.is_some() {
            worn[Slot::Head as usize] = 0;
        }

        self.costume.draw(assets, worn, stance, WHITE, WHITE);

        if let Some(sample) = sample {
            sample.draw(stance.frame, stance.at, scale, false, WHITE);
        }
    }
}
