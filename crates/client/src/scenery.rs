//! Draws the map: water, land, bridges and what stands on it.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};
use forager_assets::Assets;
use forager_sim::{Map, Object, Room, TILE};
use macroquad::prelude::*;

use crate::ground::{Ground, draw_tile};
use crate::sprite::{Animation, texture};

/// Looks that things take on only while the game runs: fences and gates of each
/// material, and nuclear machines.
const LATER: [&str; 40] = [
    "sprBeetDownIdle",
    "sprGiraffeDownIdle",
    "sprChickenDownIdle",
    "sprCatDownIdle",
    "sprDogDownIdle",
    "sprStoneFence",
    "sprStoneGate",
    "sprSteelFence",
    "sprSteelGate",
    "sprSlimeFence",
    "sprSlimeGate",
    "sprRoyalFence",
    "sprRoyalGate",
    "sprPlasticFence",
    "sprPlasticGate",
    "sprIronFence",
    "sprIronGate",
    "sprGlassFence",
    "sprGlassGate",
    "sprElectronicFence",
    "sprElectronicGate",
    "sprCosmicFence",
    "sprCosmicGate",
    "sprBrickFence",
    "sprBrickGate",
    "sprVoidFence",
    "sprVoidGate",
    "sprFoxmageDab",
    "sprHopFrogDance",
    "sprNuclearFurnace",
    "sprNuclearForge",
    "sprNuclearSewingStation",
    "sprNuclearMiningRod",
    "sprNuclearOffshoreDrill",
    "sprNuclearFlowerPress",
    "sprNuclearFactory",
    "sprNuclearPowerPlant",
    "sprBallista",
    "sprNuclearCarpentry",
    "sprNuclearMasonry",
];
const ENTRANCES: [&str; 7] = [
    "objMuseum",
    "objDruidTree",
    "objSpaceTower",
    "objAncientTombEntrance",
    "objSkullMazeEntrance",
    "objCrystalCaveEntrance",
    "objFireTempleEntrance",
];
/// What bottled rainbow sways a thing between, and how many seconds a sway takes.
const RAINBOW_ENDS: [Color; 2] = [
    Color::from_rgba(252, 69, 73, 255),
    Color::from_rgba(255, 111, 71, 255),
];
const RAINBOW_PERIOD: f64 = 5.0;

pub struct Scenery {
    /// `None` for open ground, which has no tiles.
    ground: Option<Ground>,
    /// By sprite name.
    sprites: BTreeMap<String, Animation>,
    /// The overall colour of each sprite, for debris.
    colors: BTreeMap<String, Color>,
    /// The tilesets rooms are built from.
    room_tiles: BTreeMap<String, Vec<Texture2D>>,
    /// `rainbowsForever`: everything but the buildings' entrances shimmers.
    pub rainbows_forever: bool,
}

