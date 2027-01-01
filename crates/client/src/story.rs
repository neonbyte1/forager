//! What of the story is seen: dialogue boxes, what hangs over people, the museum's
//! shelves, feat toasts, the players' looks and the screens of all of these.

use std::collections::VecDeque;

use forager_protocol::MenuAction;
use forager_sim::{Speech, World};

use crate::gui::Gui;
use crate::placement::Lens;
use crate::session::{Shown, Told};
use crate::strings::Strings;

pub use self::costume::Costume;
pub use self::feats::FeatList;
pub use self::sign::SignBox;
pub use self::wardrobe::Wardrobe;

use self::dialogue::Bubble;
use self::toast::Toast;

pub mod costume;
mod dialogue;
pub mod feats;
pub mod museum;
pub mod people;
pub mod sign;
mod toast;
pub mod trader;
pub mod wardrobe;

const PLAYERS: usize = 2;

/// A signpost waiting for the words of a local player.
pub struct Asked {
    pub player: usize,
    pub sign: u32,
}

#[derive(Default)]
pub struct StoryUi {
    boxes: [Option<Bubble>; PLAYERS],
    /// What waits for the box that is open to close.
    next: [Option<Speech>; PLAYERS],
    toasts: VecDeque<u8>,
    toast: Option<Toast>,
    pub looks: people::Looks,
}

impl StoryUi {
    /// Takes in what happened; a blank signpost is handed back to be written on.
    pub fn hear(&mut self, told: Vec<Told>, world: &World, players: &[Shown]) -> Option<Asked> {
        let mut asked = None;

        for told in told {
            match told {
                Told::Speech(index, speech) => {
                    let index = index.min(PLAYERS - 1);

                    if let Some(speaker) = speech.speaker {
                        self.looks.face(world, speaker, players, index);
                    }

                    // Somebody who is talking says nothing else by themselves.
                    if self.boxes[index].is_none() {
                        self.boxes[index] = Some(Bubble::new(speech));
                    } else if speech.speaker.is_some() {
                        self.next[index] = Some(speech);
                    }
                }
                Told::Prompt(player, sign) => asked = Some(Asked { player, sign }),
                Told::Feat(id) => self.toasts.push_back(id),
            }
        }

        asked
    }

    /// Whether the local player `index` is held by a box or a question.
    pub fn talking(&self, index: usize) -> bool {
        self.boxes
            .get(index)
            .and_then(Option::as_ref)
            .is_some_and(Bubble::holds)
    }

    /// Whether anybody is, which stops the world of a lone player.
    pub fn holding(&self) -> bool {
        (0..PLAYERS).any(|index| self.talking(index))
    }

    /// Whether the frog's trivia is on, which has music of its own.
    pub fn quizzed(&self, world: &World) -> bool {
        self.boxes
            .iter()
            .flatten()
            .any(|bubble| bubble.of_frog(world))
    }

    /// Draws the boxes and takes their presses; says what to tell the world, and
    /// for whom.
    pub fn talk(
        &mut self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        players: &[Shown],
        lens: Lens,
        elapsed: f32,
    ) -> Vec<(usize, MenuAction)> {
        let mut told = Vec::new();
        let locals = players.iter().filter(|player| player.local);

        for (index, own) in (0..PLAYERS).zip(locals) {
            let Some(bubble) = &mut self.boxes[index] else {
                continue;
            };
            let over = self
                .looks
                .head_of(gui, world, bubble.speaker(), own.position);
            let (action, open) = bubble.frame(
                gui,
                strings,
                index,
                lens.on_screen(over),
                lens.zoom(),
                elapsed,
            );

            told.extend(action.map(|action| (index, action)));

            if !open {
                self.boxes[index] = self.next[index].take().map(Bubble::new);
            }
        }

        told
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

    /// The sprite the frog dances in while he asks.
    pub fn dancing(&self) -> Option<u32> {
        self.boxes
            .iter()
            .flatten()
            .find(|bubble| bubble.asks())
            .and_then(Bubble::speaker)
    }
}
