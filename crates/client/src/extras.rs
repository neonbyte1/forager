//! `objExtras`: the bonus pictures and music that completed feats unlock, with the
//! galleries they open and the jukebox.

use std::process::Command;

use macroquad::prelude::*;

use crate::Shell;
use crate::audio::{music::track, ui};
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::{CHALK, elastic};
use crate::input::{self, action};
use crate::lui;
use crate::marks::skins::SKINS;

const TILES: usize = 12;
/// A tile asks for this power of its number in feats, rounded up.
const UNLOCK_GROWTH: f64 = 1.8;
const COLUMNS: usize = 3;
const COLUMN_STEP: f32 = 380.0;
const ROW_STEP: f32 = 300.0;
const FIRST_ROW: f32 = 200.0;
const HALF_TILE: Vec2 = Vec2::new(180.0, 100.0);
const HEADER: f32 = 60.0;
const TILE_SPRITE: &str = "sprExtras";
const BAR_SPRITE: &str = "sprExtraBar";
const BAR_WIDTH: f32 = 360.0;
const ARROW_SPRITE: &str = "sprArrowSmall";
const STORY: &str = "sprExtrasStory";
const COLORING_BOOK: &str = "sprExtrasColoringBook";
/// The tiles that open pictures, and the jukebox's.
const GALLERIES: [(usize, &str); 5] = [
    (0, STORY),
    (2, "sprExtrasComic1"),
    (7, "sprExtrasConceptArt"),
    (8, "sprExtrasComic2"),
    (9, COLORING_BOOK),
];
const JUKEBOX: usize = 5;
const DROIDS: usize = 10;
/// The tiles that open a web page; the coloring book opens one besides its
/// pictures.
const PAGES: [(usize, &str); 4] = [
    (1, "https://forager.nolt.io/"),
    (4, "https://theyetee.com/collections/forager"),
    (9, "http://bit.ly/ForagerColoringBook"),
    (11, "http://bit.ly/ForagerPrototypes"),
];
/// `objDroidGallery`: three columns of droids, their spacing and size.
const DROID_ROWS: usize = SKINS.len().div_ceil(COLUMNS);
const DROID_ROW: f32 = 400.0;
const DROID_RAISE: f32 = 100.0;
const DROID_SCALE: f32 = 5.0;
const DROID_NAME_ASIDE: f32 = 15.0;
const DROID_NAME_SCALE: f32 = 2.0;
/// Frames of a droid's picture a second.
const DROID_FRAMES: f64 = 9.0;
/// How far the wheel and a held direction move the droids, and how far they go.
const DROID_WHEEL: f32 = 50.0;
const DROID_STEP: f32 = 25.0;
const DROID_LOWEST: f32 = -130.0 * SKINS.len() as f32;
const DROID_HIGHEST: f32 = 100.0;
/// The share of the way to its target the list goes in each sixtieth.
const DROID_GLIDE: f32 = 0.1;
const TICKS_PER_SECOND: f32 = 60.0;
const ELASTIC_TICKS: f32 = 60.0;
/// `objMusicPlayer`'s list: each track and the key of its name, none for the frog.
const TRACKS: [(u16, Option<&str>); 15] = [
    (199, Some("museumBundle0")),
    (200, Some("museumBundle2")),
    (201, Some("museumBundle1")),
    (202, Some("museumBundle3")),
    (205, Some("itemName11")),
    (206, Some("dungeonName0")),
    (211, Some("dungeonName1")),
    (208, Some("dungeonName2")),
    (209, Some("dungeonName3")),
    (212, Some("boonName7")),
    (210, Some("dungeonName4")),
    (213, Some("museumBundle7")),
    (214, Some("itemName40")),
    (215, Some("uiCredits")),
    (207, None),
];
const FROG: &str = "hopfrog";
const PLAYING: Color = Color::from_rgba(35, 150, 235, 255);
const TRACK_STEP: f32 = 36.0;

#[derive(Clone, Copy)]
enum Open {
    Gallery {
        sprite: &'static str,
        page: usize,
    },
    Jukebox {
        row: usize,
    },
    /// Where the droids are and where they are gliding to, and their age in ticks.
    Droids {
        at: f32,
        target: f32,
        age: f32,
    },
}

