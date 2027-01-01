//! The sprite fonts of Forager 4.1.9, which have small letters only; the capitals
//! in them are small pictures. Languages they lack letters for have bitmap fonts of
//! their own, drawn with a dark outline.

use anyhow::{Result, ensure};
use forager_assets::{Assets, FontSheet};
use macroquad::prelude::*;

use super::{faded, unit};
use crate::sprite::texture;

const LETTERS: &str =
    "?!0123456789aáàâãæbcçdeêéèëfgğhiıíîïjklmnñoóõöôœpqrsştuúùüûvwxyz/.:,_-¨'%X()+∞CHTEPUR";
const XP_LETTERS: &str = "+0123456789XPaáàâãæbcçdeêéèëfgğhiıíîïjklmnñoóõöôœpqrsştuúùüûvwxyz!:";
/// Units from the top of one line to the next.
const LINE: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// `sprFont`.
    Plain,
    /// `sprFontLUI`, which menus use.
    Menu,
    /// `sprFontXp`.
    Experience,
    /// `fntText`, outlined.
    Outlined,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Centre,
    Right,
}

struct Letter {
    character: char,
    image: Texture2D,
    /// The opaque columns of the frame, which is what a letter takes.
    left: f32,
    width: f32,
}

struct Font {
    letters: Vec<Letter>,
    origin: Vec2,
    /// The width of the widest letter, which is what a space takes.
    space: f32,
}

/// `IsFontWestern` is no for these; they are drawn with the named font.
const LANGUAGE_FONTS: [(&str, &str); 7] = [
    ("chinese", "fntJapanese"),
    ("chinese_traditional", "fntJapanese"),
    ("german", "fntGerman"),
    ("japanese", "fntJapanese"),
    ("korean", "fntKorean"),
    ("russian", "fntRussian"),
    ("thai", "fntThai"),
];
/// `DrawTextOutline`'s colour and reach.
const OUTLINE: Color = Color::from_rgba(23, 17, 26, 255);
const OUTLINE_REACH: f32 = 1.5;
const OUTLINE_SIDES: u8 = 8;

pub struct Fonts {
    plain: Font,
    menu: Font,
    experience: Font,
    /// The font of a language the sprite fonts cannot write.
    language: Option<Bitmap>,
    /// The language last spoken, so that its font is loaded once.
    spoken: String,
    outlined: Bitmap,
}

struct Bitmap {
    sheet: Texture2D,
    glyphs: FontSheet,
}

impl Bitmap {
    fn load(assets: &mut Assets, name: &str) -> Result<Self> {
        let glyphs = assets.font_sheet(name)?;

        ensure!(!glyphs.glyphs.is_empty(), "font {name} has no characters");

        Ok(Self {
            sheet: texture(&glyphs.image),
            glyphs,
        })
    }

    fn advance(&self, character: char) -> f32 {
        self.glyphs
            .glyphs
            .get(&character)
            .map_or(0.0, |glyph| f32::from(glyph.advance))
    }

    fn draw(&self, line: &str, corner: Vec2, scale: f32, color: Color) {
        let unit = unit();
        let mut pen = corner.x;

        for character in line.chars() {
            let Some(glyph) = self.glyphs.glyphs.get(&character) else {
                continue;
            };
            let source = Rect::new(
                glyph.x.into(),
                glyph.y.into(),
                glyph.width.into(),
                glyph.height.into(),
            );
            let at = vec2(pen + f32::from(glyph.offset) * scale, corner.y) * unit;

            draw_texture_ex(
                &self.sheet,
                at.x.round(),
                at.y.round(),
                color,
                DrawTextureParams {
                    source: Some(source),
                    dest_size: Some(source.size() * scale * unit),
                    ..Default::default()
                },
            );
            pen += f32::from(glyph.advance) * scale;
        }
    }
}

impl Font {
    fn load(assets: &mut Assets, name: &str, map: &str) -> Result<Self> {
        let (frames, (x, y)) = assets.frames(name)?;
        let letters: Vec<Letter> = map
            .chars()
            .zip(&frames)
            .map(|(character, image)| {
                let opaque = |column: &u32| {
                    (0..image.height()).any(|row| image.get_pixel(*column, row).0[3] > 0)
                };
                let left = (0..image.width()).find(opaque).unwrap_or(0);
                let right = (0..image.width()).rev().find(opaque).unwrap_or(left);

                Letter {
                    character,
                    image: texture(image),
                    left: left as f32,
                    width: (right + 1 - left) as f32,
                }
            })
            .collect();

        ensure!(!letters.is_empty(), "font {name} has no characters");

        let space = letters
            .iter()
            .map(|letter| letter.width)
            .fold(0.0, f32::max);

        Ok(Self {
            letters,
            origin: vec2(x as f32, y as f32),
            space,
        })
    }

    fn letter(&self, character: char) -> Option<&Letter> {
        self.letters
            .iter()
            .find(|letter| letter.character == character)
    }

    fn advance(&self, character: char) -> f32 {
        match self.letter(character) {
            Some(letter) => letter.width,
            None if character == ' ' => self.space,
            None => 0.0,
        }
    }

    fn line_width(&self, line: &str) -> f32 {
        line.chars().map(|character| self.advance(character)).sum()
    }
}

