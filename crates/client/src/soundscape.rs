//! What a running game sounds like besides its menus' own clicks: the events of the
//! world, the loops, the music and what opening and closing screens is heard as.

use forager_save::config::{Secret, Secrets};
use forager_sim::{Sfx, World};
use macroquad::prelude::*;
use macroquad::rand::gen_range;

use crate::audio::loops::Loops;
use crate::audio::{Audio, Cue, Pitch, ui, world_cue};
use crate::game::screens::Screens;
use crate::panels;
use crate::player_menu::Tab;

/// Seconds a big chest takes to land after it appeared.
const CHEST_FALL: f32 = 72.0 / 60.0;
/// How many recordings `annoyingPickaxe` picks its swing from.
const ANY_SOUND: u16 = 199;
/// The pitches `babyDroids` gives what droids do.
const BABY_PITCH: Pitch = Pitch::Sound(1.2, 1.4);

/// What was open and going on in the last frame.
#[derive(Default, PartialEq)]
struct Seen {
    menu: Option<Tab>,
    craft: bool,
    placing: bool,
    orb: bool,
    trading: bool,
    boon: Option<usize>,
    offering: bool,
    looking: bool,
    prompt: Option<u32>,
    /// What is in hand while a line is out.
    fishing: Option<u8>,
}

/// The sound of the pet `pickAFriend` shows in place of the save's.
fn friend(secrets: &Secrets, sfx: Sfx) -> Sfx {
    match secrets.value(Secret::PickAFriend) {
        0 => sfx,
        3 => Sfx::PetChicken,
        4 => Sfx::PetCat,
        5.. => Sfx::PetDog,
        _ => Sfx::PetSoothed,
    }
}

#[derive(Default)]
pub struct Soundscape {
    loops: Loops,
    seen: Seen,
    /// Seconds until each chest that appeared lands.
    chests: Vec<f32>,
}

impl Soundscape {
    /// Plays what the world reported, as the secrets of the file twist it.
    pub fn hear(&mut self, audio: &mut Audio, sounds: Vec<Sfx>, secrets: &Secrets) {
        let now = get_time();

        for sfx in sounds {
            match sfx {
                Sfx::StarCalled => self.loops.star_called(),
                Sfx::ChestDrop => self.chests.push(CHEST_FALL),
                Sfx::PickSwing if secrets.on(Secret::AnnoyingPickaxe) => {
                    let sound = gen_range(0, ANY_SOUND);

                    audio.play_tuned(sound, 1.0, gen_range(0.9, 1.1));
                }
                Sfx::DroidLaser | Sfx::DroidCollect | Sfx::DroidFish | Sfx::DroidChest
                    if secrets.on(Secret::BabyDroids) =>
                {
                    if let Some(cue) = world_cue(sfx) {
                        audio.play(
                            &Cue {
                                pitch: BABY_PITCH,
                                ..cue
                            },
                            now,
                        );
                    }
                }
                Sfx::PetDog | Sfx::PetCat | Sfx::PetChicken | Sfx::PetSoothed => {
                    audio.hear(friend(secrets, sfx), now);
                }
                _ => audio.hear(sfx, now),
            }
        }
    }

    fn land_chests(&mut self, audio: &mut Audio, seconds: f32) {
        let now = get_time();

        self.chests.retain_mut(|left| {
            *left -= seconds;

            if *left <= 0.0 {
                audio.hear(Sfx::ChestDrop, now);
            }

            *left > 0.0
        });
    }

    /// One frame of everything else, for the first player at `ear` with `selected`
    /// in hand. `prompt` is what E would use.
    pub fn frame(
        &mut self,
        audio: &mut Audio,
        world: &World,
        screens: &Screens,
        (ear, selected, prompt): (Vec2, u8, Option<u32>),
        elapsed: f32,
    ) {
        let fishing = (!world.scene().bobbers.is_empty()).then_some(selected);

        self.screens(audio, screens, (prompt, fishing));
        self.loops.update(audio, world, ear, elapsed);
        self.loops
            .skill(audio, screens.skills.as_ref().and_then(|grid| grid.held()));
        self.land_chests(audio, elapsed);
    }

    /// Silences what only lasts as long as the game.
    pub fn stop(&mut self, audio: &mut Audio) {
        self.loops.stop(audio);
    }

    fn screens(
        &mut self,
        audio: &mut Audio,
        screens: &Screens,
        (prompt, fishing): (Option<u32>, Option<u8>),
    ) {
        let seen = Seen {
            menu: screens.menu.as_ref().map(|menu| menu.tab),
            craft: screens.craft.is_some(),
            placing: screens.placing.is_some(),
            orb: screens
                .panel
                .as_ref()
                .is_some_and(|panel| matches!(panel.screen, panels::Screen::Orb)),
            trading: screens.panel.as_ref().is_some_and(|panel| {
                matches!(
                    panel.screen,
                    panels::Screen::Market(_) | panels::Screen::Vault(_) | panels::Screen::Fuel(_)
                )
            }),
            boon: screens.boons.as_ref().map(|open| open.selected()),
            offering: screens.offering.is_some(),
            looking: screens.skills.as_ref().is_some_and(|grid| grid.looking()),
            prompt,
            fishing,
        };
        let before = std::mem::replace(&mut self.seen, seen);
        let after = &self.seen;
        let now = get_time();
        let mut heard: Vec<Cue> = Vec::new();

        match (before.menu, after.menu) {
            (None, Some(_)) => heard.push(ui::MENU_OPEN),
            // A menu that closes for a building or the skill grid is not closed.
            (Some(_), None) if !after.placing && screens.skills.is_none() => {
                heard.push(ui::MENU_CLOSE);
            }
            _ => {}
        }

        if !before.craft && after.craft || !before.trading && after.trading {
            heard.push(ui::OPEN);
        }

        if before.craft && !after.craft {
            heard.push(ui::CRAFTING_CLOSE);
        }

        if before.placing && !after.placing {
            heard.push(ui::CANCEL);
        }

        if !before.orb && after.orb {
            heard.extend([ui::ORB, ui::NEW_BUFF]);
        }

        if before.boon.is_some() && after.boon.is_some() && before.boon != after.boon {
            heard.push(ui::MOVE);
        }

        if !before.offering && after.offering {
            heard.push(ui::OPEN);
        }

        if before.looking && !after.looking && screens.skills.is_some() {
            heard.push(ui::SKILL_CANCEL);
        }

        if after.prompt.is_some() && before.prompt != after.prompt {
            heard.push(ui::PROMPT);
        }

        // Changing what is in hand with a line out is heard.
        if before.fishing.is_some() && after.fishing.is_some() && before.fishing != after.fishing {
            heard.push(ui::SCROLL);
        }

        for cue in heard {
            audio.play(&cue, now);
        }
    }
}