/// A droid of the gallery: its sprite, name and colour.
struct Portrait {
    sprite: String,
    name: String,
    colour: Color,
}

#[derive(Default)]
pub struct Extras {
    chosen: usize,
    scroll: f32,
    open: Option<Open>,
    started: bool,
    /// The captions of the story's pictures, out of the player's program.
    captions: Vec<String>,
    droids: Vec<Portrait>,
}

/// `url_open`: hands the page to the system's browser, which is on its own from
/// then on.
pub fn open_page(page: &str) {
    let (program, lead): (&str, &[&str]) = if cfg!(target_os = "macos") {
        ("open", &[])
    } else if cfg!(target_os = "windows") {
        ("rundll32", &["url.dll,FileProtocolHandler"])
    } else {
        ("xdg-open", &[])
    };

    if let Err(error) = Command::new(program).args(lead).arg(page).spawn() {
        eprintln!("could not open {page}: {error}");
    }
}

/// The feats a tile asks for.
fn needed(tile: usize) -> u32 {
    (tile as f64 + 1.0).powf(UNLOCK_GROWTH).ceil() as u32
}

impl Extras {
    /// A frame of the screen; `false` once left.
    pub fn frame(&mut self, gui: &mut Gui<'_>, shell: &mut Shell) -> bool {
        if !self.started {
            self.started = true;
            self.captions = gui.assets.story_captions().unwrap_or_default();
        }

        let feats = shell.settings.config.total_feats.max(0.0) as u32;
        let leave = input::menu().pressed(action::MENU) || is_key_pressed(KeyCode::Escape);

        gui.rect(lui::screen(), faded(BLACK, 0.66));

        match self.open {
            Some(Open::Gallery { sprite, page }) => self.gallery(gui, shell, sprite, page),
            Some(Open::Jukebox { row }) => self.jukebox(gui, shell, row),
            Some(Open::Droids { at, target, age }) => self.gallery_of_droids(gui, at, target, age),
            None => self.tiles(gui, shell, feats),
        }

        if !leave {
            return true;
        }

        gui.play(ui::CANCEL);

        // Leaving a gallery or the jukebox leads back to the tiles.
        self.open.take().is_some()
    }

    fn tiles(&mut self, gui: &mut Gui<'_>, shell: &mut Shell, feats: u32) {
        let size = gui::size();
        let controls = input::menu();
        let before = self.chosen;

        // Sideways steps stay in their row, and the others in their column.
        for (action, across, down) in [
            (action::RIGHT, 1, 0),
            (action::LEFT, COLUMNS - 1, 0),
            (action::DOWN, 0, COLUMNS),
            (action::UP, 0, TILES - COLUMNS),
        ] {
            if controls.stepped(action) {
                let column = (self.chosen + across) % COLUMNS;

                self.chosen = (self.chosen / COLUMNS * COLUMNS + column + down) % TILES;
            }
        }

        // The keys bring the chosen row into view; the wheel scrolls freely.
        let shown = -((self.chosen / COLUMNS) as f32) * ROW_STEP;

        if self.chosen != before {
            self.scroll = shown;
        }

        let lowest = -((TILES / COLUMNS - 1) as f32) * ROW_STEP;

        self.scroll = (self.scroll + gui::take_scrolled()).clamp(lowest, 0.0);

        let mut opened = controls.pressed(action::INTERACT) || is_key_pressed(KeyCode::Enter);

        for tile in 0..TILES {
            let column = (tile % COLUMNS) as f32 - 1.0;
            let centre = vec2(
                size.x * 0.5 + column * COLUMN_STEP,
                size.y * 0.5 - FIRST_ROW + self.scroll + (tile / COLUMNS) as f32 * ROW_STEP,
            );
            let area = Rect::new(
                centre.x - HALF_TILE.x,
                centre.y - HALF_TILE.y,
                HALF_TILE.x * 2.0,
                HALF_TILE.y * 2.0,
            );
            let wanted = needed(tile);
            let unlocked = feats >= wanted;
            let frame = if unlocked { tile + 1 } else { 0 };

            if gui.point_at(area, ui::HOVER) {
                self.chosen = tile;
                opened |= gui::clicked();
            }

            gui.nine(lui::BOX_SPRITE, 5, area, WHITE);
            gui.sprite(TILE_SPRITE, frame, centre, 1.0, WHITE);

            let bar = centre + vec2(-HALF_TILE.x, 96.0);
            let filled = (feats.min(wanted) as f32 / wanted as f32) * BAR_WIDTH;

            gui.sprite(BAR_SPRITE, 0, bar, 1.0, WHITE);
            gui.part(
                BAR_SPRITE,
                1,
                Rect::new(0.0, 0.0, filled, 30.0),
                Rect::new(bar.x, bar.y, filled, 30.0),
                WHITE,
            );
            gui.text(
                Face::Plain,
                &format!("{}/{wanted}", feats.min(wanted)),
                centre + vec2(5.0, 120.0),
                1.0,
                Align::Centre,
                CHALK,
            );

            if self.chosen == tile {
                gui.nine("sprCursor", 0, area, WHITE);
            }
        }

        gui.rect(Rect::new(0.0, 0.0, size.x, HEADER), faded(BLACK, 0.5));
        gui.text(
            Face::Menu,
            shell.strings.get("extrasHeadline"),
            vec2(size.x * 0.5, 40.0),
            1.0,
            Align::Centre,
            WHITE,
        );

        if !opened || feats < needed(self.chosen) {
            return;
        }

        gui.play(ui::CONFIRM);

        if let Some(&(_, page)) = PAGES.iter().find(|&&(tile, _)| tile == self.chosen) {
            open_page(page);
        }

        if self.chosen == JUKEBOX {
            self.open = Some(Open::Jukebox { row: 0 });
        } else if self.chosen == DROIDS {
            self.load_droids(gui);
            self.open = Some(Open::Droids {
                at: 0.0,
                target: 0.0,
                age: 0.0,
            });
        } else if let Some(&(_, sprite)) = GALLERIES.iter().find(|&&(tile, _)| tile == self.chosen)
        {
            self.open = Some(Open::Gallery { sprite, page: 0 });
        }
    }

