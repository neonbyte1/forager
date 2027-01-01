//! Draws the dungeons' own things: turned mirrors, dyed keys, ice, flames and the
//! darkness over what nobody has entered.

use std::collections::BTreeMap;

use anyhow::Result;
use forager_assets::Assets;
use forager_sim::{
    DOOR, EMITTER, FAIRY, FIRE_BRAZIER, FROZEN_SMALL, ICE, KEY, LANTERN, MIRROR, Object, Species,
    Tint, VINE, World, ZONE, is_boss_zone,
};
use macroquad::prelude::*;

use crate::font::Font;
use crate::sprite::Animation;

const ICE_DOOR: &str = "sprCrystalCaveDoor";
const DOOR_ICE_SPRITE: &str = "sprFreezeEffectCrystalDoor";
const CHEST_ICE_SPRITE: &str = "sprFreezeEffectChest";
/// A mirror's frame is the quarter turn it faces, and this more while lit.
const LIT: u8 = 4;
const FRAMES_PER_SECOND: f64 = 8.0;
/// The frames of the flames of braziers and lanterns, after the unlit one.
const BRAZIER_FLAMES: u64 = 5;
const LANTERN_FLAMES: u64 = 4;
const FAIRY_FRAMES: u64 = 2;
/// The share of the darkness that lifts each tick after somebody enters.
const LIFTING: f32 = 0.08;
const TICKS_PER_SECOND: f32 = 60.0;
const DARKNESS: Color = BLACK;
/// How long a boss is announced, and how big.
const CARD_SECONDS: f64 = 3.0;
const CARD_SCALE: f32 = 4.0;
/// Where down the screen the card stands.
const CARD_HEIGHT: f32 = 0.3;

/// The names the game gives the bosses of dungeons.
const fn title(species: Species) -> Option<&'static str> {
    match species {
        Species::ThunderBoss => Some("THUNDER ELEMENTAL"),
        Species::WizrobBoss => Some("ICE WIZARD"),
        Species::DemonBoss => Some("GREAT DEMON"),
        _ => None,
    }
}

/// The faintest the ice gets before it is gone.
const THIN_ICE: f32 = 0.2;
const FLAME_COLORS: [Color; 2] = [ORANGE, YELLOW];
const FLAMES: u8 = 8;
const FLAME_SIZE: f32 = 3.0;
const FLAME_SPREAD: f32 = 4.0;
const FLAME_RISE: f32 = 14.0;

const fn dye(tint: Tint) -> Color {
    match tint {
        Tint::White => WHITE,
        Tint::Red => Color::new(1.0, 0.25, 0.25, 1.0),
        Tint::Green => Color::new(0.3, 1.0, 0.3, 1.0),
        Tint::Blue => Color::new(0.35, 0.5, 1.0, 1.0),
    }
}

pub struct Machines {
    door_ice: Animation,
    chest_ice: Animation,
    /// How dark each part of a dungeon still is.
    dark: BTreeMap<u32, f32>,
    /// The boss being announced, and until when.
    card: Option<(&'static str, f64)>,
}

impl Machines {
    pub fn load(assets: &mut Assets) -> Result<Self> {
        Ok(Self {
            door_ice: Animation::load(assets, DOOR_ICE_SPRITE)?,
            chest_ice: Animation::load(assets, CHEST_ICE_SPRITE)?,
            dark: BTreeMap::new(),
            card: None,
        })
    }

    /// The frame an object shows right now where that is not the one it holds.
    pub fn frame(object: &Object, now: f64) -> Option<u8> {
        let tick = (now * FRAMES_PER_SECOND) as u64;
        let frame = match object.name.as_str() {
            FIRE_BRAZIER if object.frame > 0 => 1 + tick % BRAZIER_FLAMES,
            LANTERN if object.frame > 0 => 1 + tick % LANTERN_FLAMES,
            FAIRY => tick % FAIRY_FRAMES,
            _ => return None,
        };

        u8::try_from(frame).ok()
    }

