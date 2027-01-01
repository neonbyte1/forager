//! Puzzles of pressing or hitting things in the right order or pattern: pillars,
//! lanterns, terminals, braziers, bells and mushrooms.

use crate::Sfx;
use glam::Vec2;

use super::{
    BELLS, BRAZIERS, FIRE_SEAL, FOUR_PILLARS, FROZEN_SEAL, LAND, MUSHROOMS, RAINBOW, RUNIC_PILLARS,
    land_centre,
};
use crate::{Object, PlayerId, TILE, World};

/// Pressed in the order of the number their sprite ends in.
const PILLAR: &str = "objPushDownPillar";
/// How many of those there are.
const PILLARS: u8 = 4;
/// The frames of a pillar standing and pushed in.
const PILLAR_UP: u8 = 0;
const PILLAR_DOWN: u8 = 5;
/// Pressing one turns it and its neighbours over; all have to end up down.
const LANTERN: &str = "objVolcanoPushDownPillar";
const LANTERN_UP: u8 = 0;
/// A lantern that is down is out. Some start this way.
pub const LANTERN_DOWN: u8 = 3;
/// Neighbours are one grid step away, diagonals are further.
const NEIGHBOUR_SLACK: f32 = 1.1;
/// Shows one to five shapes.
const TERMINAL: &str = "objComputerTerminal";
const SHAPES: u8 = 5;
/// The frame each terminal has to show, from left to right: 5, 3, 4, 2, 4 shapes.
const CODE: [u8; 5] = [4, 2, 3, 1, 3];
/// Lit by hand; lighting all pays.
pub const BRAZIER: &str = "objSkullBrazier";
const LIT: u8 = 1;
const BRAZIER_COUNT: u8 = 4;
const BELL: &str = "objBell";
/// Which bell rings at each step of the melody, numbered row by row from the top.
const MELODY: [u8; 11] = [3, 1, 2, 3, 2, 2, 1, 2, 3, 2, 1];
/// What the progress reads once the melody is through.
const BELLS_DONE: u8 = 12;
const BELL_CHEST: Vec2 = Vec2::new(0.0, 16.0);
/// Where the chest of the four pillars stands from the last of them pressed.
const PILLAR_CHEST: Vec2 = Vec2::new(40.0, -40.0);
/// Twelve pillars in a ring, pressed in the order of their places.
const RUNIC: &str = "objRunicPillar";
/// Column and row of each, by the number it has.
const RUNIC_CELLS: [(u8, u8); 12] = [
    (1, 6),
    (10, 8),
    (10, 3),
    (8, 10),
    (6, 10),
    (1, 3),
    (10, 5),
    (1, 8),
    (5, 1),
    (3, 1),
    (3, 10),
    (8, 1),
];
pub const MUSHROOM: &str = "objMushroom";
/// The frames of the mushrooms in the order of the rainbow.
const RAINBOW_ORDER: [u8; 6] = [0, 4, 1, 5, 3, 2];
const MUSHROOM_CHEST: Vec2 = Vec2::new(0.0, 32.0);
/// How far around the rainbow its lost mushrooms come back, and places tried.
const RAINBOW_REACH: f32 = 96.0;
const RAINBOW_TRIES: u32 = 60;
/// The objects pressed with use that belong here.
pub(super) const PRESSED: [&str; 6] = [PILLAR, LANTERN, TERMINAL, BRAZIER, BELL, RUNIC];

/// The place of a runic pillar in the order, from 1.
fn runic_number(position: Vec2) -> Option<u8> {
    let cell = ((position - land_centre(position) + Vec2::splat(LAND * 0.5)) / TILE).floor();

    (1..)
        .zip(RUNIC_CELLS)
        .find(|&(_, (column, row))| cell == Vec2::new(column.into(), row.into()))
        .map(|(number, _)| number)
}

impl World {
    pub(super) fn press_sequence(&mut self, player: PlayerId, switch: &Object) {
        match switch.name.as_str() {
            PILLAR => self.press_pillar(switch),
            LANTERN => self.press_lantern(player, switch),
            TERMINAL => self.press_terminal(player, switch),
            BRAZIER => self.light_brazier(switch),
            BELL => self.ring(switch),
            RUNIC => self.press_runic(switch),
            _ => {}
        }
    }

