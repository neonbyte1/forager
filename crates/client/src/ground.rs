//! The overworld's ground as Forager 4.1.9 layers it: cliffs one tile below the
//! edges of land, the ground and its decoration, floors, dug dirt and the water
//! line at the foot of the cliffs.

use anyhow::Result;
use forager_assets::Assets;
use forager_sim::{Biome, FLOOR_KINDS, IVec2, LAND_TILES, MAP_TILES, Map, RAILROAD, TILE};
use macroquad::prelude::*;

use crate::sprite::{Animation, texture};

/// The sky the floor of the Void floats in, and the floor's tilesets.
const STARS_SPRITE: &str = "sprStarryBackground";
const VOID_TILES: [&str; 3] = ["tilesVoid", "tilesVoid2", "tilesDetailsVoid"];
const BRIDGE_SPRITE: &str = "sprBridge";
const WATER_SPRITE: &str = "sprWaterTile";
/// Without and with water.
const DIRT_SPRITES: [&str; 2] = ["sprDirt", "sprDirtIrrigated"];
/// The colour of the room behind everything.
pub const SEA: Color = Color::from_rgba(56, 152, 255, 255);
/// The ground shapes that have nothing below them and so show a cliff.
const CLIFF_SHAPES: [u8; 13] = [1, 3, 4, 7, 8, 11, 15, 25, 26, 27, 44, 46, 47];
/// The biomes from the bottom of the drawing to the top: the room's layer holds
/// their tilemaps in this order.
const DRAWN: [Biome; 5] = [
    Biome::Snow,
    Biome::Graveyard,
    Biome::Desert,
    Biome::Grass,
    Biome::Volcano,
];
/// By the number a save gives the floor's list.
const FLOOR_TILES: [&str; FLOOR_KINDS as usize] = [
    "tilesRoad",
    "tilesRailroad",
    "tilesFloorBrick",
    "tilesFloorCosmic",
    "tilesFloorElectronic",
    "tilesFloorGlass",
    "tilesFloorIron",
    "tilesFloorPlastic",
    "tilesFloorRoyal",
    "tilesFloorSlime",
    "tilesFloorSteel",
    "tilesFloorStone",
    "tilesFloorVoid",
];
/// How far the water sprite's origin is below its top, and how far the water
/// shader moves it: 0.175 of its 16 pixels, once a second, along a wave this long.
const WATER_ORIGIN: f32 = 1.0;
const WATER_SWING: f32 = 0.175 * TILE;
const WATER_PERIOD: f64 = 1.0;
const WATER_WAVELENGTH: f32 = 1200.0;

struct Tilesets {
    ground: Vec<Texture2D>,
    cliff: Vec<Texture2D>,
    detail: Vec<Texture2D>,
}

pub struct Ground {
    /// In the order of [`DRAWN`].
    biomes: Vec<Tilesets>,
    floors: Vec<Vec<Texture2D>>,
    void: Tilesets,
    stars: Texture2D,
    water: Texture2D,
    bridge: Animation,
    dirt: Vec<Animation>,
}

impl Ground {
    pub fn load(assets: &mut Assets) -> Result<Self> {
        let mut load = |name: &str| -> Result<Vec<Texture2D>> {
            Ok(assets.tiles(name)?.iter().map(texture).collect())
        };
        let biomes = DRAWN
            .iter()
            .map(|&biome| {
                let [ground, cliff, detail] = tileset_names(biome);

                Ok(Tilesets {
                    ground: load(ground)?,
                    cliff: load(cliff)?,
                    detail: load(detail)?,
                })
            })
            .collect::<Result<_>>()?;
        let floors = FLOOR_TILES
            .iter()
            .map(|name| load(name))
            .collect::<Result<_>>()?;
        let [ground, cliff, detail] = VOID_TILES.map(|name| {
            assets
                .tiles(name)
                .map(|tiles| tiles.iter().map(texture).collect())
        });
        let void = Tilesets {
            ground: ground?,
            cliff: cliff?,
            detail: detail?,
        };
        let (stars, _) = assets.frames(STARS_SPRITE)?;
        let stars = texture(stars.first().ok_or_else(|| anyhow::anyhow!("no sky"))?);
        let (water, _) = assets.frames(WATER_SPRITE)?;
        let water = texture(water.first().ok_or_else(|| anyhow::anyhow!("no water"))?);

        Ok(Self {
            biomes,
            floors,
            void,
            stars,
            water,
            bridge: Animation::load(assets, BRIDGE_SPRITE)?,
            dirt: DIRT_SPRITES
                .iter()
                .map(|sprite| Animation::load(assets, sprite))
                .collect::<Result<_>>()?,
        })
    }

