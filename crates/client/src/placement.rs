//! The ghost of a structure being placed (`objNewBuilding`).

use forager_sim::{IVec2, MAP_TILES, TILE, World, registry};
use macroquad::prelude::*;

use crate::audio::ui;
use crate::gui::{self, Gui, faded};
use crate::hud::elastic;
use crate::player_menu::Order;

const CURSORS: [&str; 4] = [
    "sprCursor1x1",
    "sprCursor2x2",
    "sprCursor3x3",
    "sprCursor4x4",
];
const GHOST_ALPHA: f32 = 0.5;
const GROWING: f32 = 60.0;
/// Ticks between two things put down.
const PAUSE: f32 = 15.0;
const TICKS_PER_SECOND: f32 = 60.0;
const CURSOR_FRAMES_PER_SECOND: f64 = 9.0;
const VALID: Color = WHITE;
const INVALID: Color = Color::from_rgba(255, 0, 0, 255);

/// Where world positions fall on the screen.
#[derive(Clone, Copy)]
pub struct Lens {
    pub view: Rect,
    /// Screen pixels per world pixel.
    pub scale: f32,
}

impl Lens {
    /// Screen units per world pixel.
    pub fn zoom(self) -> f32 {
        self.scale / gui::unit()
    }

    pub fn on_screen(self, at: Vec2) -> Vec2 {
        (at - self.view.point()) * self.zoom()
    }

    pub fn in_world(self, mouse: Vec2) -> Vec2 {
        mouse / self.zoom() + self.view.point()
    }
}

pub struct Placement {
    pub structure: u8,
    /// The carried item it comes from, if not from the build menu.
    item: Option<String>,
    /// The corner the ghost is drawn at, which trails the chosen one.
    shown: Option<Vec2>,
    corner: IVec2,
    age: f32,
    pause: f32,
}

impl Placement {
    pub fn of_menu(structure: u8) -> Self {
        Self {
            structure,
            item: None,
            shown: None,
            corner: IVec2::ZERO,
            age: 0.0,
            // So that the click that chose it does not build.
            pause: PAUSE,
        }
    }

    pub fn of_item(structure: u8, item: &str) -> Self {
        Self {
            item: Some(item.to_owned()),
            ..Self::of_menu(structure)
        }
    }

    pub const fn carried(&self) -> bool {
        self.item.is_some()
    }

    fn size(&self) -> u8 {
        registry::structure_number(self.structure).map_or(1, |structure| structure.size)
    }

    /// The middle of the ghost, which the camera leans to.
    pub fn centre(&self) -> Vec2 {
        (self.corner.as_vec2() + f32::from(self.size()) * 0.5) * TILE
    }

    /// Whether there is still something to place.
    pub fn remains(&self, world: &World) -> bool {
        match &self.item {
            Some(item) => world.stock(item) > 0,
            None => world
                .build_menu()
                .iter()
                .any(|offer| offer.structure.number == self.structure && offer.affordable),
        }
    }

    /// Follows the pointer, which is in world pixels.
    pub fn aim(&mut self, pointer: Vec2, elapsed: f32) {
        let ticks = elapsed * TICKS_PER_SECOND;
        let last = MAP_TILES as i32 - i32::from(self.size());

        self.corner = (pointer / TILE)
            .floor()
            .as_ivec2()
            .clamp(IVec2::ZERO, IVec2::splat(last));
        self.age += ticks;
        self.pause = (self.pause - ticks).max(0.0);

        let target = self.corner.as_vec2() * TILE;
        let shown = self.shown.unwrap_or(target);
        let step = shown.distance(target) / 3.0 * ticks;

        self.shown = Some(if shown.distance(target) <= step.max(0.5) {
            target
        } else {
            shown + (target - shown).normalize_or_zero() * step
        });
    }

    /// Puts it down where it is, if there is room.
    pub fn confirm(&mut self, gui: &mut Gui<'_>, world: &World) -> Option<Order> {
        if self.pause > 0.0 || !self.remains(world) {
            return None;
        }

        self.age = 0.0;
        self.pause = PAUSE;

        if !world.can_place(self.structure, self.corner) {
            gui.play(ui::CANCEL);

            return None;
        }

        Some(match &self.item {
            Some(item) => Order::Menu(forager_protocol::MenuAction::PutDown {
                item: item.clone(),
                column: self.corner.x,
                row: self.corner.y,
            }),
            None => Order::Build {
                structure: self.structure,
                corner: self.corner,
            },
        })
    }

    pub fn draw(&self, gui: &mut Gui<'_>, world: &World, lens: Lens) {
        let Some(structure) = registry::structure_number(self.structure) else {
            return;
        };
        let size = f32::from(structure.size);
        let shown = self.shown.unwrap_or(self.corner.as_vec2() * TILE);
        let tint = if world.can_place(self.structure, self.corner) {
            VALID
        } else {
            INVALID
        };
        let corner = lens.on_screen(shown);
        let side = size * TILE * lens.zoom();
        let middle = corner + side * 0.5;

        gui.rect(
            Rect::new(corner.x, corner.y, side, side),
            faded(tint, GHOST_ALPHA * 0.5),
        );

        let cursor = CURSORS[usize::from(structure.size.clamp(1, 4) - 1)];
        let frame = (get_time() * CURSOR_FRAMES_PER_SECOND) as usize;

        gui.sprite(cursor, frame, middle, lens.zoom(), WHITE);

        if let Some(sprite) = sprite_of(gui, structure.object) {
            let grown = elastic(0.5, 1.0, self.age, GROWING);

            gui.sprite(
                &sprite,
                0,
                middle,
                grown * lens.zoom(),
                faded(tint, GHOST_ALPHA),
            );
        }
    }
}

/// The picture a structure's object shows.
pub fn sprite_of(gui: &Gui<'_>, object: &str) -> Option<String> {
    gui.assets
        .object(object)
        .and_then(|info| info.sprite)
        .map(str::to_owned)
}