    /// Sinks a pillar whatever its number; only the right one counts.
    fn press_pillar(&mut self, pillar: &Object) {
        let number = pillar
            .sprite
            .as_deref()
            .and_then(|sprite| sprite.chars().last()?.to_digit(10));

        if self.sink(
            pillar,
            number,
            FOUR_PILLARS,
            PILLARS,
            (PILLAR_UP, PILLAR_DOWN),
        ) {
            self.reward(pillar.position + PILLAR_CHEST);
        }
    }

    fn press_runic(&mut self, pillar: &Object) {
        if !self.outdoors(pillar.position) {
            self.press_temple_pillar(pillar);

            return;
        }

        let number = runic_number(pillar.position).map(u32::from);

        if self.sink(
            pillar,
            number,
            RUNIC_PILLARS,
            RUNIC_CELLS.len() as u8,
            (LANTERN_UP, LANTERN_DOWN),
        ) {
            self.reward(land_centre(pillar.position));
        }
    }

    /// Once all are down they pay if they went down in order, else all rise. Says
    /// whether they pay now.
    pub(crate) fn sink(
        &mut self,
        pillar: &Object,
        number: Option<u32>,
        entry: usize,
        count: u8,
        (up, down): (u8, u8),
    ) -> bool {
        if self.riddles.progress[entry] >= count || pillar.frame == down {
            return false;
        }

        if number == Some(u32::from(self.riddles.progress[entry]) + 1) {
            self.riddles.progress[entry] += 1;
        }

        self.switch(pillar.id, down);
        self.sound(Sfx::PillarDown);

        let all = self.group(&pillar.name, pillar.position);

        if all.iter().any(|&(.., frame)| frame != down) {
            return false;
        }

        if self.riddles.progress[entry] == count {
            return true;
        }

        self.riddles.progress[entry] = 0;
        self.sound(Sfx::PillarFail);

        for (id, ..) in all {
            self.switch(id, up);
        }

        false
    }

    /// The volcano tower's lanterns grant its seal, those of the overworld a chest.
    fn press_lantern(&mut self, player: PlayerId, pressed: &Object) {
        let tower = !self.outdoors(pressed.position);

        if pressed.riddle.solved || (tower && self.owns(FIRE_SEAL.category)) {
            return;
        }

        let lanterns = self.group(LANTERN, pressed.position);
        let step = lanterns
            .iter()
            .map(|&(_, position, _)| position.distance(pressed.position))
            .filter(|&distance| distance > 0.0)
            .fold(f32::MAX, f32::min);

        for &(id, position, frame) in &lanterns {
            if position.distance(pressed.position) <= step * NEIGHBOUR_SLACK {
                let turned = if frame == LANTERN_UP {
                    LANTERN_DOWN
                } else {
                    LANTERN_UP
                };

                self.switch(id, turned);
                self.sound(if frame == LANTERN_UP {
                    Sfx::PillarDownHigh
                } else {
                    Sfx::PillarDownLow
                });
            }
        }

        let dark = self
            .group(LANTERN, pressed.position)
            .iter()
            .all(|&(.., frame)| frame == LANTERN_DOWN);

        if !dark {
            return;
        }

        if tower {
            self.solve(FIRE_SEAL, player);

            return;
        }

        for (id, ..) in lanterns {
            self.remember(id, |riddle| riddle.solved = true);
        }

        self.reward(land_centre(pressed.position));
    }