impl Scenery {
    pub fn load<'a>(
        assets: &mut Assets,
        map: &'a Map,
        spawnable: impl Iterator<Item = &'a Object>,
    ) -> Result<Self> {
        let ground = map
            .tile(0, 0)
            .is_some()
            .then(|| Ground::load(assets))
            .transpose()?;

        let decor = map.rooms().iter().flat_map(|room| &room.decor);
        let later: Vec<String> = LATER.iter().map(|&name| name.to_owned()).collect();
        let names: BTreeSet<&String> = map
            .objects()
            .iter()
            .chain(spawnable)
            .filter_map(|object| object.sprite.as_ref())
            .chain(decor.map(|(sprite, _)| sprite))
            .chain(&later)
            .collect();
        let mut sprites = BTreeMap::new();
        let mut colors = BTreeMap::new();

        for name in names {
            let animation =
                Animation::load(assets, name).with_context(|| format!("loading sprite {name}"))?;

            let (frames, _) = assets.frames(name)?;

            if let Some(first) = frames.first() {
                colors.insert(name.clone(), average_color(first));
            }

            sprites.insert(name.clone(), animation);
        }

        let mut room_tiles = BTreeMap::new();

        for layer in map.rooms().iter().flat_map(|room| &room.layers) {
            if !room_tiles.contains_key(&layer.tileset) {
                let tiles = assets.tiles(&layer.tileset)?.iter().map(texture).collect();

                room_tiles.insert(layer.tileset.clone(), tiles);
            }
        }

        Ok(Self {
            room_tiles,
            rainbows_forever: false,
            ground,
            sprites,
            colors,
        })
    }

    /// The floor and walls of a room.
    fn draw_room(&self, room: &Room, view: Rect, scale: f32) {
        clear_background(BLACK);

        let corner = room.area.min;

        self.draw_layers(room, corner, view, scale);

        for (sprite, position) in &room.decor {
            if let Some(animation) = self.sprites.get(sprite) {
                animation.draw(0, *position - view.point(), scale, false, WHITE);
            }
        }
    }

    fn draw_layers(&self, room: &Room, corner: Vec2, view: Rect, scale: f32) {
        for layer in &room.layers {
            let Some(tiles) = self.room_tiles.get(&layer.tileset) else {
                continue;
            };

            for (number, &tile) in layer.tiles.iter().enumerate() {
                if tile == 0 || layer.columns == 0 {
                    continue;
                }

                let cell = vec2(
                    (number % layer.columns) as f32,
                    (number / layer.columns) as f32,
                );
                let at = corner + cell * TILE - view.point();

                if at.x > -TILE && at.y > -TILE && at.x < view.w && at.y < view.h {
                    draw_tile(tiles, tile as usize, at, scale);
                }
            }
        }
    }

    /// Everything that lies below players and objects. `view` is in world pixels.
    pub fn draw_ground(&self, map: &Map, view: Rect, scale: f32) {
        // The view is always within one region, so its middle says which.
        let middle = view.center();

        if let Some(room) = map.rooms().iter().find(|room| room.area.contains(middle)) {
            self.draw_room(room, view, scale);

            return;
        }

        if let Some(ground) = &self.ground {
            ground.draw(map, view, scale, get_time());
        }
    }

    /// Whether any part of the object is in `view`. Its position alone would hide
    /// tall things while most of them is still on screen.
    pub fn visible(&self, object: &Object, view: Rect) -> bool {
        !object.hidden
            && self
                .animation(object)
                .is_some_and(|animation| animation.bounds(object.position).overlaps(&view))
    }

    /// The colour of what flies off an object with this sprite.
    pub fn color(&self, sprite: &str) -> Color {
        self.colors.get(sprite).copied().unwrap_or(GRAY)
    }

    /// The object's picture as it collapses: `share` goes from 0 to 1.
    pub fn draw_collapse(&self, sprite: &str, position: Vec2, share: f32, view: Rect, scale: f32) {
        let Some(animation) = self.sprites.get(sprite) else {
            return;
        };
        let full = animation.bounds(position - view.point());
        // Wider and flatter around its base, and fading.
        let size = vec2(full.w * (1.0 + share * 0.4), full.h * (1.0 - share));
        let area = Rect::new(
            (full.center().x - size.x * 0.5) * scale,
            (full.bottom() - size.y) * scale,
            size.x * scale,
            size.y * scale,
        );

        animation.draw_stretched(0, area, Color::new(1.0, 1.0, 1.0, 1.0 - share));
    }

    /// `shift` moves the picture without moving the object.
    pub fn draw_object(&self, object: &Object, shift: Vec2, view: Rect, scale: f32) {
        let Some(animation) = self.animation(object) else {
            return;
        };

        animation.draw(
            object.frame.into(),
            object.position + shift - view.point(),
            scale,
            false,
            tint_of(object, self.rainbows_forever && !entrance(&object.name)),
        );
    }

    /// Loads the sprite of an object that took one the map did not have at first.
    pub fn require(&mut self, assets: &mut Assets, object: &Object) {
        if let Some(name) = &object.sprite
            && !self.sprites.contains_key(name)
            && let Ok(animation) = Animation::load(assets, name)
        {
            self.sprites.insert(name.clone(), animation);
        }
    }

    /// A loaded sprite by its name.
    pub fn sprite(&self, name: &str) -> Option<&Animation> {
        self.sprites.get(name)
    }

    pub fn animation(&self, object: &Object) -> Option<&Animation> {
        object
            .sprite
            .as_ref()
            .and_then(|name| self.sprites.get(name))
    }
}

/// Whether a building's entrance, which `rainbowsForever` spares.
fn entrance(name: &str) -> bool {
    ENTRANCES.contains(&name)
}

/// The shimmer of bottled rainbow at this moment.
pub fn rainbow() -> Color {
    let share = 0.5 + 0.5 * (get_time() / RAINBOW_PERIOD * std::f64::consts::TAU).sin() as f32;
    let [from, to] = RAINBOW_ENDS;
    let blend = |from: f32, to: f32| from + (to - from) * share;

    Color::new(
        blend(from.r, to.r),
        blend(from.g, to.g),
        blend(from.b, to.b),
        1.0,
    )
}

/// The colour a thing was dyed, or the shimmer of bottled rainbow.
fn tint_of(object: &Object, forever: bool) -> Color {
    let upkeep = object.upkeep;

    if forever || upkeep.rainbow > 0 {
        return rainbow();
    }

    upkeep.dye.map_or(WHITE, |dye| {
        let [red, green, blue, _] = dye.to_le_bytes();

        Color::from_rgba(red, green, blue, u8::MAX)
    })
}

/// Of the pixels that are not clear.
fn average_color(image: &forager_assets::RgbaImage) -> Color {
    let mut sum = [0.0_f32; 3];
    let mut count = 0.0_f32;

    for pixel in image.pixels().filter(|pixel| pixel.0[3] > u8::MAX / 2) {
        for (total, &channel) in sum.iter_mut().zip(&pixel.0) {
            *total += f32::from(channel);
        }

        count += 1.0;
    }

    let [r, g, b] = sum.map(|total| total / count.max(1.0) / f32::from(u8::MAX));

    Color::new(r, g, b, 1.0)
}
