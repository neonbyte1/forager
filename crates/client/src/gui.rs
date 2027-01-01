//! The original's screen space and how its functions draw into it: 720 units high,
//! at least 1280 wide, whatever the window's size.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use forager_assets::Assets;
use macroquad::prelude::*;

use crate::input::Route;

pub use self::text::{Align, Face};

use crate::audio::{Cue, ui};
use crate::input::{self, codes};

use self::text::Fonts;
use crate::sprite::texture;

mod text;

const DESIGN: Vec2 = vec2(1280.0, 720.0);
const NINE_CELLS: f32 = 3.0;
const ROUNDING: f32 = 12.0;
const CIRCLE_SIDES: u8 = 32;
const KEYS_SPRITE: &str = "sprGlyphsKeyboardNew";
const CURSOR_SPRITE: &str = "sprCursor";

struct Sprite {
    frames: Vec<Texture2D>,
    origin: Vec2,
}

/// Draws in the original's screen units. Sprites are loaded when first drawn.
pub struct Gui<'a> {
    pub assets: &'a mut Assets,
    sprites: BTreeMap<String, Option<Sprite>>,
    /// Sprite names of items, as the data file spells them.
    icons: BTreeMap<String, Option<String>>,
    fonts: Fonts,
    /// What the screens drawn with this want heard.
    heard: Vec<Cue>,
    /// What the pointer is over in this frame and was in the last.
    over: Option<(i32, i32)>,
    was_over: Option<(i32, i32)>,
}

/// Screen pixels per unit.
pub fn unit() -> f32 {
    (vec2(screen_width(), screen_height()) / DESIGN).min_element()
}

/// The window in units; wider or taller than the original's where its shape differs.
pub fn size() -> Vec2 {
    vec2(screen_width(), screen_height()) / unit()
}

/// What stands in for the mouse where a screen is used with a pad.
#[derive(Clone, Copy, Debug)]
pub struct Pointer {
    pub at: Vec2,
    pub pressed: bool,
    pub secondary: bool,
    pub down: bool,
    /// What it is on.
    pub focus: Option<Rect>,
}

thread_local! {
    static POINTER: Cell<Option<Pointer>> = const { Cell::new(None) };
    /// What was asked about since they were last taken: where a pad can go.
    static SPOTS: RefCell<Vec<Rect>> = const { RefCell::new(Vec::new()) };
}

pub fn set_pointer(pointer: Option<Pointer>) {
    POINTER.set(pointer);
}

pub fn pointer() -> Option<Pointer> {
    POINTER.get()
}

thread_local! {
    static ROUTES: RefCell<Vec<Route>> = const { RefCell::new(Vec::new()) };
}

thread_local! {
    /// How far lists have moved under a pad's cursor since it was last taken.
    static SCROLLED: Cell<f32> = const { Cell::new(0.0) };
}

/// A list moved what a pad's cursor is on up by `units`.
pub fn scrolled(units: f32) {
    SCROLLED.set(SCROLLED.get() + units);
}

pub fn take_scrolled() -> f32 {
    SCROLLED.take()
}

pub fn take_spots() -> Vec<Rect> {
    SPOTS.take()
}

/// Sends a pad's step `way` from `from` to `to`, where the original does so.
pub fn route(from: Rect, way: Vec2, to: Rect) {
    ROUTES.with_borrow_mut(|routes| routes.push((from, way, to)));
}

pub fn take_routes() -> Vec<Route> {
    ROUTES.take()
}

pub fn mouse() -> Vec2 {
    POINTER
        .get()
        .map_or_else(|| Vec2::from(mouse_position()) / unit(), |held| held.at)
}

pub fn clicked() -> bool {
    POINTER.get().map_or_else(
        || is_mouse_button_pressed(MouseButton::Left),
        |held| held.pressed,
    )
}

/// The right button.
pub fn right_clicked() -> bool {
    POINTER.get().map_or_else(
        || is_mouse_button_pressed(MouseButton::Right),
        |held| held.secondary,
    )
}

/// Whether the button is held.
pub fn holding() -> bool {
    POINTER
        .get()
        .map_or_else(|| is_mouse_button_down(MouseButton::Left), |held| held.down)
}

/// Whether the pointer is on `area`, which a pad's cursor can thereby reach.
pub fn hovering(area: Rect) -> bool {
    SPOTS.with_borrow_mut(|spots| spots.push(area));

    area.contains(mouse())
}

/// An alpha over a colour.
pub fn faded(color: Color, alpha: f32) -> Color {
    Color {
        a: color.a * alpha,
        ..color
    }
}

impl<'a> Gui<'a> {
    pub fn new(assets: &'a mut Assets) -> anyhow::Result<Self> {
        let fonts = Fonts::load(assets)?;

        Ok(Self {
            assets,
            sprites: BTreeMap::new(),
            icons: BTreeMap::new(),
            fonts,
            heard: Vec::new(),
            over: None,
            was_over: None,
        })
    }

