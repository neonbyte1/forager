//! Read-only access to a GameMaker `data.win`. Nothing is written back.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::path::Path;

pub use image::RgbaImage;

use anyhow::{Context, Result, ensure};
use image::imageops;
use libgm::prelude::*;
use libgm::wad::elem::sprite::Sprite;
use libgm::wad::elem::texture_page_item::TexturePageItem;

/// Identifies a `data.win`, so that players can tell whether theirs are the same.
pub fn fingerprint(path: &Path) -> Result<[u8; 32]> {
    let mut hasher = blake3::Hasher::new();

    std::fs::File::open(path)
        .and_then(|file| hasher.update_reader(file).map(drop))
        .with_context(|| format!("reading {}", path.display()))?;

    Ok(*hasher.finalize().as_bytes())
}

pub struct Assets {
    data: GMData,
    /// Decoded atlas pages, keyed by page index. Pages are large, so decode each once.
    pages: HashMap<i32, RgbaImage>,
}

impl Assets {
    pub fn load(path: &Path) -> Result<Self> {
        let data =
            libgm::wad::load_file(path).with_context(|| format!("loading {}", path.display()))?;

        Ok(Self {
            data,
            pages: HashMap::new(),
        })
    }

    pub fn sprite_names(&self) -> impl Iterator<Item = (&str, &Sprite)> {
        self.data.sprites.elements().filter_map(|sprite| {
            let name = self.data.strings.by_ref(sprite.name).ok()?;

            Some((name.as_str(), sprite))
        })
    }

    /// The sprite an object shows unless an instance says otherwise.
    pub fn object_sprite(&self, object: &str) -> Option<&str> {
        let object = self
            .data
            .game_objects
            .by_name(object, &self.data.strings)
            .ok()?;
        let sprite = self.data.sprites.by_ref(object.sprite).ok()?;

        self.data
            .strings
            .by_ref(sprite.name)
            .ok()
            .map(String::as_str)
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
        let mut frames = Vec::with_capacity(sprite.textures.len());

        for &texture in &sprite.textures {
            let region = crop(&self.data, &mut self.pages, texture)?;
            let item = self.data.texture_page_items.by_ref(texture)?;
            let mut canvas =
                RgbaImage::new(item.bounding_width.into(), item.bounding_height.into());

            imageops::replace(
                &mut canvas,
                &region,
                item.target_x.into(),
                item.target_y.into(),
            );
            frames.push(canvas);
        }

        Ok((frames, origin))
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
