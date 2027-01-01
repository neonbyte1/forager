//! The main menu, the choice of a save and of a new game, drawn as Forager 4.1.9
//! lays them out, with our COOP button among them.

use anyhow::Result;
use forager_assets::Assets;
use forager_server::SlotInfo;
use macroquad::prelude::*;

use self::pages::{Community, Roadmap};
use crate::Shell;
use crate::audio::{music::track, ui};
use crate::credits::Credits;
use crate::extras::Extras;
use crate::font::Font;
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::{CHALK, wave};
use crate::input::{self, action};
use crate::lui::{self, END, MIDDLE, START};
use crate::menu::{Action, Choice, MAIN, Menu, Screen, Step};
use crate::options::{ConfigMenu, Outcome};
use crate::sprite::Animation;

mod modes;
mod pages;

const BACKGROUND_SPRITE: &str = "sprNewMainMenuBackground";
const LOGO_SPRITE: &str = "sprForagerLogo";
/// The buttons' first frame has the English label, the second is blank.
const ENGLISH_FRAME: usize = 0;
const BLANK_FRAME: usize = 1;
const GREEN_BUTTON: &str = "sprMainMenuPlay";
const YELLOW_BUTTON: &str = "sprMainMenuExtras";
const RED_BUTTON: &str = "sprMainMenuExit";
const CREDITS_BUTTON: &str = "sprMainMenuCredits";
const ROADMAP_BUTTON: &str = "sprMainMenuRoadmap";
const COMMUNITY_BUTTON: &str = "sprMainMenuCommunity";
const OPTIONS_BUTTON: &str = "sprMainMenuOptions";
/// The shadow, highlight and face of the text on the green button.
const GREEN_LABEL: [Color; 3] = [
    Color::from_rgba(24, 102, 69, 255),
    Color::from_rgba(220, 255, 112, 255),
    Color::from_rgba(59, 146, 97, 255),
];
/// As those, on the red one.
const RED_LABEL: [Color; 3] = [
    Color::from_rgba(122, 33, 58, 255),
    Color::from_rgba(255, 108, 92, 255),
    Color::from_rgba(149, 60, 78, 255),
];
const SLOT_ROW: f32 = 100.0;
const DELETE_SIZE: Vec2 = vec2(80.0, 60.0);
const QUESTION: Vec2 = vec2(640.0, 260.0);
const ANSWER: Vec2 = vec2(200.0, 70.0);
const CURSOR_SPRITE: &str = "sprCursor";
const PLAYER_SPRITE: &str = "sprPlayerIdle";
const STEPS: [(usize, Step); 4] = [
    (action::DOWN, Step::Down),
    (action::UP, Step::Up),
    (action::LEFT, Step::Left),
    (action::RIGHT, Step::Right),
];
/// The menu's room is 320 by 180, four units a pixel.
const ROOM: f32 = 4.0;
const LOGO_AT: Vec2 = vec2(640.0, 100.0);
const LOGO_SCALE: f32 = 0.3;
const GAME_VERSION: &str = "forager 4.1.9";
/// The shadow, highlight and face of the text on the yellow buttons.
const LABEL: [Color; 3] = [
    Color::from_rgba(196, 77, 41, 255),
    Color::from_rgba(255, 226, 128, 255),
    Color::from_rgba(255, 117, 44, 255),
];
const LABEL_SCALE: f32 = 3.0;
/// Characters of a join code shown before it is cut.
const SHOWN_CODE: usize = 34;
const ROW: f32 = 80.0;
const ROW_GAP: f32 = 20.0;
const SCROLL_STEP: f32 = 40.0;
/// The kinds of game from left to right, with their pictures and texts.
const KINDS: [(u8, f32, usize, &str, &str); 4] = [
    (0, -480.0, 0, "uiClassicName", "uiClassicDescription"),
    (2, -160.0, 2, "uiSpeedRunName", "uiSpeedRunDescription"),
    (
        1,
        160.0,
        1,
        "uiSingleIslandName",
        "uiSingleIslandDescription",
    ),
    (3, 480.0, 3, "uiHardModeName", "uiHardModeDescription"),
];

/// What the loading screen needs while the game's files are elsewhere.
pub struct Loading {
    pub font: Font,
    background: Animation,
}

impl Loading {
    pub fn load(assets: &mut Assets) -> Result<Self> {
        Ok(Self {
            font: Font::load(assets)?,
            background: Animation::load(assets, BACKGROUND_SPRITE)?,
        })
    }