    /// Writes in `language` from here on.
    pub fn speak(&mut self, language: &str) -> anyhow::Result<()> {
        self.fonts.speak(self.assets, language)
    }

    pub const fn western(&self) -> bool {
        self.fonts.western()
    }

    /// Wants a sound of the interface heard.
    pub fn play(&mut self, cue: Cue) {
        self.heard.push(cue);
    }

    /// Whether the mouse is over `area`, which is heard once when it gets there.
    pub fn point_at(&mut self, area: Rect, cue: Cue) -> bool {
        if !hovering(area) {
            return false;
        }

        // By height and width, as lists slide sideways.
        let place = (area.y.round() as i32, area.w.round() as i32);

        if self.was_over != Some(place) {
            self.heard.push(cue);
        }

        self.over = Some(place);

        true
    }

    /// Ends the frame and hands over what is to be heard of it.
    pub fn take_sounds(&mut self) -> std::vec::Drain<'_, Cue> {
        self.was_over = self.over.take();

        self.heard.drain(..)
    }

    /// A button pressed on its own.
    pub fn select(&mut self) {
        self.play(ui::SELECT);
    }

    fn sprite_data(&mut self, name: &str) -> Option<&Sprite> {
        if !self.sprites.contains_key(name) {
            let loaded = self
                .assets
                .frames(name)
                .ok()
                .filter(|(images, _)| !images.is_empty())
                .map(|(images, (x, y))| Sprite {
                    frames: images.iter().map(texture).collect(),
                    origin: vec2(x as f32, y as f32),
                });

            self.sprites.insert(name.to_owned(), loaded);
        }

        self.sprites.get(name)?.as_ref()
    }

    /// The size and origin of a sprite; zero if there is none.
    pub fn measure(&mut self, name: &str) -> (Vec2, Vec2) {
        self.sprite_data(name)
            .map_or((Vec2::ZERO, Vec2::ZERO), |sprite| {
                (sprite.frames[0].size(), sprite.origin)
            })
    }

    /// `draw_sprite_ext`: the origin lands on `at`; a negative scale mirrors.
    pub fn sprite_ext(
        &mut self,
        name: &str,
        frame: usize,
        at: Vec2,
        scale: Vec2,
        rotation: f32,
        tint: Color,
    ) {
        let Some(sprite) = self.sprite_data(name) else {
            return;
        };
        let texture = &sprite.frames[frame % sprite.frames.len()];
        let unit = unit();
        let size = texture.size() * scale.abs();
        let mirrored = vec2(
            if scale.x < 0.0 {
                size.x - sprite.origin.x * -scale.x
            } else {
                sprite.origin.x * scale.x
            },
            if scale.y < 0.0 {
                size.y - sprite.origin.y * -scale.y
            } else {
                sprite.origin.y * scale.y
            },
        );
        let corner = (at - mirrored) * unit;

        draw_texture_ex(
            texture,
            corner.x.round(),
            corner.y.round(),
            tint,
            DrawTextureParams {
                dest_size: Some(size * unit),
                flip_x: scale.x < 0.0,
                flip_y: scale.y < 0.0,
                rotation,
                pivot: Some(at * unit),
                ..Default::default()
            },
        );
    }

    pub fn sprite(&mut self, name: &str, frame: usize, at: Vec2, scale: f32, tint: Color) {
        self.sprite_ext(name, frame, at, Vec2::splat(scale), 0.0, tint);
    }

    /// `draw_sprite_part`: a piece of a frame with its corner on `at`.
    pub fn part(&mut self, name: &str, frame: usize, source: Rect, area: Rect, tint: Color) {
        if source.w <= 0.0 || source.h <= 0.0 {
            return;
        }

        let Some(sprite) = self.sprite_data(name) else {
            return;
        };
        let texture = &sprite.frames[frame % sprite.frames.len()];
        let unit = unit();
        let corner = (area.point() * unit).round();
        let end = ((area.point() + area.size()) * unit).round();

        draw_texture_ex(
            texture,
            corner.x,
            corner.y,
            tint,
            DrawTextureParams {
                source: Some(source),
                dest_size: Some(end - corner),
                ..Default::default()
            },
        );
    }

    /// `DrawBox`: a sprite of three by three cells stretched over `area`.
    pub fn nine(&mut self, name: &str, frame: usize, area: Rect, tint: Color) {
        let cell = self.measure(name).0.x / NINE_CELLS;

        if cell <= 0.0 {
            return;
        }

        let columns = [area.x, area.x + cell, area.right() - cell, area.right()];
        let rows = [area.y, area.y + cell, area.bottom() - cell, area.bottom()];

        for column in 0..3 {
            for row in 0..3 {
                let from = |place: usize| {
                    // The stretched cells are sampled from one line of the middle.
                    let width = if place == 1 { 1.0 } else { cell };

                    (place as f32 * cell, width)
                };
                let ((x, w), (y, h)) = (from(column), from(row));
                let target = Rect::new(
                    columns[column],
                    rows[row],
                    columns[column + 1] - columns[column],
                    rows[row + 1] - rows[row],
                );

                if target.w > 0.0 && target.h > 0.0 {
                    self.part(name, frame, Rect::new(x, y, w, h), target, tint);
                }
            }
        }
    }

    /// The picture of a key or button, by the original's code for a key.
    pub fn key(&mut self, code: u8, at: Vec2, scale: f32, tint: Color) {
        let frame = codes::key_frame(code.into());

        self.sprite(KEYS_SPRITE, frame, at, scale, tint);
    }

    /// The picture of what does `action` for whoever has the open screen.
    pub fn prompt(&mut self, action: usize, at: Vec2, scale: f32, tint: Color) {
        let (sprite, frame) = input::prompt(action);

        self.sprite(sprite, frame, at, scale, tint);
    }

    /// The frame around what a pad's cursor is on.
    pub fn focus_frame(&mut self) {
        if let Some(area) = pointer().and_then(|held| held.focus) {
            self.nine(CURSOR_SPRITE, 0, area, WHITE);
        }
    }

    /// An item's picture with its own origin on `at`.
    pub fn item(&mut self, item: &str, at: Vec2, scale: f32, tint: Color) {
        if let Some(name) = self.icon(item) {
            self.sprite(&name, 0, at, scale, tint);
        }
    }

    /// The sprite an item is shown with.
    pub fn icon(&mut self, item: &str) -> Option<String> {
        if !self.icons.contains_key(item) {
            let name = self.assets.item_sprite(item).map(str::to_owned);

            self.icons.insert(item.to_owned(), name);
        }

        self.icons.get(item)?.clone()
    }

    pub fn rect(&self, area: Rect, color: Color) {
        let unit = unit();

        draw_rectangle(
            area.x * unit,
            area.y * unit,
            area.w * unit,
            area.h * unit,
            color,
        );
    }

    /// `draw_roundrect`.
    pub fn round_rect(&self, area: Rect, color: Color) {
        let radius = ROUNDING.min(area.w * 0.5).min(area.h * 0.5);

        self.rect(
            Rect::new(area.x + radius, area.y, area.w - radius * 2.0, area.h),
            color,
        );

        for x in [area.x, area.right() - radius] {
            self.rect(
                Rect::new(x, area.y + radius, radius, area.h - radius * 2.0),
                color,
            );
        }

        for x in [area.x + radius, area.right() - radius] {
            for y in [area.y + radius, area.bottom() - radius] {
                let left = x < area.center().x;
                let top = y < area.center().y;
                let start = match (left, top) {
                    (true, true) => 180.0,
                    (false, true) => 270.0,
                    (false, false) => 0.0,
                    (true, false) => 90.0,
                };

                self.wedge(vec2(x, y), radius, start, 90.0, color);
            }
        }
    }

    /// A slice of a disc, from `start` degrees clockwise on the screen.
    pub fn wedge(&self, at: Vec2, radius: f32, start: f32, sweep: f32, color: Color) {
        let unit = unit();
        let centre = at * unit;
        let point = |degrees: f32| centre + Vec2::from_angle(degrees.to_radians()) * radius * unit;
        let sides = CIRCLE_SIDES / 4;

        for side in 0..sides {
            let from = start + sweep * f32::from(side) / f32::from(sides);
            let to = start + sweep * f32::from(side + 1) / f32::from(sides);

            draw_triangle(centre, point(from), point(to), color);
        }
    }

    pub fn circle(&self, at: Vec2, radius: f32, color: Color) {
        let centre = at * unit();

        draw_poly(
            centre.x,
            centre.y,
            CIRCLE_SIDES,
            radius * unit(),
            0.0,
            color,
        );
    }

    /// `draw_text_transformed` with a sprite font; lines are split at `\n`.
    pub fn text(&self, face: Face, text: &str, at: Vec2, scale: f32, align: Align, color: Color) {
        self.fonts.draw(face, text, (at, 0.0), scale, align, color);
    }

    /// As [`Self::text`], centred and turned about `at`.
    pub fn turned_text(
        &self,
        face: Face,
        text: &str,
        at: Vec2,
        scale: f32,
        turn: f32,
        color: Color,
    ) {
        self.fonts
            .draw(face, text, (at, turn), scale, Align::Centre, color);
    }

    pub fn width(&self, face: Face, text: &str, scale: f32) -> f32 {
        self.fonts.width(face, text) * scale
    }

    /// The text with lines broken so that each fits `width` units.
    pub fn wrap(&self, face: Face, text: &str, scale: f32, width: f32) -> String {
        self.fonts.wrap(face, text, width / scale)
    }

    /// Text centred on `at`, shrunk until it is no wider than `width`.
    pub fn fitted(&self, face: Face, text: &str, at: Vec2, scale: f32, width: f32, color: Color) {
        let mut scale = scale;

        // The same steps as the original's layout takes.
        while self.width(face, text, scale) > width && scale > 0.05 {
            scale *= 0.9;
        }

        self.text(face, text, at, scale, Align::Centre, color);
    }
}
