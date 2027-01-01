//! What a running game sounds like besides its menus' own clicks: the events of the
//! world, the loops, the music and what opening and closing screens is heard as.

use forager_save::config::{Secret, Secrets};
use forager_sim::{Door, Sfx, Species, World};
use macroquad::prelude::*;
use macroquad::rand::gen_range;

use crate::audio::loops::Loops;
use crate::audio::music::track;
use crate::audio::{Audio, Cue, Pitch, ui, world_cue};
use crate::game::screens::Screens;
use crate::panels;
use crate::player_menu::Tab;

/// The track each building plays, by its entrance.
const PLACES: [(&str, u16); 7] = [
    ("objAncientTombEntrance", track::ANCIENT_TOMB),
    ("objCrystalCaveEntrance", track::CRYSTAL_CAVE),
    ("objFireTempleEntrance", track::FIRE_TEMPLE),
    ("objSpaceTower", track::SPACE_TOWER),
    ("objSkullMazeEntrance", track::SKULL_MAZE),
    ("objMuseum", track::MUSEUM),
    ("objDruidTree", track::DRUID_TREE),
];
/// The clock's states that change the music.
const DAY: u8 = 1;
/// Seconds a big chest takes to land after it appeared.
const CHEST_FALL: f32 = 72.0 / 60.0;
/// How many recordings `annoyingPickaxe` picks its swing from.
const ANY_SOUND: u16 = 199;
/// The pitches `babyDroids` gives what droids do.
const BABY_PITCH: Pitch = Pitch::Sound(1.2, 1.4);
const NIGHT: u8 = 3;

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

#[derive(Default)]
struct Score {
    clock: Option<u8>,
    room: Option<usize>,
    dark_beet: bool,
    boss_room: bool,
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
    /// Whether the last frame was in the Void.
    void: bool,
    loops: Loops,
    seen: Seen,
    score: Score,
    quizzed: bool,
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
        self.music(audio, world, ear);
        self.loops.update(audio, world, ear, elapsed);
        self.loops
            .skill(audio, screens.skills.as_ref().and_then(|grid| grid.held()));
        self.land_chests(audio, elapsed);
        audio.update(elapsed);
    }

    /// The frog's trivia has music of its own, and the day's comes back after.
    pub fn quiz(&mut self, audio: &mut Audio, world: &World, on: bool) {
        if std::mem::replace(&mut self.quizzed, on) == on {
            return;
        }

        if on {
            audio.music(track::HOP_FROG);
        } else if world.clock().is_night() {
            audio.music(track::NIGHT);
        } else {
            audio.music_of(&track::DAY);
        }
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

    fn music(&mut self, audio: &mut Audio, world: &World, ear: Vec2) {
        // The Void has its own music, which its bosses do not change, and the
        // way back starts the first of the day's.
        let void = world.in_void();

        if std::mem::replace(&mut self.void, void) != void {
            audio.music(if void { track::VOID } else { track::NEW_GAME });
        }

        if void {
            return;
        }

        let map = world.map();
        let clock = world.clock().state();
        let room = map.rooms().iter().position(|room| room.area.contains(ear));
        let mut bosses = world
            .enemies()
            .iter()
            .filter(|enemy| enemy.species.is_boss());
        let boss = bosses.clone().next().is_some();
        let dark_beet = bosses.any(|enemy| enemy.species == Species::DarkBeet);
        let boss_room = boss && world.in_boss_room(ear);
        let before = std::mem::replace(
            &mut self.score,
            Score {
                clock: Some(clock),
                room,
                dark_beet,
                boss_room,
            },
        );

        // Nothing changes for the first frame: whatever played goes on.
        if before.clock.is_some_and(|before| before != clock) && !boss {
            match clock {
                DAY => audio.music_of(&track::DAY),
                NIGHT => audio.music(track::NIGHT),
                _ => {}
            }
        }

        if before.clock.is_some()
            && before.room != room
            && let Some(number) = room
            && let Some(&(_, music)) = map
                .objects()
                .iter()
                .find(|object| object.door == Some(Door::Into(number)))
                .and_then(|entrance| PLACES.iter().find(|&&(name, _)| name == entrance.name))
        {
            audio.music(music);
        }

        if dark_beet && !before.dark_beet || boss_room && !before.boss_room {
            audio.music(track::BOSS);
        }
    }
}