    fn load_droids(&mut self, gui: &Gui<'_>) {
        if !self.droids.is_empty() {
            return;
        }

        let mut names = gui.assets.droid_names().unwrap_or_default().into_iter();

        self.droids = SKINS
            .iter()
            .filter_map(|&(number, [red, green, blue])| {
                let name = names.next().unwrap_or_default();

                Some(Portrait {
                    sprite: gui.assets.sprite_at(number.into())?.to_owned(),
                    name,
                    colour: Color::from_rgba(red, green, blue, u8::MAX),
                })
            })
            .collect();
    }

    fn gallery_of_droids(&mut self, gui: &mut Gui<'_>, at: f32, target: f32, age: f32) {
        let size = gui::size();
        let controls = input::menu();
        let ticks = get_frame_time() * TICKS_PER_SECOND;
        let mut target = target
            + mouse_wheel().1.signum() * DROID_WHEEL * f32::from(u8::from(mouse_wheel().1 != 0.0))
            + gui::take_scrolled();

        if controls.down(action::UP) {
            target += DROID_STEP * ticks;
        }

        if controls.down(action::DOWN) {
            target -= DROID_STEP * ticks;
        }

        target = target.clamp(DROID_LOWEST, DROID_HIGHEST);

        let at = at + (target - at) * (1.0 - (1.0 - DROID_GLIDE).powf(ticks));
        let scale = elastic(0.0, 1.0, age, ELASTIC_TICKS);
        let frame = (get_time() * DROID_FRAMES) as usize;

        for (number, droid) in self.droids.iter().enumerate() {
            let column = (number / DROID_ROWS) as f32;
            let row = (number % DROID_ROWS) as f32;
            let centre = vec2(
                size.x / 6.0 - 10.0 + size.x / 3.0 * column,
                size.y * 0.5 - DROID_RAISE + row * DROID_ROW + at,
            );

            if centre.y < -DROID_ROW || centre.y > size.y + DROID_ROW {
                continue;
            }

            gui.sprite(&droid.sprite, frame, centre, scale * DROID_SCALE, WHITE);
            gui.text(
                Face::Plain,
                &droid.name,
                centre + vec2(DROID_NAME_ASIDE, 0.0),
                scale * DROID_NAME_SCALE,
                Align::Centre,
                droid.colour,
            );
        }

        self.open = Some(Open::Droids {
            at,
            target,
            age: age + ticks,
        });
    }

