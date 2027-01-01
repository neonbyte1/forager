//! The window: the main menu, and the game behind it.

use std::path::{Path, PathBuf};
use std::thread;

use anyhow::{Context, Result, anyhow, ensure};
use forager_assets::Assets;
use forager_net::Reach;
use forager_save::config::{Secret, option};
use forager_server::{SlotInfo, delete_slot, layouts, new_progress_slot, new_slot, slots};
use macroquad::prelude::*;

pub use crate::launch::{Request, SlotChoice};

use crate::audio::{Audio, music::track};
use crate::clipboard::Clipboard;
use crate::game::Left;
use crate::gui::Gui;
use crate::input::Input;
use crate::launch::launch;
use crate::menu::{Action, Menu, Mode, new_game};
use crate::menu_view::{Loading, MenuView};
use crate::options::InputSelect;
use crate::settings::Settings;
use crate::strings::Strings;
use forager_sim::Leniency;

mod atmosphere;
mod audio;
mod boon_panel;
mod camera;
mod clipboard;
mod combat;
mod craft_panel;
mod credits;
mod details;
mod effects;
mod extras;
mod font;
mod game;
mod ground;
mod gui;
mod held;
mod hotbar;
mod hud;
mod icons;
mod input;
mod interact;
mod intro;
mod launch;
mod lighting;
mod living;
mod logos;
mod lui;
mod machines;
mod marks;
mod menu;
mod menu_view;
mod options;
mod panels;
mod pinned;
mod placement;
mod player_menu;
mod popups;
mod ranges;
mod scenery;
mod session;
mod settings;
mod sights;
mod skill_grid;
mod socket_panel;
mod soundscape;
mod sprite;
mod status;
mod story;
mod strings;
mod voidland;

const WINDOW_TITLE: &str = "forager-rs";
const FAILURE_EXIT_CODE: i32 = 1;
const WINDOW_SIZE: (i32, i32) = (1280, 720);

pub struct Config {
    pub assets: Assets,
    /// The `data.win` behind `assets`, which players compare.
    pub data: PathBuf,
    /// The original game's save folder, if there is one.
    pub saves: Option<PathBuf>,
    /// Where progress is kept.
    pub progress: PathBuf,
    pub reach: Reach,
    /// Starts this right away, without the menu, and ends with it.
    pub request: Option<Request>,
}

/// What lasts from screen to screen: the options, and what follows from them.
struct Shell {
    settings: Settings,
    strings: Strings,
    input: Input,
    audio: Audio,
    clipboard: Clipboard,
    /// The language the texts are in, and whether the window fills the screen.
    language: String,
    fullscreen: bool,
}

impl Shell {
    /// The start of a frame: reads the devices and puts the options into effect.
    /// `owner` is the local player whose screen is open, and `pointer` whether
    /// that screen is one a pad moves a cursor over.
    fn frame(&mut self, players: usize, owner: usize, pointer: bool) {
        let plugged = self
            .input
            .poll(&self.settings, players, owner, pointer, get_frame_time());

        // `WorldControl`'s system event: a pad that turns up is taken, and the
        // keyboard once the last is gone.
        if plugged.found && !self.settings.controller() {
            self.settings.config.set_number(option::INPUT, 1.0);
        } else if plugged.lost && self.input.pads() == 0 {
            self.settings.config.set_number(option::INPUT, 0.0);
        }

        let fullscreen = self.settings.flag(option::FULLSCREEN);

        if fullscreen != self.fullscreen {
            self.fullscreen = fullscreen;
            set_fullscreen(fullscreen);
        }

        self.audio.set_volumes(self.settings.volumes());
        hud::set_bouncing(self.settings.flag(option::BOUNCE));
        self.strings.abbreviates = self.settings.secrets.on(Secret::NumberAbbreviations);
    }

    /// Puts the texts and the font into the language of the options.
    fn speak(&mut self, gui: &mut Gui<'_>) -> Result<()> {
        if self.language != self.settings.language() {
            self.language = self.settings.language().to_owned();
            self.strings = Strings::load(gui.assets, &self.language)?;
        }

        gui.speak(&self.language)
    }
}

