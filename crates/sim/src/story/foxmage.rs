//! The fox mage's habit (`objFoxmage_Step_2`): now and then she dabs and leaves
//! something behind for whoever stands by.

use crate::registry;
use crate::{Change, World};

pub const FOXMAGE: &str = "objFoxmage";
const DAB_SPRITE: &str = "sprFoxmageDab";
const IDLE_SPRITE: &str = "sprFoxmage";
/// `room_speed` times 8, 10 and 60 seconds.
const FIRST_WAIT: u16 = 8 * 60;
const AWAY_WAIT: u16 = 10 * 60;
const DAB_WAIT: u16 = 60 * 60;
/// The eleven pictures of the dab at fifteen a second.
const DAB_TICKS: u16 = 44;
const NEAR: f32 = 100.0;
const POOP: u16 = 8;

#[derive(Clone, Copy)]
pub(crate) struct Habit {
    wait: u16,
    dabbing: u16,
}

impl Default for Habit {
    fn default() -> Self {
        Self {
            wait: FIRST_WAIT,
            dabbing: 0,
        }
    }
}

impl World {
    pub(super) fn dab(&mut self, fox: u32) {
        self.story.foxes.entry(fox).or_default().dabbing = DAB_TICKS;
        self.dress_fox(fox, DAB_SPRITE);
    }

    fn dress_fox(&mut self, fox: u32, sprite: &str) {
        let change = Change::Dressed(fox, sprite.to_owned());

        self.apply(change.clone());
        self.changes.push(change);
    }

    pub(super) fn run_foxes(&mut self) {
        let foxes: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == FOXMAGE)
            .map(|object| object.id)
            .collect();

        for id in foxes {
            self.run_fox(id);
        }
    }

    fn run_fox(&mut self, id: u32) {
        let Some(object) = self.map.objects().iter().find(|object| object.id == id) else {
            return;
        };
        let (area, at) = (object.area(), object.position);
        let talking = self
            .person(object)
            .is_some_and(|person| person.listener.is_some());
        let near = self
            .players
            .values()
            .find(|player| area.gap(self.body.at(player.position)) <= NEAR)
            .map(|player| player.position);
        let busy = talking || self.menu_open;
        let mut habit = self.story.foxes.get(&id).copied().unwrap_or_default();

        if habit.dabbing > 0 {
            habit.dabbing -= 1;

            if habit.dabbing == 0 {
                self.dress_fox(id, IDLE_SPRITE);
            }
        }

        match near {
            Some(_) if habit.wait > 0 && !busy => habit.wait -= 1,
            Some(_) => {}
            None => habit.wait = AWAY_WAIT,
        }

        let fires = habit.wait == 0 && !busy;

        if fires {
            habit.wait = DAB_WAIT;
        }

        self.story.foxes.insert(id, habit);

        if fires {
            self.dab(id);

            if near.is_some() {
                self.scatter(registry::key(POOP), 1, at, None, true);
            }
        }
    }
}