    fn gallery(&mut self, gui: &mut Gui<'_>, shell: &Shell, sprite: &'static str, page: usize) {
        let size = gui::size();
        let pages = gui.assets.frame_count(sprite).unwrap_or(1);
        let lift = if sprite == STORY { 60.0 } else { 0.0 };
        let (picture, _) = gui.measure(sprite);
        let centre = size * 0.5 - vec2(0.0, lift);
        let aside = (picture.x / 1.5).clamp(0.0, 550.0);
        let controls = input::menu();
        let mut turned =
            i32::from(controls.stepped(action::RIGHT)) - i32::from(controls.stepped(action::LEFT));

        gui.sprite(sprite, page, centre, 1.0, WHITE);

        for side in [-1.0_f32, 1.0] {
            let at = centre + vec2(side * aside, 0.0);

            gui.sprite_ext(ARROW_SPRITE, 0, at, vec2(side * 4.0, 4.0), 0.0, WHITE);

            if gui::clicked() && gui::hovering(Rect::new(at.x - 50.0, at.y - 50.0, 100.0, 100.0)) {
                turned = side as i32;
            }
        }

        if sprite == COLORING_BOOK {
            gui.rect(Rect::new(0.0, 0.0, size.x, 64.0), faded(BLACK, 0.5));
            gui.text(
                Face::Menu,
                &format!(
                    "{} bit.ly/ForagerColoringBook",
                    shell.strings.get("extrasPrintBook")
                ),
                vec2(size.x * 0.5, 38.0),
                2.0,
                Align::Centre,
                CHALK,
            );
        }

        if sprite == STORY
            && let Some(caption) = self.captions.get(page)
        {
            gui.text(
                Face::Menu,
                caption,
                vec2(size.x * 0.5, size.y * 0.5 + 240.0),
                1.0,
                Align::Centre,
                WHITE,
            );
        }

        gui.text(
            Face::Plain,
            &format!("{}/{pages}", page + 1),
            vec2(size.x * 0.5 + 10.0, size.y - 16.0),
            2.0,
            Align::Centre,
            CHALK,
        );

        let next = (page as i32 + turned).clamp(0, pages as i32 - 1) as usize;

        if next != page {
            gui.play(ui::SCROLL);
        }

        self.open = Some(Open::Gallery { sprite, page: next });
    }

    fn jukebox(&mut self, gui: &mut Gui<'_>, shell: &mut Shell, row: usize) {
        let size = gui::size();
        let controls = input::menu();
        let mut row = row;
        let mut chosen = controls.pressed(action::INTERACT) || is_key_pressed(KeyCode::Enter);

        if controls.stepped(action::DOWN) {
            row = (row + 1) % TRACKS.len();
            gui.play(ui::DIALOGUE);
        }

        if controls.stepped(action::UP) {
            row = (row + TRACKS.len() - 1) % TRACKS.len();
            gui.play(ui::DIALOGUE);
        }

        let top = (size.y - TRACKS.len() as f32 * TRACK_STEP) * 0.5;
        let playing = shell.audio.playing();

        for (place, &(number, key)) in TRACKS.iter().enumerate() {
            let y = top + place as f32 * TRACK_STEP;
            let area = Rect::new(size.x * 0.5 - 200.0, y, 400.0, TRACK_STEP);

            if gui.point_at(area, ui::HOVER) {
                row = place;
                chosen |= gui::clicked();
            }

            if row == place {
                gui.rect(area, faded(BLACK, 0.5));
            }

            gui.text(
                Face::Menu,
                key.map_or(FROG, |key| shell.strings.get(key)),
                area.center(),
                1.2,
                Align::Centre,
                if playing == Some(number) {
                    PLAYING
                } else {
                    CHALK
                },
            );
        }

        if chosen {
            gui.play(ui::CONFIRM);
            shell.audio.music(TRACKS[row].0);
        }

        self.open = Some(Open::Jukebox { row });
    }

    /// The menu's music comes back once the screen is left.
    pub fn leave(shell: &mut Shell) {
        shell.audio.music_of(&track::MENU);
    }
}