    /// Everything that lies below players and objects. `view` is in world pixels.
    pub fn draw(&self, map: &Map, view: Rect, scale: f32, now: f64) {
        clear_background(SEA);

        let columns = tile_range(view.x, view.w);
        let rows = tile_range(view.y, view.h);
        let at = |column: i32, row: i32| vec2(column as f32, row as f32) * TILE - view.point();

        if map.is_void() {
            self.draw_stars(scale);
            draw_layers(&self.void, map, &columns, &rows, view, scale, |_, _| true);
        } else {
            for (biome, set) in DRAWN.iter().zip(&self.biomes) {
                let own = |column, row| biome_of(column, row) == Some(*biome);

                draw_layers(set, map, &columns, &rows, view, scale, own);
            }
        }

        for (cell, kind) in map.floors() {
            if columns.contains(&cell.x)
                && rows.contains(&cell.y)
                && let Some(tiles) = self.floors.get(usize::from(kind))
            {
                draw_tile(
                    tiles,
                    floor_tile(map, cell, kind),
                    at(cell.x, cell.y),
                    scale,
                );
            }
        }

        for (cell, dirt) in map.dirt() {
            if let Some(animation) = self.dirt.get(usize::from(dirt.irrigated)) {
                // The dirt sprite's origin is its centre.
                let centre = (cell.as_vec2() + 0.5) * TILE;

                animation.draw(
                    dirt.frame.into(),
                    centre - view.point(),
                    scale,
                    false,
                    WHITE,
                );
            }
        }

        // Nothing but the sky lies around the floor of the Void.
        let columns = if map.is_void() { 0..0 } else { columns };

        let mut water = Mesh {
            vertices: Vec::new(),
            indices: Vec::new(),
            texture: Some(self.water.weak_clone()),
        };

        for column in columns.clone() {
            for row in rows.clone() {
                let wet = tile(map, column, row).is_some_and(|tile| tile.0 == 0);
                let cliff =
                    tile(map, column, row - 1).is_some_and(|above| CLIFF_SHAPES.contains(&above.0));

                if wet && cliff {
                    water_quad(
                        &mut water,
                        at(column, row),
                        column as f32 * TILE,
                        scale,
                        now,
                    );
                }
            }
        }

        draw_mesh(&water);

        for cell in map.bridges() {
            // The bridge sprite's origin is its centre.
            let centre = (cell.as_vec2() + 0.5) * TILE;

            self.bridge
                .draw(0, centre - view.point(), scale, false, WHITE);
        }
    }

    /// The sky stays where it is as the view moves.
    fn draw_stars(&self, scale: f32) {
        let size = self.stars.size() * scale;

        for across in 0..(screen_width() / size.x).ceil() as i32 {
            for down in 0..(screen_height() / size.y).ceil() as i32 {
                draw_texture_ex(
                    &self.stars,
                    across as f32 * size.x,
                    down as f32 * size.y,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(size),
                        ..Default::default()
                    },
                );
            }
        }
    }
}

/// How far the water is moved down at a place, which `shdWater` does per vertex.
fn water_shift(world_x: f32, now: f64) -> f32 {
    let wave = (std::f64::consts::TAU
        * (now / WATER_PERIOD + f64::from(world_x / WATER_WAVELENGTH)))
    .sin() as f32;

    WATER_SWING * 0.5 * (1.0 + wave)
}

/// Adds the water line of one tile, whose picture the original's shader scrolls
/// down by a different amount at each of its sides.
fn water_quad(mesh: &mut Mesh, at: Vec2, world_x: f32, scale: f32, now: f64) {
    let Ok(first) = u16::try_from(mesh.vertices.len()) else {
        return;
    };
    let top = at.y - WATER_ORIGIN;
    let sides = [
        (0.0, water_shift(world_x, now)),
        (TILE, water_shift(world_x + TILE, now)),
    ];
    let vertex = |across: f32, y: f32, v: f32| {
        let x = ((at.x + across) * scale).round();

        Vertex::new(x, (y * scale).round(), 0.0, across / TILE, v, WHITE)
    };
    let [(left, low_left), (right, low_right)] = sides;

    mesh.vertices.extend([
        vertex(left, top + low_left, 0.0),
        vertex(right, top + low_right, 0.0),
        vertex(right, top + TILE, (TILE - low_right) / TILE),
        vertex(left, top + TILE, (TILE - low_left) / TILE),
    ]);
    mesh.indices.extend(
        [0, 1, 2, 0, 2, 3]
            .iter()
            .filter_map(|&corner| first.checked_add(corner)),
    );
}