    pub fn draw(&self) {
        let size = self.background.bounds(Vec2::ZERO).size();
        let window = vec2(screen_width(), screen_height());
        let scale = (window / size).max_element();

        self.background
            .draw_frame(0, (window / scale - size) * 0.5, scale);
        self.font.draw("Loading...", window * 0.5, 3.0, WHITE);
    }
}

/// What lies over the menu.
enum Overlay {
    Options(Box<ConfigMenu>),
    Credits(Credits),
    Extras(Extras),
    Roadmap(Roadmap),
    Community(Community),
}

#[derive(Default)]
pub struct MenuView {
    selected: usize,
    scroll: f32,
    overlay: Option<Overlay>,
    /// `Yes` rather than `No` is marked in the question about deleting.
    yes: bool,
}

/// What a blank button says.
enum Label {
    /// A word of ours, which the original has no text for.
    Ours(&'static str),
    /// One of the game's texts.
    Game(&'static str),
}

/// A button of the screen shown.
struct Button {
    choice: Choice,
    area: Rect,
}

impl MenuView {
    /// Draws one frame and says what the player chose in it. `labels` is the font
    /// of our own buttons, whose pictures are blank.
    pub fn frame(
        &mut self,
        labels: &Font,
        gui: &mut Gui<'_>,
        shell: &mut Shell,
        menu: &mut Menu,
        slots: &[SlotInfo],
    ) -> Action {
        draw_backdrop(gui);

        if self.over_menu(gui, shell) {
            return Action::Stay;
        }

        let buttons = match menu.screen {
            Screen::Main | Screen::Coop | Screen::Join => self.room(labels, gui, shell, menu),
            Screen::Slots(_) => self.saves(gui, shell, slots),
            Screen::NewGame { picked, cheats, .. } => {
                self.kinds(gui, &shell.strings, menu, picked, cheats)
            }
        };

        if menu.deleting.is_some() {
            return self.question(gui, shell, menu);
        }

        let chosen = self.pick(gui, menu, &buttons);

        if let Some(message) = &menu.message {
            let size = gui::size();

            gui.text(
                Face::Menu,
                message,
                vec2(size.x * 0.5, size.y - 30.0),
                1.5,
                Align::Centre,
                YELLOW,
            );
        }

        if input::menu().pressed(action::MENU) || is_key_pressed(KeyCode::Escape) {
            gui.play(ui::CANCEL);
            // Leaving a kind looked at leads back to it.
            self.selected = match menu.screen {
                Screen::NewGame {
                    picked: Some(kind), ..
                } => KINDS
                    .iter()
                    .filter(|&&(other, ..)| menu.open(other))
                    .position(|&(other, ..)| other == kind)
                    .unwrap_or(0),
                _ => 0,
            };

            return menu.back();
        }

        if menu.screen == Screen::Join && pasted_by_keys() {
            return Action::Paste;
        }

        let Some(choice) = chosen else {
            return Action::Stay;
        };

        if !matches!(choice, Choice::Cheats | Choice::Delete(_)) {
            self.selected = 0;
        }

        let action = menu.choose(choice);

        match action {
            Action::Options => {
                self.overlay = Some(Overlay::Options(Box::new(ConfigMenu::new(false))));
            }
            Action::Credits => self.overlay = Some(Overlay::Credits(Credits::default())),
            Action::Extras => self.overlay = Some(Overlay::Extras(Extras::default())),
            Action::Roadmap => self.overlay = Some(Overlay::Roadmap(Roadmap::default())),
            Action::Community => self.overlay = Some(Overlay::Community(Community::default())),
            _ => {}
        }

        action
    }

    /// The button of the main menu the cursor returns to.
    fn mark(&mut self, choice: Choice) {
        self.selected = MAIN.iter().position(|&other| other == choice).unwrap_or(0);
    }

    /// The options or another page, while one of them is up.
    fn over_menu(&mut self, gui: &mut Gui<'_>, shell: &mut Shell) -> bool {
        let elapsed = get_frame_time();
        // Whether it stays, and the button the cursor is on once it has gone: the
        // one the original sets when a page of the menu closes, where it does.
        let (open, back) = match &mut self.overlay {
            Some(Overlay::Options(options)) => (
                options.frame(gui, shell, elapsed) == Outcome::Open,
                Choice::Options,
            ),
            Some(Overlay::Credits(credits)) => {
                let open = credits.frame(gui, shell, elapsed);

                if !open {
                    shell.audio.music_of(&track::MENU);
                }

                (open, Choice::Play)
            }
            Some(Overlay::Extras(extras)) => {
                let open = extras.frame(gui, shell);

                if !open {
                    Extras::leave(shell);
                }

                (open, Choice::Play)
            }
            Some(Overlay::Roadmap(roadmap)) => (roadmap.frame(gui, elapsed), Choice::Roadmap),
            Some(Overlay::Community(community)) => {
                (community.frame(gui, elapsed), Choice::Community)
            }
            None => return false,
        };

        if !open {
            self.overlay = None;
            self.mark(back);
        }

        true
    }

    /// The button chosen with the directions or the mouse, and the cursor on it.
    fn pick(&mut self, gui: &mut Gui<'_>, menu: &Menu, buttons: &[Button]) -> Option<Choice> {
        let controls = input::menu();
        // A slot's delete button is not walked to: it has a button of its own.
        let walked: Vec<&Button> = buttons
            .iter()
            .filter(|button| !matches!(button.choice, Choice::Delete(_)))
            .collect();
        let count = walked.len();
        let was = self.selected;

        self.selected = STEPS
            .into_iter()
            .filter(|&(action, _)| controls.stepped(action))
            .fold(
                self.selected.min(count.saturating_sub(1)),
                |at, (_, step)| menu.walk(at, count, step),
            );

        let mut chosen = (is_key_pressed(KeyCode::Enter) || controls.pressed(action::INTERACT))
            .then(|| walked.get(self.selected).map(|button| button.choice))
            .flatten();

        for (index, button) in walked.iter().enumerate() {
            // Only a moved mouse takes over from the keys.
            if gui::hovering(button.area)
                && (gui::clicked() || mouse_delta_position() != Vec2::ZERO)
            {
                self.selected = index;
            }

            if gui::hovering(button.area) && gui::clicked() {
                chosen = Some(button.choice);
            }
        }

        for button in buttons {
            if matches!(button.choice, Choice::Delete(_))
                && gui::hovering(button.area)
                && gui::clicked()
            {
                chosen = Some(button.choice);
            }
        }

        let marked = walked.get(self.selected);

        // `X` deletes the slot marked.
        if controls.pad
            && controls.pressed(action::ATTACK)
            && let Some(Choice::Slot(slot)) = marked.map(|button| button.choice)
        {
            chosen = Some(Choice::Delete(slot));
        }

        if self.selected != was {
            gui.play(ui::MOVE);
        }

        match chosen {
            Some(Choice::Slot(_)) => gui.play(ui::SELECT),
            Some(_) => gui.play(ui::CONFIRM),
            None => {}
        }

        if let Some(button) = marked {
            cursor(gui, button.area);

            if controls.pad && matches!(button.choice, Choice::Slot(_)) {
                for (action, beside) in [(action::INTERACT, -10.0), (action::ATTACK, 110.0)] {
                    let at = vec2(button.area.right() + beside, button.area.bottom() - 10.0);

                    gui.prompt(action, at, 0.4, WHITE);
                }
            }
        }

        chosen
    }

    /// Whether the slot is really to be deleted.
    fn question(&mut self, gui: &mut Gui<'_>, shell: &Shell, menu: &mut Menu) -> Action {
        let screen = lui::screen();
        let panel = lui::place(screen, vec2(MIDDLE, MIDDLE), Vec2::ZERO, QUESTION);
        let controls = input::menu();

        gui.rect(screen, faded(BLACK, 0.6));
        gui.nine(lui::BOX_SPRITE, 4, panel, WHITE);

        let text = gui.wrap(
            Face::Menu,
            shell.strings.get("uiDeleteSave"),
            1.5,
            panel.w - 40.0,
        );

        gui.text(
            Face::Menu,
            &text,
            panel.center() - vec2(0.0, 60.0),
            1.5,
            Align::Centre,
            CHALK,
        );

        if controls.stepped(action::LEFT) || controls.stepped(action::RIGHT) {
            self.yes = !self.yes;
            gui.play(ui::MOVE);
        }

        let mut chosen = None;

        for (choice, side, label) in [
            (Choice::Yes, -1.0, "configYes"),
            (Choice::No, 1.0, "configNo"),
        ] {
            let area = lui::place(panel, vec2(MIDDLE, END), vec2(side * 130.0, -30.0), ANSWER);

            if lui::button(gui, area, shell.strings.get(label), 2, 1.5, true) {
                chosen = Some(choice);
            }

            if gui::hovering(area) && mouse_delta_position() != Vec2::ZERO {
                self.yes = choice == Choice::Yes;
            }

            if self.yes == (choice == Choice::Yes) {
                cursor(gui, area);
            }
        }

        if is_key_pressed(KeyCode::Enter) || controls.pressed(action::INTERACT) {
            chosen = Some(if self.yes { Choice::Yes } else { Choice::No });
        }

        if controls.pressed(action::MENU) || is_key_pressed(KeyCode::Escape) {
            chosen = Some(Choice::Back);
        }

        let Some(choice) = chosen else {
            return Action::Stay;
        };

        // The next question is marked on `No` again.
        self.yes = false;
        gui.play(if choice == Choice::Yes {
            ui::CONFIRM
        } else {
            ui::CANCEL
        });

        menu.choose(choice)
    }

    /// The buttons standing in the menu's room.
    fn room(&self, labels: &Font, gui: &mut Gui<'_>, shell: &Shell, menu: &Menu) -> Vec<Button> {
        let size = gui::size();
        // The room is as wide as the original's view, centred.
        let left = (size.x - 1280.0) * 0.5;
        let spot = |x: f32, y: f32| vec2(left + x * ROOM, y * ROOM);
        let english = shell.settings.language() == "english";

        gui.sprite(
            LOGO_SPRITE,
            0,
            vec2(size.x * 0.5, LOGO_AT.y),
            LOGO_SCALE,
            WHITE,
        );
        gui.text(
            Face::Plain,
            GAME_VERSION,
            vec2(size.x - 8.0 + 18.0, 30.0 + 18.0),
            1.0,
            Align::Right,
            WHITE,
        );

        // Where each stands, its picture, and the text where the picture's English
        // one does not do: ours, or the language's.
        let named = |key: &'static str| (!english).then_some(Label::Game(key));
        let buttons: Vec<(Choice, Vec2, &str, Option<Label>)> = match menu.screen {
            // In the order of `MAIN`, which is the order walked.
            Screen::Main => vec![
                (
                    Choice::Play,
                    spot(60.0, 24.0),
                    GREEN_BUTTON,
                    named("uiPlay"),
                ),
                (
                    Choice::Extras,
                    spot(60.0, 56.0),
                    YELLOW_BUTTON,
                    named("uiExtras"),
                ),
                (
                    Choice::Roadmap,
                    spot(60.0, 84.0),
                    ROADMAP_BUTTON,
                    named("uiRoadmap"),
                ),
                (
                    Choice::Community,
                    spot(60.0, 110.0),
                    COMMUNITY_BUTTON,
                    named("uiCommunity"),
                ),
                (
                    Choice::Credits,
                    spot(60.0, 136.0),
                    CREDITS_BUTTON,
                    named("uiCredits"),
                ),
                (
                    Choice::Options,
                    spot(36.0, 162.0),
                    OPTIONS_BUTTON,
                    named("uiConfig"),
                ),
                (Choice::Exit, spot(94.0, 162.0), RED_BUTTON, named("uiExit")),
                (
                    Choice::Coop,
                    spot(260.0, 162.0),
                    YELLOW_BUTTON,
                    Some(Label::Ours("coop")),
                ),
            ],
            Screen::Coop => vec![
                (
                    Choice::Host,
                    spot(60.0, 24.0),
                    YELLOW_BUTTON,
                    Some(Label::Ours("host")),
                ),
                (
                    Choice::Join,
                    spot(60.0, 56.0),
                    YELLOW_BUTTON,
                    Some(Label::Ours("join")),
                ),
                (
                    Choice::SameScreen,
                    spot(60.0, 84.0),
                    YELLOW_BUTTON,
                    Some(Label::Ours("same screen")),
                ),
                (
                    Choice::Back,
                    spot(94.0, 162.0),
                    RED_BUTTON,
                    Some(Label::Ours("back")),
                ),
            ],
            _ => vec![
                (
                    Choice::Paste,
                    spot(60.0, 56.0),
                    YELLOW_BUTTON,
                    Some(Label::Ours("paste")),
                ),
                (
                    Choice::Connect,
                    spot(60.0, 84.0),
                    YELLOW_BUTTON,
                    Some(Label::Ours("connect")),
                ),
                (
                    Choice::Back,
                    spot(94.0, 162.0),
                    RED_BUTTON,
                    Some(Label::Ours("back")),
                ),
            ],
        };

        if menu.screen == Screen::Join {
            let code = match menu.code.get(..SHOWN_CODE) {
                Some(start) => format!("{start}..."),
                None if menu.code.is_empty() => "copy the code, then paste".to_owned(),
                None => menu.code.clone(),
            };

            gui.text(
                Face::Menu,
                &code,
                spot(60.0, 28.0),
                1.0,
                Align::Centre,
                WHITE,
            );
        }

        buttons
            .into_iter()
            .map(|(choice, at, sprite, label)| {
                let (picture, origin) = gui.measure(sprite);
                let area = Rect::new(
                    at.x - origin.x * ROOM,
                    at.y - origin.y * ROOM,
                    picture.x * ROOM,
                    picture.y * ROOM,
                );
                let frame = if label.is_some() {
                    BLANK_FRAME
                } else {
                    ENGLISH_FRAME
                };

                gui.sprite(sprite, frame, at, ROOM, WHITE);

                let colours = match sprite {
                    GREEN_BUTTON => GREEN_LABEL,
                    RED_BUTTON => RED_LABEL,
                    _ => LABEL,
                };
                let text = at + vec2(5.0, -2.0) * ROOM;

                match label {
                    Some(Label::Ours(label)) => {
                        let unit = gui::unit();
                        let scale = if label.len() > 6 { 2.0 } else { LABEL_SCALE } * unit;

                        for (shift, colour) in [2.0, -2.0, 0.0].into_iter().zip(colours) {
                            labels.draw(label, (text + vec2(0.0, shift)) * unit, scale, colour);
                        }
                    }
                    Some(Label::Game(key)) => {
                        button_text(gui, shell, sprite, key, text, colours);
                    }
                    None => {}
                }

                Button { choice, area }
            })
            .collect()
    }

    /// `uiSaveSelect`: the slots, newest first, and one more for a new game.
    fn saves(&mut self, gui: &mut Gui<'_>, shell: &Shell, slots: &[SlotInfo]) -> Vec<Button> {
        let strings = &shell.strings;
        let screen = lui::screen();

        gui.rect(screen, faded(BLACK, 0.8));
        gui.text(
            Face::Menu,
            strings.get("uiSelectSave"),
            vec2(screen.w * 0.5, 20.0 + 24.0),
            2.0,
            Align::Centre,
            CHALK,
        );

        let panel = lui::place(
            screen,
            vec2(MIDDLE, START),
            vec2(0.0, 80.0),
            screen.size() - 200.0,
        );

        gui.nine(lui::BOX_SPRITE, 4, panel, WHITE);

        let height = (slots.len() + 1) as f32 * (ROW + ROW_GAP) + ROW_GAP;
        let wheel = mouse_wheel().1;

        if wheel != 0.0 {
            self.scroll -= wheel.signum() * SCROLL_STEP;
        }

        // The marked slot is kept on the panel.
        if input::menu().steps_at_all() {
            let top = SLOT_ROW * self.selected.min(slots.len()) as f32;

            self.scroll = self.scroll.clamp(top + SLOT_ROW + ROW_GAP - panel.h, top);
        }

        self.scroll = self.scroll.clamp(0.0, (height - panel.h).max(0.0));

        let mut buttons = Vec::new();
        let row_at = |place: usize, width: f32| {
            let top = (ROW + ROW_GAP) * place as f32 + ROW_GAP - self.scroll;

            lui::place(panel, vec2(MIDDLE, START), vec2(0.0, top), vec2(width, ROW))
        };
        let inside = |row: Rect| row.y >= panel.y && row.bottom() <= panel.bottom();

        for (place, slot) in slots.iter().enumerate() {
            let row = row_at(place, panel.w - 20.0);

            if !inside(row) {
                continue;
            }

            gui.nine(lui::BOX_SPRITE, 5, row, WHITE);
            // The character as a new one looks; costumes are not drawn yet.
            gui.sprite(
                PLAYER_SPRITE,
                0,
                vec2(row.x + 55.0, row.center().y + 17.0),
                2.5,
                WHITE,
            );

            let name = strings.get(match slot.mode {
                1 => "uiSingleIslandName",
                2 => "uiSpeedRunName",
                3 => "uiHardModeName",
                _ => "uiClassicName",
            });
            let colour = if slot.cheats {
                Color::from_rgba(255, 155, 70, 255)
            } else if !slot.pure {
                Color::from_rgba(125, 79, 255, 255)
            } else {
                CHALK
            };
            let seconds = slot.playtime / 60;
            let time = format!(
                "T{:02}:{:02}:{:02}",
                seconds / 3600,
                seconds / 60 % 60,
                seconds % 60
            );
            let middle = row.center().y;
            let text = |gui: &mut Gui<'_>, text: &str, x: f32, align: Align, colour: Color| {
                gui.text(Face::Menu, text, vec2(x, middle), 1.25, align, colour);
            };

            text(gui, name, row.x + 100.0, Align::Left, colour);
            text(
                gui,
                &format!("{} {}", strings.get("uiLevel"), slot.level),
                row.x + 300.0,
                Align::Left,
                CHALK,
            );
            text(gui, &time, row.x + 500.0, Align::Left, CHALK);
            text(
                gui,
                &format!("C{}", strings.number(slot.coins)),
                row.right() - 245.0,
                Align::Right,
                CHALK,
            );

            let play = lui::place(row, vec2(END, MIDDLE), vec2(-110.0, 0.0), vec2(120.0, 60.0));

            lui::button(gui, play, strings.get("uiPlay"), 2, 1.25, true);
            buttons.push(Button {
                choice: Choice::Slot(place),
                area: play,
            });

            let delete = lui::place(row, vec2(END, MIDDLE), vec2(-20.0, 0.0), DELETE_SIZE);

            lui::button(gui, delete, "R", 0, 2.0, true);
            buttons.push(Button {
                choice: Choice::Delete(place),
                area: delete,
            });
        }

        let new = row_at(slots.len(), panel.w - 500.0);

        if inside(new) {
            lui::button(gui, new, "+", 2, 3.0, true);
            buttons.push(Button {
                choice: Choice::New,
                area: new,
            });
        }

        buttons
    }
}

fn draw_backdrop(gui: &mut Gui<'_>) {
    let size = gui::size();
    let (picture, _) = gui.measure(BACKGROUND_SPRITE);
    let scale = (size / picture.max(Vec2::ONE)).max_element();

    clear_background(BLACK);
    gui.sprite(
        BACKGROUND_SPRITE,
        0,
        (size - picture * scale) * 0.5,
        scale,
        WHITE,
    );
}

/// A main menu button's text in a language other than English.
fn button_text(
    gui: &mut Gui<'_>,
    shell: &Shell,
    sprite: &str,
    key: &str,
    at: Vec2,
    colours: [Color; 3],
) {
    let language = shell.settings.language();
    let play = sprite == GREEN_BUTTON;
    let mut scale: f32 = 1.0 / if play { 1.5 } else { 2.0 };

    match language {
        "russian" | "german" => scale -= 0.2,
        "thai" if sprite == RED_BUTTON => scale -= 0.2,
        "french" => scale -= 0.1,
        _ => {}
    }

    // Japanese, Chinese and Thai fonts sit a pixel of the room higher.
    let drop = match language {
        "japanese" | "chinese" | "chinese_traditional" | "thai" => 2.0,
        "korean" | "german" | "russian" => 1.0,
        _ => 0.0,
    };
    let face = if gui.western() {
        Face::Outlined
    } else {
        Face::Menu
    };
    let shifts = if play {
        [-0.66, 0.67, 0.0]
    } else {
        [-0.5, 0.5, 0.0]
    };

    for (shift, colour) in shifts.into_iter().zip(colours) {
        gui.text(
            face,
            shell.strings.get(key),
            at + vec2(0.0, (shift + drop) * ROOM),
            scale * ROOM,
            Align::Centre,
            colour,
        );
    }
}

/// The original's pulsing frame around the chosen button.
fn cursor(gui: &mut Gui<'_>, area: Rect) {
    let grown = wave(1.0, 1.1, 0.6, get_time());
    let size = area.size() * grown;
    let corner = area.center() - size * 0.5;

    gui.nine(
        CURSOR_SPRITE,
        0,
        Rect::new(corner.x, corner.y, size.x, size.y),
        WHITE,
    );
}

/// Command+V or Control+V.
fn pasted_by_keys() -> bool {
    let modifier = [
        KeyCode::LeftSuper,
        KeyCode::RightSuper,
        KeyCode::LeftControl,
        KeyCode::RightControl,
    ]
    .into_iter()
    .any(is_key_down);

    modifier && is_key_pressed(KeyCode::V)
}
