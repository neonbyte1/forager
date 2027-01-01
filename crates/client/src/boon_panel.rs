//! The choice between the two boons of a shrine.

use forager_sim::{ALTAR, ALTAR_BOONS, World, buff};
use macroquad::prelude::*;

use crate::font::Font;
use crate::input::{self, action};
use crate::status::Status;

const CARD: Vec2 = vec2(250.0, 170.0);
const GAP: f32 = 16.0;
const TITLE_SCALE: f32 = 2.0;
const TEXT_SCALE: f32 = 1.0;
const ICON_SCALE: f32 = 2.0;
const ICON: f32 = 64.0;
const PADDING: f32 = 12.0;
const LINE: f32 = 22.0;
const BACKGROUND: Color = Color::from_rgba(40, 32, 52, 240);
const SELECTED: f32 = 3.0;

/// Name and what it does, by buff number from the first boon on.
const BOONS: [(&str, &str); 8] = [
    ("HOARDER", "double drops, collected"),
    ("INDUSTRIOUS", "structures work faster"),
    ("SCHOLAR", "scrolls fall around you"),
    ("DEXTEROUS", "move and swing faster"),
    ("EXCAVATOR", "dig spots appear"),
    ("BUILDER", "cheaper structures"),
    ("COLONIST", "cheaper land"),
    ("MERCHANT", "sell for double"),
];

/// Name and what it gives of the blood altar's boons, which all cost a heart.
const BLOOD: [(&str, &str); ALTAR_BOONS as usize] = [
    ("GLUTTONY", "a bunch of food"),
    ("AVARICE", "coins and gems"),
    ("WRATH", "more damage for good"),
    ("MADNESS", "three levels"),
    ("TERMINATION", "a droid and grenades"),
    ("DOOM", "demonic scrolls"),
    ("HERMETICS", "a bunch of potions"),
    ("CHALLENGE", "challenging enemies"),
];

pub struct BoonPanel {
    pub shrine: u32,
    selected: usize,
}

impl BoonPanel {
    pub const fn new(shrine: u32) -> Self {
        Self {
            shrine,
            selected: 0,
        }
    }

    /// Whether the altar offers them, not a shrine.
    fn of_blood(&self, world: &World) -> bool {
        world
            .map()
            .objects()
            .iter()
            .any(|object| object.id == self.shrine && object.name == ALTAR)
    }

    /// The two boons offered, once the host has said which.
    pub fn offer(&self, world: &World) -> Option<[u8; 2]> {
        world
            .map()
            .objects()
            .iter()
            .find(|object| object.id == self.shrine)?
            .upkeep
            .offer
    }

    /// Which choice the cursor is on.
    pub const fn selected(&self) -> usize {
        self.selected
    }

    /// Takes this frame's keys and mouse, and says what was chosen.
    pub fn input(&mut self, world: &World) -> Option<u8> {
        let offer = self.offer(world)?;

        let controls = input::menu();

        if controls.stepped(action::LEFT) {
            self.selected = 0;
        }

        if controls.stepped(action::RIGHT) {
            self.selected = 1;
        }

        let mouse = Vec2::from(mouse_position());
        let mut chosen = is_key_pressed(KeyCode::Enter)
            || is_key_pressed(KeyCode::Space)
            || controls.pad && controls.pressed(action::INTERACT);

        for place in 0..offer.len() {
            if !controls.pad && card(place).contains(mouse) {
                self.selected = place;
                chosen |= is_mouse_button_pressed(MouseButton::Left);
            }
        }

        chosen.then_some(offer[self.selected])
    }

    pub fn draw(&self, world: &World, status: &Status, font: &Font) {
        let Some(offer) = self.offer(world) else {
            return;
        };

        let blood = self.of_blood(world);
        let title = if blood {
            "LOSE 1 MAX HEART FOR"
        } else {
            "CHOOSE A BOON"
        };

        font.draw(
            title,
            vec2(screen_width() * 0.5, card(0).y - LINE),
            TITLE_SCALE,
            YELLOW,
        );

        for (place, &id) in offer.iter().enumerate() {
            let card = card(place);
            let centre = card.center().x;

            draw_rectangle(card.x, card.y, card.w, card.h, BACKGROUND);

            if place == self.selected {
                draw_rectangle_lines(card.x, card.y, card.w, card.h, SELECTED, YELLOW);
            }

            let known = if blood {
                BLOOD.get(usize::from(id))
            } else {
                status.draw_buff(
                    id.into(),
                    vec2(centre - ICON * 0.5, card.y + PADDING),
                    ICON_SCALE,
                );

                usize::from(id)
                    .checked_sub(buff::HOARDER)
                    .and_then(|index| BOONS.get(index))
            };

            if let Some((name, does)) = known {
                let below = card.y + PADDING * 2.0 + ICON;

                font.draw(name, vec2(centre, below), TITLE_SCALE, WHITE);
                font.draw(
                    does,
                    vec2(centre, below + LINE * 1.5),
                    TEXT_SCALE,
                    LIGHTGRAY,
                );
            }
        }
    }
}

fn card(place: usize) -> Rect {
    let left = screen_width() * 0.5 - CARD.x - GAP * 0.5;

    Rect::new(
        left + place as f32 * (CARD.x + GAP),
        (screen_height() - CARD.y) * 0.5,
        CARD.x,
        CARD.y,
    )
}
