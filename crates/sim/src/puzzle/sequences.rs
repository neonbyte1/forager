//! Puzzles of pressing or hitting things in the right order or pattern: pillars,
//! lanterns, terminals, braziers, bells and mushrooms.

use glam::Vec2;

use super::{
    BELLS, BRAZIERS, FIRE_SEAL, FOUR_PILLARS, FROZEN_SEAL, LAND, MUSHROOMS, RUNIC_PILLARS,
    land_centre,
};
use crate::{Change, Object, PlayerId, TILE, World};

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
/// Which bell rings at each step of the melody, counted from the left.
const MELODY: [u8; 11] = [3, 1, 2, 3, 2, 2, 1, 2, 3, 2, 1];
/// What the progress reads once the melody is through.
const BELLS_DONE: u8 = 12;
const BELL_CHEST: Vec2 = Vec2::new(0.0, 16.0);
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
            self.reward(land_centre(pillar.position));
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

        let all = self.group(&pillar.name, pillar.position);

        if all.iter().any(|&(.., frame)| frame != down) {
            return false;
        }

        if self.riddles.progress[entry] == count {
            return true;
        }

        self.riddles.progress[entry] = 0;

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

        let mut terminals = self.group(TERMINAL, pressed.position);

        terminals.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));

        if terminals.iter().map(|&(.., frame)| frame).eq(CODE) {
            self.solve(FROZEN_SEAL, player);
        }
    }

    fn light_brazier(&mut self, brazier: &Object) {
        if brazier.riddle.solved {
            return;
        }

        self.remember(brazier.id, |riddle| riddle.solved = true);
        self.switch(brazier.id, LIT);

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

        let number = 1 + self
            .group(BELL, bell.position)
            .iter()
            .filter(|(_, position, _)| position.x < bell.position.x)
            .count();

        if MELODY.get(usize::from(step)).map(|&bell| usize::from(bell)) != Some(number) {
            self.riddles.progress[BELLS] = 0;
        } else if usize::from(step) + 1 < MELODY.len() {
            self.riddles.progress[BELLS] = step + 1;
        } else {
            self.riddles.progress[BELLS] = BELLS_DONE;
            self.reward(land_centre(bell.position) + BELL_CHEST);
        }
    }

    /// A hit counts if it is the rainbow's next colour; a wrong one costs nothing.
    pub(super) fn hit_mushroom(&mut self, mushroom: &Object) {
        let step = usize::from(self.riddles.progress[MUSHROOMS]);

        self.twitch(mushroom.id);

        if RAINBOW_ORDER.get(step) != Some(&mushroom.frame) {
            return;
        }

        self.riddles.progress[MUSHROOMS] += 1;

        if step + 1 < RAINBOW_ORDER.len() {
            return;
        }

        for (id, ..) in self.group(MUSHROOM, mushroom.position) {
            self.map.remove(id);
            self.changes.push(Change::Removed(id));
        }

        self.reward(land_centre(mushroom.position) + MUSHROOM_CHEST);
    }
}