impl Fonts {
    pub fn load(assets: &mut Assets) -> Result<Self> {
        Ok(Self {
            plain: Font::load(assets, "sprFont", LETTERS)?,
            menu: Font::load(assets, "sprFontLUI", LETTERS)?,
            experience: Font::load(assets, "sprFontXp", XP_LETTERS)?,
            language: None,
            spoken: String::new(),
            outlined: Bitmap::load(assets, "fntText")?,
        })
    }

    /// `IsFontWestern`: the sprite fonts write the language.
    pub const fn western(&self) -> bool {
        self.language.is_none()
    }

    /// `GetFont`: takes the font `language` is written with.
    pub fn speak(&mut self, assets: &mut Assets, language: &str) -> Result<()> {
        if self.spoken == language {
            return Ok(());
        }

        language.clone_into(&mut self.spoken);
        self.language = LANGUAGE_FONTS
            .iter()
            .find(|&&(spoken, _)| spoken == language)
            .map(|&(_, name)| Bitmap::load(assets, name))
            .transpose()?;

        Ok(())
    }

    /// The bitmap font `text` is drawn with, if not the face's sprite font. The
    /// experience popups keep their sprite font in every language.
    fn bitmap(&self, face: Face, text: &str) -> Option<&Bitmap> {
        if face == Face::Outlined {
            return Some(&self.outlined);
        }

        let spelled = face == Face::Experience
            && text
                .chars()
                .all(|c| c == ' ' || self.experience.letter(c).is_some());

        self.language.as_ref().filter(|_| !spelled)
    }

    const fn face(&self, face: Face) -> &Font {
        match face {
            Face::Plain => &self.plain,
            Face::Menu => &self.menu,
            // Never asked for its sprite font.
            Face::Experience | Face::Outlined => &self.experience,
        }
    }

    fn line_width(&self, face: Face, line: &str) -> f32 {
        match self.bitmap(face, line) {
            Some(bitmap) => line.chars().map(|c| bitmap.advance(c)).sum(),
            None => self.face(face).line_width(line),
        }
    }

    pub fn width(&self, face: Face, text: &str) -> f32 {
        text.lines()
            .map(|line| self.line_width(face, line))
            .fold(0.0, f32::max)
    }

    pub fn wrap(&self, face: Face, text: &str, width: f32) -> String {
        let space = match self.bitmap(face, text) {
            Some(bitmap) => bitmap.advance(' '),
            None => self.face(face).space,
        };
        let mut wrapped = String::with_capacity(text.len());

        for (number, paragraph) in text.split('\n').enumerate() {
            if number > 0 {
                wrapped.push('\n');
            }

            let mut used = 0.0;

            for word in paragraph.split(' ') {
                let length = self.line_width(face, word);

                if used > 0.0 && used + space + length > width {
                    wrapped.push('\n');
                    used = 0.0;
                } else if used > 0.0 {
                    wrapped.push(' ');
                    used += space;
                }

                wrapped.push_str(word);
                used += length;
            }
        }

        wrapped
    }

    /// `at` is the middle of the text's height; `align` says what of its width.
    /// `turn` turns a sprite font's letters about `at`, in radians clockwise.
    pub fn draw(
        &self,
        face: Face,
        text: &str,
        (at, turn): (Vec2, f32),
        scale: f32,
        align: Align,
        color: Color,
    ) {
        if let Some(bitmap) = self.bitmap(face, text) {
            self.draw_bitmap(bitmap, text, at, scale, align, color);

            return;
        }

        let font = self.face(face);
        let unit = unit();
        let lines = text.split('\n').count() as f32;

        for (number, line) in text.split('\n').enumerate() {
            let width = font.line_width(line) * scale;
            let mut pen = match align {
                Align::Left => at.x,
                Align::Centre => at.x - width * 0.5,
                Align::Right => at.x - width,
            };
            let top = at.y + (number as f32 - lines * 0.5) * LINE * scale;

            for character in line.chars() {
                if let Some(letter) = font.letter(character) {
                    let corner = (vec2(pen, top) - font.origin * scale) * unit;
                    let size = vec2(letter.width, letter.image.height());

                    draw_texture_ex(
                        &letter.image,
                        corner.x.round(),
                        corner.y.round(),
                        color,
                        DrawTextureParams {
                            source: Some(Rect::new(letter.left, 0.0, size.x, size.y)),
                            dest_size: Some(size * scale * unit),
                            rotation: turn,
                            pivot: Some(at * unit),
                            ..Default::default()
                        },
                    );
                }

                pen += font.advance(character) * scale;
            }
        }
    }

    fn draw_bitmap(
        &self,
        bitmap: &Bitmap,
        text: &str,
        at: Vec2,
        scale: f32,
        align: Align,
        color: Color,
    ) {
        let height = f32::from(bitmap.glyphs.height) * scale;
        let lines = text.split('\n').count() as f32;
        let outline = faded(OUTLINE, color.a);

        for (number, line) in text.split('\n').enumerate() {
            let width = line.chars().map(|c| bitmap.advance(c)).sum::<f32>() * scale;
            let x = match align {
                Align::Left => at.x,
                Align::Centre => at.x - width * 0.5,
                Align::Right => at.x - width,
            };
            let corner = vec2(x, at.y + (number as f32 - lines * 0.5) * height);

            for side in 0..OUTLINE_SIDES {
                let turn = f32::from(side) / f32::from(OUTLINE_SIDES) * std::f32::consts::TAU;
                let shift = Vec2::from_angle(turn) * OUTLINE_REACH * scale;

                bitmap.draw(line, corner + shift, scale, outline);
            }

            bitmap.draw(line, corner, scale, color);
        }
    }
}
