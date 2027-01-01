//! Read-only access to a GameMaker `data.win`. Nothing is written back.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub use image::RgbaImage;
pub use sound::SoundAsset;

mod credits;
mod sound;

use anyhow::{Context, Result, ensure};
use image::imageops;
use libgm::prelude::*;
use libgm::wad::elem::room::layer::Data;
use libgm::wad::elem::sprite::{SepMaskType, Sprite};
use libgm::wad::elem::texture_page_item::TexturePageItem;

/// Identifies a `data.win`, so that players can tell whether theirs are the same.
pub fn fingerprint(path: &Path) -> Result<[u8; 32]> {
    let mut hasher = blake3::Hasher::new();

    std::fs::File::open(path)
        .and_then(|file| hasher.update_reader(file).map(drop))
        .with_context(|| format!("reading {}", path.display()))?;

    Ok(*hasher.finalize().as_bytes())
}

/// What `data.win` says about an object.
pub struct ObjectInfo<'a> {
    pub sprite: Option<&'a str>,
    /// The sprite used for collisions, where it is not the shown one.
    pub mask: Option<&'a str>,
    /// Nearest first.
    pub ancestors: Vec<&'a str>,
    /// Invisible objects are markers and triggers.
    pub visible: bool,
}

/// The original's program, which some of its words are part of.
const PROGRAM: &str = "Forager.exe";
/// The sprite names an item's icon may have, best first, ignoring case. `Item` marks
/// the icon where the plain name is something else; seeds and floors are named the
/// other way round.
/// Gear whose picture is not named after it.
const GEAR_SPRITES: [(&str, &str); 33] = [
    ("basicpickaxe", "sprPickaxe"),
    ("slimepickaxe", "sprPickaxe2"),
    ("skullpickaxe", "sprPickaxe3"),
    ("crystalpickaxe", "sprPickaxe5"),
    ("demonpickaxe", "sprPickaxe6"),
    ("basicshovel", "sprShovel"),
    ("watershovel", "sprShovel2"),
    ("nomad'sshovel", "sprShovel3"),
    ("royalshovel", "sprShovel4"),
    ("roboticshovel", "sprShovel5"),
    ("goldensword", "sprSword2"),
    ("skullsword", "sprSword1"),
    ("crystalsword", "sprSword4"),
    ("demonsword", "sprSword5"),
    ("skullbow", "sprBow2"),
    ("crystalbow", "sprBow3"),
    ("demonbow", "sprBow4"),
    ("slimeamulet", "sprAmulet2"),
    ("skullamulet", "sprAmulet3"),
    ("crystalamulet", "sprAmulet4"),
    ("demonamulet", "sprAmulet5"),
    ("crystalgloves", "sprGloves3"),
    ("crystalboots", "sprBoots3"),
    ("basicbackpack", "sprBackpack1"),
    ("smallbackpack", "sprBackpack2"),
    ("mediumbackpack", "sprBackpack3"),
    ("bigbackpack", "sprBackpack4"),
    ("hugebackpack", "sprBackpack5"),
    ("tycoonbackpack", "sprBackpack6"),
    ("basicwallet", "sprWallet1"),
    ("goldenwallet", "sprWallet3"),
    ("crystalwallet", "sprWallet5"),
    ("demonwallet", "sprWallet6"),
];

fn icon_names(item: &str) -> Vec<String> {
    let name = item.rsplit('.').next().unwrap_or(item);

    if let Some(&(_, sprite)) = GEAR_SPRITES.iter().find(|&&(gear, _)| gear == name) {
        return vec![sprite.to_owned()];
    }

    let mut names = vec![format!("spr{name}Item"), format!("spr{name}")];

    if let Some(plant) = name
        .strip_suffix("seeds")
        .or_else(|| name.strip_suffix("sapling"))
    {
        names.push(format!("sprSeed{plant}"));
    }

    if let Some(material) = name.strip_suffix("floor") {
        names.push(format!("sprFloor{material}Item"));
    }

    names
}

/// A room of the game, as its editor laid it out.
pub struct RoomData {
    pub width: u32,
    pub height: u32,
    /// Farthest first.
    pub layers: Vec<TileData>,
    pub instances: Vec<Placement>,
    /// Sprites placed for looks alone.
    pub decor: Vec<Decoration>,
}

pub struct Decoration {
    pub sprite: String,
    pub position: (f32, f32),
}

pub struct TileData {
    pub tileset: String,
    pub columns: u32,
    /// Row by row; 0 is empty.
    pub tiles: Vec<u32>,
}