    fn press_terminal(&mut self, player: PlayerId, pressed: &Object) {
        if self.owns(FROZEN_SEAL.category) {
            return;
        }

        self.switch(pressed.id, (pressed.frame + 1) % SHAPES);
        self.sound(Sfx::Terminal);

        let mut terminals = self.group(TERMINAL, pressed.position);

        terminals.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));

        if terminals.iter().map(|&(.., frame)| frame).eq(CODE) {
            self.solve(FROZEN_SEAL, player);
        }
    }

    pub(super) fn light_brazier(&mut self, brazier: &Object) {
        if brazier.riddle.solved {
            return;
        }

        self.remember(brazier.id, |riddle| riddle.solved = true);
        self.switch(brazier.id, LIT);
        self.sound(Sfx::Torch);

        if self.riddles.progress[BRAZIERS] >= BRAZIER_COUNT {
            return;
        }

        let lit = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == BRAZIER && object.riddle.solved)
            .count();

        self.riddles.progress[BRAZIERS] = u8::try_from(lit).unwrap_or(u8::MAX);

        if self.riddles.progress[BRAZIERS] >= BRAZIER_COUNT {
            self.reward(land_centre(brazier.position));
        }
    }

    /// A wrong bell starts the melody over, without counting as its first note.
    fn ring(&mut self, bell: &Object) {
        let step = self.riddles.progress[BELLS];

        self.twitch(bell.id);

        if step >= BELLS_DONE {
            return;
        }

        let before = |other: Vec2| (other.y, other.x) < (bell.position.y, bell.position.x);
        let number = 1 + self
            .group(BELL, bell.position)
            .iter()
            .filter(|&&(_, position, _)| before(position))
            .count();

        self.sound(match number {
            1 => Sfx::Bell1,
            2 => Sfx::Bell2,
            _ => Sfx::Bell3,
        });

        if MELODY.get(usize::from(step)).map(|&bell| usize::from(bell)) != Some(number) {
            self.riddles.progress[BELLS] = 0;
        } else if usize::from(step) + 1 < MELODY.len() {
            self.riddles.progress[BELLS] = step + 1;
        } else {
            self.riddles.progress[BELLS] = BELLS_DONE;
            self.reward(land_centre(bell.position) + BELL_CHEST);
        }
    }

    /// A hit counts if it is the rainbow's next colour. A wrong one is only found
    /// out once all six have been hit, which starts the order over.
    pub(super) fn hit_mushroom(&mut self, mushroom: &Object) {
        let step = usize::from(self.riddles.progress[MUSHROOMS]);

        if step >= RAINBOW_ORDER.len() {
            return;
        }

        self.twitch(mushroom.id);
        self.sound(Sfx::HerbDown);
        self.riddles.struck.insert(mushroom.id);

        if RAINBOW_ORDER[step] == mushroom.frame {
            self.riddles.progress[MUSHROOMS] += 1;
        }

        if usize::from(self.riddles.progress[MUSHROOMS]) < RAINBOW_ORDER.len() {
            let struck = self
                .group(MUSHROOM, mushroom.position)
                .iter()
                .filter(|(id, ..)| self.riddles.struck.contains(id))
                .count();

            if struck >= RAINBOW_ORDER.len() {
                self.riddles.progress[MUSHROOMS] = 0;
                self.riddles.struck.clear();
            }

            return;
        }

        self.remove_mushrooms();
        self.reward(land_centre(mushroom.position) + MUSHROOM_CHEST);
    }

    fn remove_mushrooms(&mut self) {
        let mushrooms: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == MUSHROOM)
            .map(|object| object.id)
            .collect();

        for id in mushrooms {
            self.remove_object(id);
        }
    }

    /// Once the game runs, solved mushrooms go, and the rainbow puts back those
    /// that were lost, numbering all anew.
    pub(super) fn settle_mushrooms(&mut self) {
        if usize::from(self.riddles.progress[MUSHROOMS]) >= RAINBOW_ORDER.len() {
            self.remove_mushrooms();

            return;
        }

        let Some(rainbow) = self
            .map
            .objects()
            .iter()
            .find(|object| object.name == RAINBOW)
            .map(|object| object.position)
        else {
            return;
        };
        let standing = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == MUSHROOM)
            .count();

        if standing >= RAINBOW_ORDER.len() {
            return;
        }

        for _ in standing..RAINBOW_ORDER.len() {
            for _ in 0..RAINBOW_TRIES {
                let offset = Vec2::new(
                    self.rng.between(-RAINBOW_REACH, RAINBOW_REACH),
                    self.rng.between(-RAINBOW_REACH, RAINBOW_REACH),
                );
                let at = crate::map::cell(rainbow + offset);

                if self.free(at) {
                    self.spawn(MUSHROOM, (at.as_vec2() + 0.5) * TILE, 0);

                    break;
                }
            }
        }

        let mushrooms: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == MUSHROOM)
            .map(|object| object.id)
            .collect();

        for (number, id) in (0..).zip(mushrooms) {
            self.switch(id, number);
        }
    }
}
