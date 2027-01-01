//! What the menu shows and where each choice leads, without drawing or input.

use forager_server::NewGame;

/// What a game is started for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Solo,
    Host,
    SameScreen,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Main,
    Coop,
    Slots(Mode),
    /// A new game: the kinds of game, and the one looked at.
    NewGame {
        mode: Mode,
        picked: Option<u8>,
        cheats: bool,
    },
    Join,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Play,
    Coop,
    Exit,
    Host,
    Join,
    SameScreen,
    /// By position in the list of slots.
    Slot(usize),
    New,
    /// A kind of game, as `GameMode` numbers them.
    Kind(u8),
    Cheats,
    Begin,
    Paste,
    Connect,
    Back,
    Options,
    Credits,
    Extras,
    Roadmap,
    Community,
    /// A slot's delete button, and the answers to its question.
    Delete(usize),
    Yes,
    No,
}

/// What the program should do next.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Stay,
    Quit,
    Paste,
    Start {
        mode: Mode,
        slot: usize,
    },
    New {
        mode: Mode,
        game: (u8, bool),
    },
    Connect(String),
    Options,
    Credits,
    Extras,
    Roadmap,
    Community,
    /// By position in the list of slots.
    Delete(usize),
}

/// The way a controller or the keys step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Up,
    Down,
    Left,
    Right,
}

/// The main menu's buttons in the order `objMainMenuControl` walks them, with ours
/// where the original has its modding button.
pub const MAIN: [Choice; 8] = [
    Choice::Play,
    Choice::Extras,
    Choice::Roadmap,
    Choice::Community,
    Choice::Credits,
    Choice::Options,
    Choice::Exit,
    Choice::Coop,
];

/// The classic game, which is always open.
const CLASSIC: u8 = 0;
/// The kind of game that, like the classic, can have cheats.
const HARD: u8 = 3;
/// Feats that open the other kinds: `ceil(4 ^ 1.8)`.
const FEATS_TO_UNLOCK: u32 = 13;

#[derive(Default)]
pub struct Menu {
    pub screen: Screen,
    /// The join code as pasted.
    pub code: String,
    /// Why the last attempt to start failed.
    pub message: Option<String>,
    /// The feats earned in the original.
    pub feats: u32,
    /// The slot asked about before it is deleted.
    pub deleting: Option<usize>,
}

impl Menu {
    /// Whether a kind of game can be chosen.
    pub const fn open(&self, kind: u8) -> bool {
        kind == CLASSIC || self.feats >= FEATS_TO_UNLOCK
    }

    /// Whether the kind looked at offers cheats.
    pub fn offers_cheats(&self) -> bool {
        matches!(
            self.screen,
            Screen::NewGame {
                picked: Some(CLASSIC | HARD),
                ..
            }
        )
    }

    /// Where a step leads from the button at `at` of the `count` walked on this
    /// screen.
    pub fn walk(&self, at: usize, count: usize, step: Step) -> usize {
        let Some(last) = count.checked_sub(1) else {
            return 0;
        };
        let at = at.min(last);
        let back = if at == 0 { last } else { at - 1 };
        let on = if at == last { 0 } else { at + 1 };

        match (&self.screen, step) {
            // Going down passes the last button by, which is reached from the one
            // before it sideways or by going up from the first.
            (Screen::Main, Step::Down) => {
                if at + 1 < last {
                    at + 1
                } else {
                    0
                }
            }
            (Screen::Main, Step::Left | Step::Right) => {
                if at == last {
                    back
                } else if at + 1 == last {
                    last
                } else {
                    at
                }
            }
            // The slots and the buttons under a picked kind stand in a column, the
            // kinds in a row.
            (
                Screen::Slots(_)
                | Screen::NewGame {
                    picked: Some(_), ..
                },
                Step::Left | Step::Right,
            )
            | (Screen::NewGame { picked: None, .. }, Step::Up | Step::Down) => at,
            (_, Step::Up | Step::Left) => back,
            (_, Step::Down | Step::Right) => on,
        }
    }