pub struct Placement {
    pub object: String,
    /// The number the room's editor gave it.
    pub instance: u32,
    pub position: (f32, f32),
    pub scale: (f32, f32),
    /// Degrees counterclockwise.
    pub rotation: f32,
}

/// A bitmap font as one picture with the place of each character in it.
pub struct FontSheet {
    pub image: RgbaImage,
    pub glyphs: BTreeMap<char, SheetGlyph>,
    /// The tallest glyph, which is what a line takes.
    pub height: u16,
}

#[derive(Clone, Copy, Debug)]
pub struct SheetGlyph {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
    /// How far the next character starts from this one.
    pub advance: i16,
    /// How far right of the pen the image is drawn.
    pub offset: i16,
}

/// One character of a bitmap font.
pub struct Glyph {
    pub image: RgbaImage,
    /// How far the next character starts from this one.
    pub advance: i32,
    /// How far right of the pen the image is drawn.
    pub offset: i32,
}

pub struct Assets {
    data: GMData,
    /// Where `data.win` lies, with the other files of the game.
    folder: PathBuf,
    /// Decoded atlas pages, keyed by page index. Pages are large, so decode each once.
    pages: HashMap<i32, RgbaImage>,
}

impl Assets {
    pub fn load(path: &Path) -> Result<Self> {
        // libgm's own `load_file` locks the file exclusively, which fails a second
        // game or server on this machine that loads it at the same time.
        let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        let data =
            libgm::wad::load_bytes(bytes).with_context(|| format!("loading {}", path.display()))?;

        Ok(Self {
            data,
            folder: path.parent().map(Path::to_path_buf).unwrap_or_default(),
            pages: HashMap::new(),
        })
    }

