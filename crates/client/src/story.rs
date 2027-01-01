//! What of the story is seen: dialogue boxes, what hangs over people, the museum's
//! shelves, feat toasts, the players' looks and the screens of all of these.

use std::collections::VecDeque;

use forager_protocol::MenuAction;

use crate::gui::Gui;
use crate::session::Told;
use crate::strings::Strings;

pub use self::feats::FeatList;

use self::toast::Toast;

pub mod feats;
mod toast;

#[derive(Default)]
pub struct StoryUi {
    toasts: VecDeque<u8>,
    toast: Option<Toast>,
}

impl StoryUi {
    /// Takes in what happened.
    pub fn hear(&mut self, told: Vec<Told>) {
        for told in told {
            match told {
                Told::Feat(id) => self.toasts.push_back(id),
            }
        }
    }

    /// Draws the boxes and takes their presses; says what to tell the world, and
    /// for whom.
    pub fn talk(&mut self) -> Vec<(usize, MenuAction)> {
        Vec::new()
    }

    /// The feat toasts, one at a time.
    pub fn toasts(&mut self, gui: &mut Gui<'_>, strings: &Strings, elapsed: f32) {
        if self.toast.is_none() {
            self.toast = self.toasts.pop_front().map(Toast::new);
        }

        if let Some(toast) = &mut self.toast
            && !toast.draw(gui, strings, elapsed)
        {
            self.toast = None;
        }
    }
}