/// The cliffs, ground and details of the tiles `own` says are of this set, each
/// layer under the next.
fn draw_layers(
    set: &Tilesets,
    map: &Map,
    columns: &std::ops::Range<i32>,
    rows: &std::ops::Range<i32>,
    view: Rect,
    scale: f32,
    own: impl Fn(i32, i32) -> bool,
) {
    for layer in 0..3 {
        for column in columns.clone() {
            for row in rows.clone() {
                // A cliff hangs below the tile it belongs to.
                let from = if layer == 0 { row - 1 } else { row };

                if !own(column, from) {
                    continue;
                }

                let Some((shape, detail)) = tile(map, column, from).filter(|tile| tile.0 != 0)
                else {
                    continue;
                };
                let (tiles, index) = match layer {
                    0 if CLIFF_SHAPES.contains(&shape) => (&set.cliff, shape),
                    1 => (&set.ground, shape),
                    2 if detail != 0 => (&set.detail, detail),
                    _ => continue,
                };
                let at = vec2(column as f32, row as f32) * TILE - view.point();

                draw_tile(tiles, index.into(), at, scale);
            }
        }
    }
}

/// The shape and decoration of a tile; `None` outside the map.
fn tile(map: &Map, column: i32, row: i32) -> Option<(u8, u8)> {
    let tile = map.tile(usize::try_from(column).ok()?, usize::try_from(row).ok()?)?;

    Some((tile.ground, tile.detail))
}

fn biome_of(column: i32, row: i32) -> Option<Biome> {
    let column = usize::try_from(column).ok()?;
    let row = usize::try_from(row).ok()?;

    Some(Biome::of_land(column / LAND_TILES, row / LAND_TILES))
}

/// The tile of a floor's set for what lies around it.
fn floor_tile(map: &Map, cell: IVec2, kind: u8) -> usize {
    let joins = |x: i32, y: i32| map.floor_at(cell + IVec2::new(x, y)) == Some(kind);
    let (left, right, up, down) = (joins(-1, 0), joins(1, 0), joins(0, -1), joins(0, 1));

    if kind != RAILROAD {
        return usize::from(left)
            + usize::from(right) * 2
            + usize::from(up) * 4
            + usize::from(down) * 8
            + 1;
    }

    // `AutotileRailroad`: straights across and up, then the four bends; at
    // junctions the later rule wins.
    match (left, right, up, down) {
        (false, false, up, down) => {
            if up || down {
                2
            } else {
                1
            }
        }
        (_, _, false, false) => 1,
        (false, true, true, false) => 3,
        (true, false, true, false) => 4,
        (false, true, false, true) => 5,
        (true, false, false, true) => 6,
        (left, right, up, down) => {
            let mut shape = if left || right { 1 } else { 2 };

            for (joined, bend) in [
                (down && left, 6),
                (down && right, 5),
                (up && left, 4),
                (up && right, 3),
            ] {
                if joined {
                    shape = bend;
                }
            }

            shape
        }
    }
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

/// The tiles touching a stretch of world pixels, and one more above for its cliff.
fn tile_range(start: f32, length: f32) -> std::ops::Range<i32> {
    let first = (start / TILE).floor() as i32;
    let end = ((start + length) / TILE).ceil() as i32 + 1;

    first.max(0)..end.clamp(0, MAP_TILES as i32)
}

/// Draws a tile with its corner at `at`, in view pixels. Unknown indices are skipped.
pub fn draw_tile(tiles: &[Texture2D], index: usize, at: Vec2, scale: f32) {
    let Some(tile) = tiles.get(index) else {
        return;
    };
    // Both corners are rounded, so that neighbours meet at any scale.
    let corner = (at * scale).round();
    let end = ((at + tile.size()) * scale).round();

    draw_texture_ex(
        tile,
        corner.x,
        corner.y,
        WHITE,
        DrawTextureParams {
            dest_size: Some(end - corner),
            ..Default::default()
        },
    );
}