    /// The text of a file that comes with `data.win`, by its path from there.
    pub fn companion(&self, name: &str) -> Result<String> {
        let path = self.folder.join(name);

        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))
    }

    /// The supporters the original's credits name, out of the program beside
    /// `data.win`; `None` without it.
    pub fn supporters(&self) -> Option<Vec<String>> {
        let program = std::fs::read(self.folder.join(PROGRAM)).ok()?;

        credits::supporters(&program)
    }

    /// What the original warns of before the first level of the Void, which only
    /// its program holds; `None` without it.
    pub fn void_warning(&self) -> Option<String> {
        self.program_text(44, 0xcdb8_98cc_95d1_4bef)
    }

    /// The label of the box that locks the hotbar, which only the program holds.
    pub fn toolbar_lock_label(&self) -> Option<String> {
        self.program_text(12, 0x6ff5_cdb6_a240_3bc5)
    }

    /// What the original's credits show besides its supporters: the captions and
    /// links of the faces, the jobs with their holders, the thanks and the names of
    /// the community, in the order of the program; and the headings between them.
    pub fn credit_texts(&self) -> Option<(Vec<String>, Vec<String>)> {
        const NAMES: (usize, u64, usize) = (17, 0x09a5_e216_13fe_307f, 125);
        const HEADINGS: (usize, u64, usize) = (10, 0x1528_ca48_e5ae_ad2b, 12);

        let program = std::fs::read(self.folder.join(PROGRAM)).ok()?;
        let run = |(length, hash, count)| credits::run_of(&program, length, hash, count);

        Some((run(NAMES)?, run(HEADINGS)?))
    }

    /// The words under the pictures of the extras' story, which only the program
    /// holds.
    pub fn story_captions(&self) -> Option<Vec<String>> {
        let program = std::fs::read(self.folder.join(PROGRAM)).ok()?;

        credits::run_of(&program, 142, 0x9ca5_f3e6_e4ad_b62f, 20)
    }

    /// The 108 names of droid skins in their order, which the program holds among
    /// its literals; `None` without it. Four of them it shares with other lists,
    /// so they do not lie among the rest.
    pub fn droid_names(&self) -> Option<Vec<String>> {
        const RUN: (usize, u64, usize) = (5, 0x8563_2f27_4106_b5fa, 104);
        const SHARED: [(usize, usize, u64); 4] = [
            (79, 13, 0x7016_9d8b_c47f_d99b),
            (95, 5, 0xaaa0_ccf2_6d59_dd14),
            (100, 3, 0xe70b_bc19_0530_da6f),
            (106, 6, 0x4e42_8c31_5c3b_1410),
        ];

        let program = std::fs::read(self.folder.join(PROGRAM)).ok()?;
        let mut names = credits::run_of(&program, RUN.0, RUN.1, RUN.2)?;

        for (place, length, hash) in SHARED {
            names.insert(place, credits::text_of(&program, length, hash)?);
        }

        Some(names)
    }

    /// What the HopFrog logo says beside the frog, which only the program holds.
    pub fn logo_greeting(&self) -> Option<String> {
        self.program_text(68, 0x2d33_9644_f963_9fd2)
    }

    /// The literal of the program with this length and FNV-1a hash.
    fn program_text(&self, length: usize, hash: u64) -> Option<String> {
        let program = std::fs::read(self.folder.join(PROGRAM)).ok()?;

        credits::text_of(&program, length, hash)
    }

    /// Every sound of the game in the order of its number, with the recording it
    /// holds.
    pub fn sounds(&self) -> Result<Vec<SoundAsset>> {
        sound::read(&self.data, &self.folder)
    }

    /// The name of the sprite with this number.
    pub fn sprite_at(&self, number: usize) -> Option<&str> {
        let sprite = self.data.sprites.elems.get(number)?.as_ref()?;

        self.data
            .strings
            .by_ref(sprite.name)
            .ok()
            .map(String::as_str)
    }

    pub fn sprite_names(&self) -> impl Iterator<Item = (&str, &Sprite)> {
        self.data.sprites.elements().filter_map(|sprite| {
            let name = self.data.strings.by_ref(sprite.name).ok()?;

            Some((name.as_str(), sprite))
        })
    }

    pub fn object(&self, name: &str) -> Option<ObjectInfo<'_>> {
        let object = self
            .data
            .game_objects
            .by_name(name, &self.data.strings)
            .ok()?;
        let mut ancestors = Vec::new();
        let mut parent = object.parent;

        while let Ok(found) = self.data.game_objects.by_ref(parent) {
            // A cycle would never end.
            if ancestors.len() >= self.data.game_objects.len() {
                break;
            }

            ancestors.push(self.data.strings.by_ref(found.name).ok()?.as_str());
            parent = found.parent;
        }

        Some(ObjectInfo {
            sprite: self.sprite_name(object.sprite),
            mask: self.sprite_name(object.texture_mask),
            ancestors,
            visible: object.visible,
        })
    }

    /// How many pictures a sprite has.
    pub fn frame_count(&self, sprite: &str) -> Option<usize> {
        let sprite = self.data.sprites.by_name(sprite, &self.data.strings).ok()?;

        Some(sprite.textures.len())
    }

    /// The corners of a sprite's collision box, relative to its origin.
    pub fn collision_box(&self, sprite: &str) -> Option<([f32; 2], [f32; 2])> {
        let sprite = self.data.sprites.by_name(sprite, &self.data.strings).ok()?;
        let (x, y) = (sprite.origin_x, sprite.origin_y);
        // The margins name the outermost pixels, which the box includes.
        let min = [sprite.margin_left - x, sprite.margin_top - y];
        let max = [sprite.margin_right + 1 - x, sprite.margin_bottom + 1 - y];

        Some((min.map(|v| v as f32), max.map(|v| v as f32)))
    }

    /// For a sprite that collides pixel by pixel, which pixels of its box do, as
    /// width, height and rows for each of its masks; `None` for the others.
    pub fn precise_masks(&self, sprite: &str) -> Option<Vec<(usize, usize, Vec<bool>)>> {
        let sprite = self.data.sprites.by_name(sprite, &self.data.strings).ok()?;

        if sprite.sep_masks != SepMaskType::Precise {
            return None;
        }

        let left = usize::try_from(sprite.margin_left).ok()?;
        let top = usize::try_from(sprite.margin_top).ok()?;
        let width = usize::try_from(sprite.margin_right - sprite.margin_left + 1).ok()?;
        let height = usize::try_from(sprite.margin_bottom - sprite.margin_top + 1).ok()?;

        sprite
            .collision_masks
            .iter()
            .map(|mask| {
                let stride = (mask.width as usize).div_ceil(8);
                let pixels = (top..top + height)
                    .flat_map(|y| (left..left + width).map(move |x| (x, y)))
                    .map(|(x, y)| {
                        let byte = mask.data.0.get(y * stride + x / 8)?;

                        Some(byte & (0x80 >> (x % 8)) != 0)
                    })
                    .collect::<Option<Vec<_>>>()?;

                Some((width, height, pixels))
            })
            .collect()
    }

    /// The middle of a sprite's picture, relative to its origin.
    pub fn centre(&self, sprite: &str) -> Option<[f32; 2]> {
        let sprite = self.data.sprites.by_name(sprite, &self.data.strings).ok()?;

        Some([
            sprite.width as f32 * 0.5 - sprite.origin_x as f32,
            sprite.height as f32 * 0.5 - sprite.origin_y as f32,
        ])
    }

    /// The icon of an item such as `Forager.ironore`.
    pub fn item_sprite(&self, item: &str) -> Option<&str> {
        icon_names(item).iter().find_map(|wanted| {
            self.sprite_names()
                .map(|(name, _)| name)
                .find(|name| name.eq_ignore_ascii_case(wanted))
        })
    }

    fn sprite_name(&self, sprite: GMRef<Sprite>) -> Option<&str> {
        let sprite = self.data.sprites.by_ref(sprite).ok()?;

        self.data
            .strings
            .by_ref(sprite.name)
            .ok()
            .map(String::as_str)
    }

    pub fn room(&self, name: &str) -> Result<RoomData> {
        /// The bits of a tile that say which one it is; the rest flip it.
        const INDEX_BITS: u32 = 0x7FFFF;

        let text = |name| self.data.strings.by_ref(name).map(String::as_str);
        let room = self
            .data
            .rooms
            .elems
            .iter()
            .flatten()
            .find(|room| text(room.name).is_ok_and(|found| found == name))
            .with_context(|| format!("no room {name}"))?;
        let placed: HashMap<String, _> = room
            .game_objects
            .iter()
            .map(|object| (format!("{:?}", object.instance_id), object))
            .collect();
        let mut layers = Vec::new();
        let mut instances = Vec::new();
        let mut decor = Vec::new();
        let mut ordered: Vec<_> = room.layers.iter().collect();

        ordered.sort_by_key(|layer| std::cmp::Reverse(layer.depth));

        for layer in ordered {
            match &layer.data {
                Data::Tiles(tiles) => {
                    let set = self.data.tilesets.by_ref(tiles.tileset)?;

                    layers.push(TileData {
                        tileset: text(set.name)?.to_owned(),
                        columns: tiles.width,
                        tiles: tiles.tile_data.iter().map(|&t| t & INDEX_BITS).collect(),
                    });
                }
                Data::Instances(list) => {
                    for id in &list.instances {
                        // The list holds plain numbers, the placements a wrapped id.
                        let key = format!("InstanceID({id})");
                        let Some(object) = placed.get(&key) else {
                            continue;
                        };
                        let definition = self.data.game_objects.by_ref(object.object_definition)?;

                        instances.push(Placement {
                            object: text(definition.name)?.to_owned(),
                            instance: *id,
                            position: (object.x as f32, object.y as f32),
                            scale: (object.scale_x, object.scale_y),
                            rotation: object.rotation,
                        });
                    }
                }
                Data::Assets(assets) => {
                    for placed in &assets.sprites {
                        if let Some(sprite) = self.sprite_name(placed.sprite) {
                            decor.push(Decoration {
                                sprite: sprite.to_owned(),
                                position: (placed.x as f32, placed.y as f32),
                            });
                        }
                    }
                }
                _ => {}
            }
        }

        Ok(RoomData {
            decor,
            width: room.width,
            height: room.height,
            layers,
            instances,
        })
    }

    /// The characters of one of the game's bitmap fonts.
    pub fn font(&mut self, name: &str) -> Result<BTreeMap<char, Glyph>> {
        let font = self.data.fonts.by_name(name, &self.data.strings)?;
        let atlas = crop(&self.data, &mut self.pages, font.texture)?;

        Ok(font
            .glyphs
            .iter()
            .filter_map(|glyph| {
                let image = imageops::crop_imm(
                    &atlas,
                    glyph.x.into(),
                    glyph.y.into(),
                    glyph.width.into(),
                    glyph.height.into(),
                )
                .to_image();

                Some((
                    glyph.character?,
                    Glyph {
                        image,
                        advance: glyph.shift_modifier.into(),
                        offset: glyph.offset.into(),
                    },
                ))
            })
            .collect())
    }

    /// As [`Self::font`], for fonts of too many characters to cut apart.
    pub fn font_sheet(&mut self, name: &str) -> Result<FontSheet> {
        let font = self.data.fonts.by_name(name, &self.data.strings)?;
        let image = crop(&self.data, &mut self.pages, font.texture)?;
        let glyphs: BTreeMap<char, SheetGlyph> = font
            .glyphs
            .iter()
            .filter_map(|glyph| {
                let place = SheetGlyph {
                    x: glyph.x,
                    y: glyph.y,
                    width: glyph.width,
                    height: glyph.height,
                    advance: glyph.shift_modifier,
                    offset: glyph.offset,
                };

                Some((glyph.character?, place))
            })
            .collect();
        let height = glyphs.values().map(|glyph| glyph.height).max().unwrap_or(0);

        Ok(FontSheet {
            image,
            glyphs,
            height,
        })
    }

    /// The tiles of a tileset in index order. Tile 0 is the empty one.
    pub fn tiles(&mut self, name: &str) -> Result<Vec<RgbaImage>> {
        let tileset = self.data.tilesets.by_name(name, &self.data.strings)?;
        let layout = tileset
            .gms2_data
            .as_ref()
            .with_context(|| format!("tileset {name} has no tile layout"))?;
        let (width, height) = (layout.tile_width, layout.tile_height);
        // Each tile is surrounded by a border, so that filtering cannot bleed.
        let (border_x, border_y) = (layout.output_border_x, layout.output_border_y);
        let columns = layout.tile_columns;
        let count = u32::try_from(layout.tile_ids.len())?;
        let atlas = crop(&self.data, &mut self.pages, tileset.texture)?;

        ensure!(columns > 0, "tileset {name} has no columns");

        Ok((0..count)
            .map(|index| {
                imageops::crop_imm(
                    &atlas,
                    index % columns * (width + 2 * border_x) + border_x,
                    index / columns * (height + 2 * border_y) + border_y,
                    width,
                    height,
                )
                .to_image()
            })
            .collect())
    }

    /// Every frame of a sprite, each on a canvas of the sprite's full size so
    /// that the origin is the same for all frames.
    pub fn frames(&mut self, name: &str) -> Result<(Vec<RgbaImage>, (i32, i32))> {
        let sprite = self.data.sprites.by_name(name, &self.data.strings)?;
        let origin = (sprite.origin_x, sprite.origin_y);
        let textures = sprite.textures.clone();
        let frames = textures
            .into_iter()
            .map(|texture| self.canvas(texture))
            .collect::<Result<_>>()?;

        Ok((frames, origin))
    }

    /// One picture of a sprite, which is held at its last past its end. For those
    /// too long to hold whole.
    pub fn frame(&mut self, name: &str, number: usize) -> Result<RgbaImage> {
        let sprite = self.data.sprites.by_name(name, &self.data.strings)?;
        let texture = sprite
            .textures
            .get(number)
            .or_else(|| sprite.textures.last())
            .copied()
            .with_context(|| format!("sprite {name} has no frames"))?;

        self.canvas(texture)
    }

    /// One of the engine's particle shapes, such as `pt_shape_smoke`, which the
    /// data file embeds under the path it was built from.
    pub fn particle_shape(&mut self, shape: &str) -> Result<RgbaImage> {
        let file = format!("{shape}.png");
        let texture = self
            .data
            .embedded_images
            .elems
            .iter()
            .find(|image| {
                self.data
                    .strings
                    .by_ref(image.name)
                    .is_ok_and(|name| name.ends_with(&file))
            })
            .map(|image| image.texture_entry)
            .with_context(|| format!("no particle shape {shape}"))?;

        self.canvas(texture)
    }

    /// A texture in the size its sprite has.
    fn canvas(&mut self, texture: GMRef<TexturePageItem>) -> Result<RgbaImage> {
        let region = crop(&self.data, &mut self.pages, texture)?;
        let item = self.data.texture_page_items.by_ref(texture)?;
        let mut canvas = RgbaImage::new(item.bounding_width.into(), item.bounding_height.into());

        imageops::replace(
            &mut canvas,
            &region,
            item.target_x.into(),
            item.target_y.into(),
        );

        Ok(canvas)
    }
}

/// The part of an atlas page that a texture item names.
fn crop(
    data: &GMData,
    pages: &mut HashMap<i32, RgbaImage>,
    texture: GMRef<TexturePageItem>,
) -> Result<RgbaImage> {
    let item = data.texture_page_items.by_ref(texture)?;
    let page_ref = item.texture_page;
    let page_index = page_ref.index().context("texture item without a page")? as i32;

    if let Entry::Vacant(slot) = pages.entry(page_index) {
        let image = data
            .texture_pages
            .by_ref(page_ref)?
            .image
            .as_ref()
            .with_context(|| format!("page {page_index} has no embedded image"))?
            .to_dynamic_image()?
            .to_rgba8();

        slot.insert(image);
    }

    Ok(imageops::crop_imm(
        &pages[&page_index],
        item.source_x.into(),
        item.source_y.into(),
        item.source_width.into(),
        item.source_height.into(),
    )
    .to_image())
}

#[cfg(test)]
mod tests;
