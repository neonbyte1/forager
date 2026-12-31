//! What the menu shows and where each choice leads, without drawing or input.

use forager_server::SlotInfo;

/// What a slot is picked for.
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
    Paste,
    Connect,
    Back,
}

/// What the program should do next.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Stay,
    Quit,
    Paste,
    Start { mode: Mode, slot: usize },
    Connect(String),
}

#[derive(Default)]
pub struct Menu {
    pub screen: Screen,
    /// The join code as pasted.
    pub code: String,
    /// Why the last attempt to start failed.
    pub message: Option<String>,
}

impl Menu {
    pub fn choices(&self, slots: usize) -> Vec<Choice> {
        match self.screen {
            Screen::Main => vec![Choice::Play, Choice::Coop, Choice::Exit],
            Screen::Coop => vec![Choice::Host, Choice::Join, Choice::SameScreen, Choice::Back],
            Screen::Slots(_) => (0..slots).map(Choice::Slot).chain([Choice::Back]).collect(),
            Screen::Join => vec![Choice::Paste, Choice::Connect, Choice::Back],
        }
    }

    pub fn choose(&mut self, choice: Choice) -> Action {
        self.message = None;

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
            Choice::Paste => return Action::Paste,
            Choice::Connect => {
                if self.code.is_empty() {
                    self.message = Some("Paste the host's join code first".to_owned());
                } else {
                    return Action::Connect(self.code.clone());
                }
            }
            Choice::Back => return self.back(),
        }

        Action::Stay
    }

    /// One level up. Stays on the main menu, so that pressing Esc once too often
    /// does not close the game.
    pub fn back(&mut self) -> Action {
        self.message = None;
        self.screen = match self.screen {
            Screen::Main | Screen::Coop | Screen::Slots(Mode::Solo) => Screen::Main,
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
            .then(|| "The clipboard holds no join code".to_owned());
    }
}

/// A slot in one line, numbered from 1 as the game numbers them.
pub fn describe(slot: &SlotInfo) -> String {
    let continued = if slot.continued { "  continued" } else { "" };

    format!(
        "Level {}  {} coins  {} lands{continued}",
        slot.level, slot.coins, slot.lands
    )
}

#[cfg(test)]
mod tests;