/// Opens the window and runs until the player quits.
pub fn run(config: Config) {
    // Read before the window, which the vertical sync is chosen for.
    let settings = Settings::load(&config.progress, config.saves.as_deref());
    // macroquad's entry point cannot return a value, so failures are reported here.
    let window = Conf {
        window_title: WINDOW_TITLE.to_owned(),
        window_width: WINDOW_SIZE.0,
        window_height: WINDOW_SIZE.1,
        fullscreen: settings.flag(option::FULLSCREEN),
        platform: macroquad::miniquad::conf::Platform {
            swap_interval: Some(i32::from(settings.flag(option::VSYNC))),
            ..Default::default()
        },
        ..Conf::default()
    };

    macroquad::Window::from_config(window, async move {
        if let Err(error) = app(config, settings).await {
            eprintln!("Error: {error:#}");
            std::process::exit(FAILURE_EXIT_CODE);
        }
    });
}

async fn app(config: Config, settings: Settings) -> Result<()> {
    let Config {
        mut assets,
        data,
        saves,
        progress,
        reach,
        mut request,
    } = config;
    let direct = request.is_some();
    let loading_screen = Loading::load(&mut assets)?;
    let language = settings.language().to_owned();
    let mut shell = Shell {
        strings: Strings::load(&assets, &language)?,
        input: Input::new(),
        audio: Audio::load(&assets, settings.volumes()),
        clipboard: Clipboard::new(),
        language,
        fullscreen: settings.flag(option::FULLSCREEN),
        settings,
    };
    let mut menu = Menu {
        feats: shell.settings.config.total_feats.max(0.0) as u32,
        ..Menu::default()
    };
    // The logos come once, before anything is asked.
    let mut opening = !direct;
    // `objInputSelect` asks at the start, when there is a pad to choose.
    let mut select = (!direct && shell.input.pads() > 0).then(InputSelect::default);

    // Closing the window must not skip saving.
    prevent_quit();

    loop {
        let wanted = match request.take() {
            Some(wanted) => wanted,
            None if direct => return Ok(()),
            None => {
                let mut available = slots(saves.as_deref(), &progress);
                let mut gui = Gui::new(&mut assets)?;

                shell.speak(&mut gui)?;

                if std::mem::take(&mut opening) && !logos::show(&mut gui, &mut shell).await? {
                    return Ok(());
                }

                shell.audio.music_of(&track::MENU);

                if let Some(mut asked) = select.take() {
                    loop {
                        shell.frame(1, 0, false);

                        let open = asked.frame(&mut gui, &mut shell, get_frame_time());

                        hear(&mut gui, &mut shell);
                        next_frame().await;

                        if is_quit_requested() {
                            return Ok(());
                        }

                        if !open {
                            break;
                        }
                    }
                }

                let mut view = MenuView::default();
                let chosen = loop {
                    let Some(chosen) = choose(
                        &loading_screen,
                        &mut gui,
                        &mut shell,
                        &mut menu,
                        &mut view,
                        &available,
                    )
                    .await?
                    else {
                        return Ok(());
                    };
                    let Chosen::Delete(slot) = chosen else {
                        break chosen;
                    };

                    if let Some(slot) = available.get(slot)
                        && let Err(error) = delete_slot(slot)
                    {
                        eprintln!("Error: {error}");
                        menu.message = Some(error.to_string());
                    }

                    available = slots(saves.as_deref(), &progress);
                };

                match chosen {
                    Chosen::Play(wanted) => wanted,
                    Chosen::New { mode, game } => {
                        shell.audio.music(track::NEW_GAME);

                        match begin(saves.as_deref(), &progress, new_game(game), &assets) {
                            Ok(choice) => request_of(mode, choice),
                            Err(error) => {
                                eprintln!("Error: {error:#}");
                                menu.message = Some(format!("{error:#}"));

                                continue;
                            }
                        }
                    }
                    // Taken care of above.
                    Chosen::Delete(_) => continue,
                }
            }
        };
        let again = wanted.clone();
        let path = data.clone();
        let loading = thread::spawn(move || {
            let session = launch(wanted, &path, reach, &assets);

            (session, assets)
        });

        while !loading.is_finished() {
            shell.audio.update(get_frame_time());
            loading_screen.draw();
            next_frame().await;
        }

        let (session, returned) = loading.join().map_err(|_| anyhow!("loading crashed"))?;

        assets = returned;

        let outcome = match session {
            Ok(mut session) => {
                session.set_leniency(Leniency {
                    animals: shell.settings.secrets.on(Secret::InvulnerableAnimals),
                    bridges: shell.settings.secrets.on(Secret::InvulnerableBridges),
                });

                game::run(&mut assets, &mut shell, session).await
            }
            Err(error) => Err(error),
        };

        shell.settings.keep();

        match outcome {
            Ok(Left::Quit) => return Ok(()),
            Ok(Left::ToMenu) => {}
            Ok(Left::Reload) => request = Some(again),
            Err(error) if direct => return Err(error),
            Err(error) => {
                eprintln!("Error: {error:#}");
                menu.message = Some(format!("{error:#}"));
            }
        }
    }
}

