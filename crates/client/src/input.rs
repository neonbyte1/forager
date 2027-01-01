//! Keyboards, mice and pads as the original's actions, for up to two players on
//! this machine, and rumble.

use std::cell::RefCell;

use forager_save::config::{Bindings, Device, option};
use gilrs::ff::{BaseEffect, BaseEffectType, Effect, EffectBuilder, Repeat, Replay, Ticks};
use gilrs::{EventType, GamepadId, Gilrs};
use macroquad::prelude::*;

pub use self::actions::{Layout, Source, action};
pub use self::focus::Route;

use self::actions::Held;

use self::actions::{assign, bit, held};
use crate::gui::{self, Pointer};
use crate::settings::Settings;

mod actions;
pub mod codes;
mod focus;

/// `InputUpdate`'s and `InputDetect`'s threshold of the sticks.
const STICK_THRESHOLD: f32 = 0.25;
/// Ticks between the steps of a held direction.
const REPEAT_TICKS: f32 = 10.0;
const TICKS_PER_SECOND: f32 = 60.0;
const PLAYERS: usize = 2;
const KEY_GLYPHS: &str = "sprGlyphsKeyboardNew";
const DIRECTIONS: [(usize, Vec2); 4] = [
    (action::UP, Vec2::new(0.0, -1.0)),
    (action::RIGHT, Vec2::new(1.0, 0.0)),
    (action::DOWN, Vec2::new(0.0, 1.0)),
    (action::LEFT, Vec2::new(-1.0, 0.0)),
];

/// What one player does in this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    /// With a pad, which has no mouse.
    pub pad: bool,
    /// Whether the hotbar is gone through with the actions before and after, as on
    /// a pad and for the second at a keyboard.
    pub cycles: bool,
    down: Held,
    pressed: Held,
    /// Held by a mouse button alone.
    by_mouse: Held,
    /// Directions that move a selection in this frame.
    steps: Held,
    /// The right stick, right and down positive.
    pub right: Vec2,
}

impl Controls {
    pub const fn down(&self, action: usize) -> bool {
        self.down & bit(action) != 0
    }

    pub const fn pressed(&self, action: usize) -> bool {
        self.pressed & bit(action) != 0
    }

    pub const fn by_mouse(&self, action: usize) -> bool {
        self.by_mouse & bit(action) != 0
    }

    /// Pressed, or held long enough to move on.
    pub const fn stepped(&self, action: usize) -> bool {
        self.steps & bit(action) != 0
    }

    /// Whether any direction moves a selection in this frame.
    pub const fn steps_at_all(&self) -> bool {
        self.steps != 0
    }

    /// The direction held.
    pub fn direction(&self) -> Vec2 {
        DIRECTIONS
            .iter()
            .filter(|&&(action, _)| self.down(action))
            .map(|&(_, way)| way)
            .sum()
    }
}

#[derive(Default)]
struct Frame {
    players: [Controls; PLAYERS],
    /// Whose menu is open.
    owner: usize,
    /// The bindings and glyphs of the owner's device.
    prompts: Option<(Bindings, &'static str)>,
}

/// The sprite and frame showing what does `action` for whoever has the open screen.
pub fn prompt(action: usize) -> (&'static str, usize) {
    FRAME.with_borrow(|frame| {
        let pad = frame.players[frame.owner].pad;

        match &frame.prompts {
            Some((bindings, sprite)) if pad => (*sprite, codes::pad_frame(bindings[action][0])),
            Some((bindings, _)) => (KEY_GLYPHS, codes::key_frame(bindings[action][0])),
            None => (KEY_GLYPHS, codes::key_frame(0)),
        }
    })
}

/// `Glyph`: the sprite of the option's make of pad.
pub fn pad_glyphs(make: &str) -> &'static str {
    match make {
        "ps4" => "sprGlyphsPS4",
        "switch" => "sprGlyphsNintendoSwitch",
        _ => "sprGlyphsXboxOne",
    }
}

thread_local! {
    static FRAME: RefCell<Frame> = RefCell::default();
}

/// What the local player `index` does.
pub fn player(index: usize) -> Controls {
    FRAME.with_borrow(|frame| frame.players[index.min(PLAYERS - 1)])
}

/// What whoever the open screen belongs to does.
pub fn menu() -> Controls {
    FRAME.with_borrow(|frame| frame.players[frame.owner])
}

/// What the first pad does, whether or not it is the one played with.
#[derive(Clone, Copy, Debug, Default)]
pub struct RawPad {
    /// Pushed left or right.
    pub sideways: bool,
    /// `A`, `X` or `Start` was just let down.
    pub confirm: bool,
}

/// What changed with the pads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Plugged {
    pub found: bool,
    pub lost: bool,
}

pub struct Input {
    /// `None` where pads cannot be read.
    gilrs: Option<Gilrs>,
    /// In the order they were found, which is who gets which.
    pads: Vec<GamepadId>,
    down: [Held; PLAYERS],
    /// Seconds each direction of each player has been held since its last step.
    waited: [[f32; 4]; PLAYERS],
    /// Where a pad's cursor is, in the screen's units.
    cursor: Vec2,
    rumble: Vec<Effect>,
    raw: RawPad,
}

