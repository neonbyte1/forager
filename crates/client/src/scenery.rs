//! Draws the map: water, land, bridges and what stands on it.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};
use forager_assets::Assets;
use forager_sim::{Biome, LAND_TILES, MAP_TILES, Map, Object, TILE};
use macroquad::prelude::*;

use crate::sprite::{Animation, texture};

const BRIDGE_SPRITE: &str = "sprBridge";
const WATER_SPRITE: &str = "sprWaterTile";
/// How far below its ground tile the cliff face is drawn. Judged by eye: the game
/// draws the ground from code.
const CLIFF_DROP: f32 = 8.0;
/// Behind everything, where there is no water tile.
const DEEP_WATER: Color = Color::from_rgba(40, 90, 160, 255);

struct Tilesets {
    ground: Vec<Texture2D>,
    cliff: Vec<Texture2D>,
    detail: Vec<Texture2D>,
}

pub struct Scenery {
    tilesets: BTreeMap<Biome, Tilesets>,
    /// By sprite name.
    sprites: BTreeMap<String, Animation>,
    water: Option<Animation>,
    bridge: Option<Animation>,
    /// The sprite of each object of the map, in the map's order.
    object_sprites: Vec<Option<String>>,
}

impl Scenery {
    pub fn load(assets: &mut Assets, map: &Map) -> Result<Self> {
        let mut tilesets = BTreeMap::new();
        let mut water = None;
        let mut bridge = None;

        // Open ground has no tiles and needs none of this.
        if map.tile(0, 0).is_some() {
            for biome in biomes() {
                tilesets.insert(biome, load_tilesets(assets, biome)?);
            }

            water = Some(Animation::load(assets, WATER_SPRITE)?);
            bridge = Some(Animation::load(assets, BRIDGE_SPRITE)?);
        }

        let object_sprites: Vec<Option<String>> = map
            .objects()
            .iter()
            .map(|object| {
                object
                    .sprite
                    .as_deref()
                    .or_else(|| assets.object_sprite(&object.name))
                    .map(str::to_owned)
            })
            .collect();
        let mut sprites = BTreeMap::new();

        for name in object_sprites.iter().flatten().collect::<BTreeSet<_>>() {
            let animation =
                Animation::load(assets, name).with_context(|| format!("loading sprite {name}"))?;

            sprites.insert(name.clone(), animation);
        }

        Ok(Self {
            tilesets,
            sprites,
            water,
            bridge,
            object_sprites,
        })
    }

    /// Everything that lies below players and objects. `view` is in world pixels.
    pub fn draw_ground(&self, map: &Map, view: Rect, scale: f32) {
        if self.tilesets.is_empty() {
            return;
        }

        clear_background(DEEP_WATER);

        let columns = tile_range(view.x, view.w);
        let rows = tile_range(view.y - CLIFF_DROP, view.h + CLIFF_DROP);
        let at = |column: usize, row: usize| vec2(column as f32, row as f32) * TILE - view.point();

        if let Some(water) = &self.water {
            for column in columns.clone() {
                for row in rows.clone() {
                    water.draw_frame(0, at(column, row), scale);
                }
            }
        }

        // All cliffs first, so that no cliff covers the land south of it.
        for cliffs in [true, false] {
            for column in columns.clone() {
                for row in rows.clone() {
                    let Some(tile) = map.tile(column, row).filter(|tile| tile.ground != 0) else {
                        continue;
                    };
                    let biome = Biome::of_land(column / LAND_TILES, row / LAND_TILES);
                    let Some(set) = self.tilesets.get(&biome) else {
                        continue;
                    };

                    if cliffs {
                        let below = at(column, row) + vec2(0.0, CLIFF_DROP);

                        draw_tile(&set.cliff, tile.ground, below, scale);
                    } else {
                        draw_tile(&set.ground, tile.ground, at(column, row), scale);

                        if tile.detail != 0 {
                            draw_tile(&set.detail, tile.detail, at(column, row), scale);
                        }
                    }
                }
            }
        }

        if let Some(bridge) = &self.bridge {
            for cell in map.bridges() {
                // The bridge sprite's origin is its centre.
                let centre = (cell.as_vec2() + 0.5) * TILE;

                bridge.draw(0, centre - view.point(), scale, false, WHITE);
            }
        }
    }

    /// Whether any part of the object is in `view`. Its position alone would hide
    /// tall things while most of them is still on screen.
    pub fn visible(&self, index: usize, object: &Object, view: Rect) -> bool {
        self.animation(index)
            .is_some_and(|animation| animation.bounds(object.position).overlaps(&view))
    }

    fn animation(&self, index: usize) -> Option<&Animation> {
        self.object_sprites
            .get(index)
            .and_then(Option::as_ref)
            .and_then(|name| self.sprites.get(name))
    }

    pub fn draw_object(&self, index: usize, object: &Object, view: Rect, scale: f32) {
        let Some(animation) = self.animation(index) else {
            return;
        };

        animation.draw(
            object.frame.into(),
            object.position - view.point(),
            scale,
            false,
            WHITE,
        );
    }
}

fn biomes() -> [Biome; 5] {
    [
        Biome::Grass,
        Biome::Graveyard,
        Biome::Desert,
        Biome::Snow,
        Biome::Volcano,
    ]
}

/// The game's names for the ground, cliff and detail tilesets of a biome.
const fn tileset_names(biome: Biome) -> [&'static str; 3] {
    match biome {
        Biome::Grass => [
            "tilesGrasslands",
            "tilesGrasslands2",
            "tilesDetailsGrassland",
        ],
        Biome::Graveyard => ["tilesGraveyard", "tilesGraveyard2", "tilesDetailsGraveyard"],
        Biome::Desert => ["tilesDesert", "tilesDesert2", "tilesDetailsDesert"],
        Biome::Snow => ["tilesSnow", "tilesSnow2", "tilesDetailsSnow"],
        Biome::Volcano => ["tilesVolcano", "tilesVolcano2", "tilesDetailsVolcano"],
    }
}

fn load_tilesets(assets: &mut Assets, biome: Biome) -> Result<Tilesets> {
    let mut load =
        |name| -> Result<Vec<Texture2D>> { Ok(assets.tiles(name)?.iter().map(texture).collect()) };
    let [ground, cliff, detail] = tileset_names(biome);

    Ok(Tilesets {
        ground: load(ground)?,
        cliff: load(cliff)?,
        detail: load(detail)?,
    })
}

/// The tiles touching a stretch of world pixels.
fn tile_range(start: f32, length: f32) -> std::ops::Range<usize> {
    let first = (start / TILE).floor().max(0.0) as usize;
    let end = ((start + length) / TILE).ceil().max(0.0) as usize;

    first.min(MAP_TILES)..end.min(MAP_TILES)
}

/// Draws a tile with its corner at `at`, in view pixels. Unknown indices are skipped.
fn draw_tile(tiles: &[Texture2D], index: u8, at: Vec2, scale: f32) {
    let Some(tile) = tiles.get(usize::from(index)) else {
        return;
    };
    let corner = (at * scale).round();

    draw_texture_ex(
        tile,
        corner.x,
        corner.y,
        WHITE,
        DrawTextureParams {
            dest_size: Some(tile.size() * scale),
            ..Default::default()
        },
    );
}