/// Plays what the screens drawn want heard, and fades the music on.
fn hear(gui: &mut Gui<'_>, shell: &mut Shell) {
    let now = get_time();

    for cue in gui.take_sounds() {
        shell.audio.play(&cue, now);
    }

    shell.audio.update(get_frame_time());
}

/// What the menu led to.
enum Chosen {
    Play(Request),
    New { mode: Mode, game: (u8, bool) },
    Delete(usize),
}

/// Makes a new game in a folder of its own below the progress.
fn begin(
    saves: Option<&Path>,
    progress: &Path,
    game: forager_server::NewGame,
    assets: &Assets,
) -> Result<SlotChoice> {
    ensure!(
        layouts(assets).is_some(),
        "the game's data.txt cannot be read"
    );

    let folder = new_progress_slot(saves, progress).context("every save slot is taken")?;

    new_slot(&folder, game, assets).context("making the new game")?;

    let name = folder.file_name().context("a slot has a name")?;
    // The original's folder of that number holds nothing, so the new one loads.
    let source = saves.map_or_else(|| progress.join("no-originals"), Path::to_path_buf);

    Ok(SlotChoice {
        source: source.join(name),
        save_to: Some(folder),
    })
}

fn request_of(mode: Mode, choice: SlotChoice) -> Request {
    match mode {
        Mode::Solo => Request::Solo(choice),
        Mode::Host => Request::Host(choice),
        Mode::SameScreen => Request::SameScreen(choice),
    }
}

/// Shows the menu until something is to be played or deleted, or `None` to quit.
async fn choose(
    loading: &Loading,
    gui: &mut Gui<'_>,
    shell: &mut Shell,
    menu: &mut Menu,
    view: &mut MenuView,
    available: &[SlotInfo],
) -> Result<Option<Chosen>> {
    loop {
        if is_quit_requested() {
            shell.settings.keep();

            return Ok(None);
        }

        shell.frame(1, 0, false);
        shell.speak(gui)?;

        let action = view.frame(&loading.font, gui, shell, menu, available);

        hear(gui, shell);
        next_frame().await;

        match action {
            Action::Stay
            | Action::Options
            | Action::Credits
            | Action::Extras
            | Action::Roadmap
            | Action::Community => {}
            Action::Quit => return Ok(None),
            Action::Paste => menu.paste(&shell.clipboard.text()),
            Action::Connect(code) => return Ok(Some(Chosen::Play(Request::Join(code)))),
            Action::Delete(slot) => return Ok(Some(Chosen::Delete(slot))),
            Action::New { mode, game } => {
                menu.screen = menu::Screen::Slots(mode);

                return Ok(Some(Chosen::New { mode, game }));
            }
            Action::Start { mode, slot } => {
                if let Some(slot) = available.get(slot) {
                    let choice = SlotChoice {
                        source: slot.source.clone(),
                        save_to: Some(slot.progress.clone()),
                    };

                    return Ok(Some(Chosen::Play(request_of(mode, choice))));
                }
            }
        }
    }
}