impl Input {
    pub fn new() -> Self {
        let gilrs = Gilrs::new()
            .inspect_err(|error| eprintln!("No controllers: {error}"))
            .ok();
        let pads = gilrs.as_ref().map_or_else(Vec::new, |gilrs| {
            gilrs.gamepads().map(|(id, _)| id).collect()
        });

        let mut input = Self {
            gilrs,
            pads,
            down: [0; PLAYERS],
            waited: [[0.0; 4]; PLAYERS],
            cursor: Vec2::ZERO,
            rumble: Vec::new(),
            raw: RawPad::default(),
        };

        // What is plugged in already is not news to the first frame.
        input.events();

        input
    }

    pub fn pads(&self) -> usize {
        self.pads.len()
    }

    /// Takes in what the pads report.
    fn events(&mut self) -> Plugged {
        let mut plugged = Plugged::default();

        self.raw.confirm = false;

        let Some(gilrs) = &mut self.gilrs else {
            return plugged;
        };

        while let Some(event) = gilrs.next_event() {
            match event.event {
                EventType::Connected => {
                    if !self.pads.contains(&event.id) {
                        self.pads.push(event.id);
                        plugged.found = true;
                    }
                }
                EventType::Disconnected => {
                    self.pads.retain(|&id| id != event.id);
                    plugged.lost = true;
                }
                EventType::ButtonPressed(button, _) if self.pads.first() == Some(&event.id) => {
                    self.raw.confirm |= matches!(
                        button,
                        gilrs::Button::South | gilrs::Button::West | gilrs::Button::Start
                    );
                }
                _ => {}
            }
        }

        plugged
    }

    /// Whether the code of a binding of `source` is held.
    fn holds(&self, source: Source, code: i32) -> bool {
        match source {
            Source::Keys(_) => match codes::mouse(code) {
                Some(button) => is_mouse_button_down(button),
                None => codes::keys(code).any(is_key_down),
            },
            Source::Pad(place) => {
                let Some(pad) = self.pad(place) else {
                    return false;
                };

                match codes::stick(code) {
                    Some((axis, way)) => value(pad.value(axis), axis) * way > STICK_THRESHOLD,
                    None => codes::button(code).is_some_and(|button| pad.is_pressed(button)),
                }
            }
        }
    }

    fn pad(&self, place: usize) -> Option<gilrs::Gamepad<'_>> {
        let id = *self.pads.get(place)?;

