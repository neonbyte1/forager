//! Read-only access to a GameMaker `data.win`. Nothing is written back.

use std::{collections::HashMap, path::Path};

use anyhow::{Context, Result};
use image::{RgbaImage, imageops};
use libgm::prelude::*;
use libgm::wad::elem::sprite::Sprite;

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

    /// Every frame of a sprite, each on a canvas of the sprite's full size so
    /// that the origin is the same for all frames.
    pub fn frames(&mut self, name: &str) -> Result<(Vec<RgbaImage>, (i32, i32))> {
        let sprite = self.data.sprites.by_name(name, &self.data.strings)?;
        let origin = (sprite.origin_x, sprite.origin_y);
        let mut frames = Vec::with_capacity(sprite.textures.len());

        for &texture in &sprite.textures {
            let item = self.data.texture_page_items.by_ref(texture)?;
            let page_ref = item.texture_page;
            let page_index = page_ref.index().context("texture item without a page")? as i32;

            if !self.pages.contains_key(&page_index) {
                let image = self
                    .data
                    .texture_pages
                    .by_ref(page_ref)?
                    .image
                    .as_ref()
                    .with_context(|| format!("page {page_index} has no embedded image"))?
                    .to_dynamic_image()?
                    .to_rgba8();

                self.pages.insert(page_index, image);
            }

            let region = imageops::crop_imm(
                &self.pages[&page_index],
                item.source_x.into(),
                item.source_y.into(),
                item.source_width.into(),
                item.source_height.into(),
            );
            let mut canvas =
                RgbaImage::new(item.bounding_width.into(), item.bounding_height.into());

            imageops::replace(
                &mut canvas,
                &*region,
                item.target_x.into(),
                item.target_y.into(),
            );
            frames.push(canvas);
        }

        Ok((frames, origin))
    }
}

#[cfg(test)]
mod tests;