    pub fn choose(&mut self, choice: Choice) -> Action {
        self.message = None;

        // Nothing else is chosen while the question stands.
        if let Some(slot) = self.deleting {
            if matches!(choice, Choice::Yes | Choice::No | Choice::Back) {
                self.deleting = None;
            }

            return if choice == Choice::Yes {
                Action::Delete(slot)
            } else {
                Action::Stay
            };
        }

        match choice {
            Choice::Play => self.screen = Screen::Slots(Mode::Solo),
            Choice::Coop => self.screen = Screen::Coop,
            Choice::Exit => return Action::Quit,
            Choice::Host => self.screen = Screen::Slots(Mode::Host),
            Choice::SameScreen => self.screen = Screen::Slots(Mode::SameScreen),
            Choice::Join => self.screen = Screen::Join,
            Choice::Slot(slot) => {
                if let Screen::Slots(mode) = self.screen {
                    return Action::Start { mode, slot };
                }
            }
            Choice::New => {
                if let Screen::Slots(mode) = self.screen {
                    self.screen = Screen::NewGame {
                        mode,
                        picked: None,
                        cheats: false,
                    };
                }
            }
            Choice::Kind(kind) => {
                let open = self.open(kind);

                if let Screen::NewGame { picked, cheats, .. } = &mut self.screen
                    && picked.is_none()
                    && open
                {
                    *picked = Some(kind);
                    *cheats = false;
                }
            }
            Choice::Cheats => {
                let offered = self.offers_cheats();

                if let Screen::NewGame { cheats, .. } = &mut self.screen {
                    *cheats = offered && !*cheats;
                }
            }
            Choice::Begin => {
                if let Screen::NewGame {
                    mode,
                    picked: Some(kind),
                    cheats,
                } = self.screen
                {
                    return Action::New {
                        mode,
                        game: (kind, cheats),
                    };
                }
            }
            Choice::Paste => return Action::Paste,
            Choice::Connect => {
                if self.code.is_empty() {
                    self.message = Some("paste the host's join code first".to_owned());
                } else {
                    return Action::Connect(self.code.clone());
                }
            }
            Choice::Back => return self.back(),
            Choice::Options => return Action::Options,
            Choice::Credits => return Action::Credits,
            Choice::Extras => return Action::Extras,
            Choice::Roadmap => return Action::Roadmap,
            Choice::Community => return Action::Community,
            Choice::Delete(slot) => {
                if matches!(self.screen, Screen::Slots(_)) {
                    self.deleting = Some(slot);
                }
            }
            Choice::Yes | Choice::No => {}
        }

        Action::Stay
    }

    /// One level up. Stays on the main menu, so that pressing Esc once too often
    /// does not close the game.
    pub fn back(&mut self) -> Action {
        self.message = None;

        if self.deleting.take().is_some() {
            return Action::Stay;
        }

        self.screen = match self.screen {
            Screen::Main | Screen::Coop | Screen::Slots(Mode::Solo) => Screen::Main,
            Screen::NewGame {
                mode,
                picked: Some(_),
                ..
            } => Screen::NewGame {
                mode,
                picked: None,
                cheats: false,
            },
            Screen::NewGame { mode, .. } => Screen::Slots(mode),
            Screen::Slots(_) | Screen::Join => Screen::Coop,
        };

        Action::Stay
    }

    /// Takes over clipboard text. A join code has no spaces or line breaks.
    pub fn paste(&mut self, text: &str) {
        self.code = text.chars().filter(char::is_ascii_alphanumeric).collect();
        self.message = self
            .code
            .is_empty()
            .then(|| "the clipboard holds no join code".to_owned());
    }
}

/// What a new game is made with.
pub const fn new_game((mode, cheats): (u8, bool)) -> NewGame {
    NewGame { mode, cheats }
}

#[cfg(test)]
mod tests;