    /// Draws what is not shown as its frame says. Says whether it did.
    pub fn draw(
        object: &Object,
        animation: &Animation,
        shift: Vec2,
        view: Rect,
        scale: f32,
    ) -> bool {
        let at = object.position + shift - view.point();

        match object.name.as_str() {
            KEY => {
                let tint = Tint::ALL[usize::from(object.frame) % Tint::ALL.len()];

                animation.draw(0, at, scale, false, dye(tint));
            }
            MIRROR | EMITTER => {
                // The screen's angles run clockwise, the room's the other way.
                let angle = -f32::from(object.frame % LIT) * std::f32::consts::FRAC_PI_2;

                animation.draw_turned(usize::from(object.frame / LIT), at, scale, angle, false);
            }
            _ => return false,
        }

        true
    }

    /// Ice and flames over an object that has just been drawn.
    pub fn draw_over(&self, object: &Object, view: Rect, scale: f32, now: f64) {
        let ice = match object.name.as_str() {
            // Every door of the cave but the boss's is iced over.
            DOOR if object.sprite.as_deref() == Some(ICE_DOOR) => Some(&self.door_ice),
            FROZEN_SMALL | KEY => Some(&self.chest_ice),
            VINE if object.riddle.burn > 0 => {
                flames(object.position - view.point(), scale, now);

                None
            }
            _ => None,
        };
        let left = 1.0 - object.riddle.thawed / ICE;

        if let Some(ice) = ice.filter(|_| left > 0.0) {
            let alpha = THIN_ICE + (1.0 - THIN_ICE) * left.min(1.0);

            ice.draw(
                0,
                object.position - view.point(),
                scale,
                false,
                Color::new(1.0, 1.0, 1.0, alpha),
            );
        }
    }

    /// Covers what nobody has entered; it lifts once somebody does, which is when a
    /// boss is announced.
    pub fn draw_darkness(&mut self, world: &World, view: Rect, scale: f32, elapsed: f32) {
        for zone in world
            .map()
            .objects()
            .iter()
            .filter(|object| object.name == ZONE)
        {
            let alpha = if zone.frame == 0 {
                self.dark.insert(zone.id, 1.0);

                1.0
            } else {
                let Some(alpha) = self.dark.get_mut(&zone.id) else {
                    continue;
                };

                if *alpha >= 1.0 && world.instance_of(zone.id).is_some_and(is_boss_zone) {
                    self.card = world
                        .enemies()
                        .iter()
                        .filter(|enemy| zone.area().contains(enemy.position))
                        .find_map(|enemy| title(enemy.species))
                        .map(|name| (name, get_time() + CARD_SECONDS));
                }

                *alpha -= LIFTING * elapsed * TICKS_PER_SECOND;

                *alpha
            };
            let area = zone.area();
            let corner = ((area.min - view.point()) * scale).round();
            let size = ((area.max - area.min) * scale).round();

            if alpha > 0.0 {
                draw_rectangle(
                    corner.x,
                    corner.y,
                    size.x,
                    size.y,
                    Color {
                        a: alpha,
                        ..DARKNESS
                    },
                );
            }
        }
    }
}

impl Machines {
    /// The name of the boss whose room was just entered.
    pub fn draw_card(&self, font: &Font) {
        if let Some((name, until)) = self.card
            && get_time() < until
        {
            let at = vec2(screen_width() * 0.5, screen_height() * CARD_HEIGHT);
            let width = font.width(name, CARD_SCALE);

            font.draw(name, at - vec2(width * 0.5, 0.0), CARD_SCALE, WHITE);
        }
    }
}

fn flames(at: Vec2, scale: f32, now: f64) {
    for flame in 0..FLAMES {
        let share = (now * 1.5 + f64::from(flame) / f64::from(FLAMES)).fract() as f32;
        let across = (f32::from(flame) - f32::from(FLAMES - 1) * 0.5) * FLAME_SPREAD;
        let at = (at + vec2(across, -share * FLAME_RISE)) * scale;
        let color = FLAME_COLORS[usize::from(flame) % FLAME_COLORS.len()];
        let size = FLAME_SIZE * scale;

        draw_rectangle(at.x, at.y, size, size, color);
    }
}