        self.gilrs.as_ref()?.connected_gamepad(id)
    }

    fn controls(
        &mut self,
        settings: &Settings,
        index: usize,
        source: Source,
        ticks: f32,
    ) -> Controls {
        let pad = matches!(source, Source::Pad(_));
        let device = if pad {
            Device::Gamepad
        } else {
            Device::Keyboard
        };
        let bindings = settings.config.bindings(device);
        let down = held(bindings, source, |code| self.holds(source, code));
        // A press and release between two frames is still a press.
        let tapped = if pad {
            0
        } else {
            held(bindings, source, |code| match codes::mouse(code) {
                Some(button) => is_mouse_button_pressed(button),
                None => codes::keys(code).any(is_key_pressed),
            })
        };
        let before = self.down[index];
        let pressed = down & !before | tapped;
        let mut steps = 0;

        self.down[index] = down;

        for (waited, (action, _)) in self.waited[index].iter_mut().zip(DIRECTIONS) {
            if pressed & bit(action) != 0 {
                steps |= bit(action);
                *waited = 0.0;
            } else if down & bit(action) != 0 {
                *waited += ticks;

                if *waited >= REPEAT_TICKS {
                    steps |= bit(action);
                    *waited = 0.0;
                }
            }
        }

        let by_mouse = if pad {
            0
        } else {
            let keys = held(bindings, source, |code| codes::keys(code).any(is_key_down));

            down & !keys
        };
        let right = match source {
            Source::Pad(place) => self.pad(place).map_or(Vec2::ZERO, |pad| {
                vec2(
                    pad.value(gilrs::Axis::RightStickX),
                    -pad.value(gilrs::Axis::RightStickY),
                )
            }),
            Source::Keys(_) => Vec2::ZERO,
        };

        Controls {
            pad,
            cycles: pad || source == Source::Keys(Layout::Arrows),
            down,
            pressed,
            by_mouse,
            steps,
            right,
        }
    }

    /// Reads the devices for `players` of this machine, of whom `owner` has the
    /// open screen. `pointer` is for a screen that a pad moves a cursor over.
    pub fn poll(
        &mut self,
        settings: &Settings,
        players: usize,
        owner: usize,
        pointer: bool,
        elapsed: f32,
    ) -> Plugged {
        let plugged = self.events();
        let sources = assign(settings.controller(), self.pads.len(), players);
        let ticks = elapsed * TICKS_PER_SECOND;
        let mut frame = Frame {
            players: Default::default(),
            owner: owner.min(PLAYERS - 1),
            prompts: None,
        };

        for (index, source) in sources.into_iter().enumerate() {
            // Nobody else's keys are read for a second player who is not there.
            if index < players {
                frame.players[index] = self.controls(settings, index, source, ticks);
            } else {
                self.down[index] = 0;
            }
        }

        let held = frame.players[frame.owner];
        let device = if held.pad {
            Device::Gamepad
        } else {
            Device::Keyboard
        };

        frame.prompts = Some((
            *settings.config.bindings(device),
            pad_glyphs(settings.config.text(option::GLYPHS)),
        ));
        FRAME.set(frame);
        self.point(held, pointer);

        plugged
    }

    /// A pad's owner points with a cursor that steps between what can be pressed.
    fn point(&mut self, owner: Controls, screen: bool) {
        self.cursor.y -= gui::take_scrolled();

        let spots = gui::take_spots();
        let routes = gui::take_routes();

        if !owner.pad || !screen {
            gui::set_pointer(None);
            show_mouse(!owner.pad);

            return;
        }

        show_mouse(false);

        for (action, way) in DIRECTIONS {
            if owner.stepped(action)
                && let Some(next) = focus::step(&spots, &routes, self.cursor, way)
            {
                self.cursor = next;
            }
        }

        if let Some(settled) = focus::settle(&spots, self.cursor) {
            self.cursor = settled;
        }

        gui::set_pointer(Some(Pointer {
            at: self.cursor,
            pressed: owner.pressed(action::INTERACT),
            secondary: owner.pressed(action::MISC),
            down: owner.down(action::INTERACT),
            focus: spots
                .iter()
                .copied()
                .find(|spot| spot.contains(self.cursor)),
        }));
    }

    /// `Vibrate`, for `seconds`, on the pads somebody plays with.
    pub fn vibrate(&mut self, settings: &Settings, strength: f32, seconds: f32) {
        if !settings.controller() || !settings.flag(option::VIBRATION) {
            return;
        }

        let Some(gilrs) = &mut self.gilrs else {
            return;
        };
        let pads: Vec<GamepadId> = self
            .pads
            .iter()
            .copied()
            .filter(|&id| gilrs.gamepad(id).is_ff_supported())
            .collect();

        if pads.is_empty() {
            return;
        }

        let magnitude = (strength.clamp(0.0, 1.0) * f32::from(u16::MAX)) as u16;
        let scheduling = Replay {
            play_for: Ticks::from_ms((seconds * 1000.0) as u32),
            ..Replay::default()
        };
        let mut builder = EffectBuilder::new();

        for kind in [
            BaseEffectType::Strong { magnitude },
            BaseEffectType::Weak { magnitude },
        ] {
            builder.add_effect(BaseEffect {
                kind,
                scheduling,
                ..BaseEffect::default()
            });
        }

        // A pad that will not rumble is no reason to stop.
        let length = Ticks::from_ms((seconds * 1000.0) as u32);

        if let Ok(effect) = builder
            .gamepads(&pads)
            .repeat(Repeat::For(length))
            .finish(gilrs)
            && effect.play().is_ok()
        {
            self.rumble = vec![effect];
        }
    }

    /// `InputDetect`: what was just pressed on a keyboard or the first pad. A key
    /// the original has no code for is reported as 0.
    pub fn detect(&self, device: Device) -> Option<i32> {
        match device {
            Device::Keyboard => codes::mouse_buttons()
                .find_map(|(code, button)| is_mouse_button_pressed(button).then_some(code))
                .or_else(|| get_last_key_pressed().map(|key| codes::code_of(key).unwrap_or(0))),
            Device::Gamepad => {
                let pad = self.pad(0)?;
                let stick = codes::sticks().find_map(|(code, axis)| {
                    let value = value(pad.value(axis), axis);

                    (value.abs() > STICK_THRESHOLD).then_some(if value > 0.0 {
                        code
                    } else {
                        -code
                    })
                });

                stick.or_else(|| {
                    codes::buttons()
                        .find_map(|(code, button)| pad.is_pressed(button).then_some(code))
                })
            }
        }
    }

    pub fn raw_pad(&self) -> RawPad {
        let sideways = [32785, -32785, 32783, 32784]
            .into_iter()
            .any(|code| self.holds(Source::Pad(0), code));

        RawPad {
            sideways,
            ..self.raw
        }
    }

    /// Whether a button of the first pad is held.
    pub fn holding_button(&self, code: i32) -> bool {
        self.holds(Source::Pad(0), code)
    }

    /// Whether nothing of the first pad is held, so that the next press is new.
    pub fn pad_at_rest(&self) -> bool {
        self.detect(Device::Gamepad).is_none()
    }
}

/// The original's vertical axes grow downwards.
fn value(value: f32, axis: gilrs::Axis) -> f32 {
    if matches!(axis, gilrs::Axis::LeftStickY | gilrs::Axis::RightStickY) {
        -value
    } else {
        value
    }
}
