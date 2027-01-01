//! The small things of rooms and islands: the wizard's books, signposts and the
//! fairy pond.

use std::collections::BTreeSet;

use super::Line;
use crate::map::Area;
use crate::registry;
use crate::{Change, FAIRY, Object, PlayerId, Sfx, Vec2, World};

pub const BOOKCASE: &str = "objBookcase";
pub const WARDROBE: &str = "objWardrobe";
pub const FAIRY_POND: &str = "objFairyPond";
pub(super) const SIGNPOST: &str = "objSignpost";
/// The longest message of a signpost.
pub const SIGNPOST_LETTERS: usize = 36;
/// `8 + 8 * size`.
const BOOKCASE_REACH: f32 = 24.0;
const SIGN_REACH: f32 = 16.0;
const READING_REST: u16 = 60 * 300;
const SCROLL_PERCENT: f32 = 75.0;
const SCROLLS: [u16; 7] = [99, 97, 100, 102, 98, 101, 245];
const PAPER: u16 = 26;
const POND_PERIOD: u32 = 60 * 300;
const MOST_FAIRIES: usize = 4;

impl World {
    pub const fn scroll_timer(&self) -> u16 {
        self.story.scroll_timer
    }

    pub const fn set_scroll_timer(&mut self, ticks: u16) {
        self.story.scroll_timer = ticks;
    }

    pub fn has_book(&self, bookcase: u32) -> bool {
        self.story.books.contains(&bookcase)
    }

    /// The bookcases that still have something to say.
    pub fn books(&self) -> &BTreeSet<u32> {
        &self.story.books
    }

    pub(crate) fn set_books(&mut self, books: impl IntoIterator<Item = u32>) {
        self.story.books = books.into_iter().collect();
    }

    fn report_books(&mut self) {
        self.changes
            .push(Change::Books(self.story.books.iter().copied().collect()));
    }

    /// What is set up when somebody goes into a room.
    pub(crate) fn enter_room(&mut self, room: Area) {
        let inside = |name: &str| {
            self.map
                .objects()
                .iter()
                .filter(|object| object.name == name && room.contains(object.position))
                .map(|object| object.id)
                .collect::<Vec<u32>>()
        };
        let bookcases = inside(BOOKCASE);
        let archaeologists = inside(super::talk::ARCHAEOLOGIST);

        // He is made anew with the room.
        for id in archaeologists {
            self.story.people.remove(&id);
        }

        if !bookcases.is_empty() {
            self.story.books.retain(|id| !bookcases.contains(id));

            if self.story.scroll_timer == 0 {
                self.story.books.extend(bookcases);
            }

            self.report_books();
        }

        self.restock_museum(room);
    }

    pub(crate) fn read_book(&mut self, player: PlayerId, bookcase: &Object) -> bool {
        if self
            .gap_to(player, bookcase.area())
            .is_none_or(|gap| gap > BOOKCASE_REACH)
            || !self.story.books.remove(&bookcase.id)
        {
            return false;
        }

        let Some(at) = self.players.get(&player).map(|player| player.position) else {
            return false;
        };

        self.story.scroll_timer = READING_REST;

        let item = if self.rng.between(0.0, 100.0) <= SCROLL_PERCENT {
            self.rng.pick(&SCROLLS).unwrap_or(PAPER)
        } else {
            PAPER
        };
        let toward = (at - bookcase.position).normalize_or_zero();

        self.scatter(
            registry::key(item),
            1,
            bookcase.position + toward * 8.0,
            None,
            false,
        );
        self.report_books();
        self.sound(Sfx::UseStructure);

        true
    }

    /// Reads a signpost, or asks for the words of a blank one somebody put down.
    pub(crate) fn read_sign(&mut self, player: PlayerId, sign: &Object) -> bool {
        if self
            .gap_to(player, sign.area())
            .is_none_or(|gap| gap > SIGN_REACH)
        {
            return false;
        }

        let Some(building) = self.building(sign.id) else {
            return false;
        };
        let (placed, message) = (building.placed, building.message.clone());

        if placed && message.is_empty() {
            self.changes.push(Change::Prompt(player, sign.id));
        } else {
            self.say(player, Some(sign.id), vec![Line::Text(message)], None);
        }

        true
    }

    /// Writes on a blank signpost somebody put down.
    pub fn write_on_sign(&mut self, player: PlayerId, sign: u32, words: &str) {
        let blank = self
            .building(sign)
            .is_some_and(|building| building.placed && building.message.is_empty());
        let near = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == sign && object.name == SIGNPOST)
            .and_then(|object| self.gap_to(player, object.area()))
            .is_some_and(|gap| gap <= SIGN_REACH);

        if blank && near {
            let words: String = words
                .chars()
                .filter(|letter| !letter.is_control())
                .flat_map(char::to_lowercase)
                .take(SIGNPOST_LETTERS)
                .collect();

            self.write_sign(sign, words);
        }
    }

    pub(super) fn run_rooms(&mut self) {
        self.story.scroll_timer = self.story.scroll_timer.saturating_sub(1);
        self.story.pond += 1;

        if self.story.pond < POND_PERIOD {
            return;
        }

        self.story.pond = 0;

        let fairies = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == FAIRY)
            .count();

        if fairies >= MOST_FAIRIES {
            return;
        }

        let pond: Option<Vec2> = self
            .map
            .objects()
            .iter()
            .find(|object| object.name == FAIRY_POND)
            .map(|object| object.position);

        if let Some(at) = pond {
            self.create(FAIRY, at);
        }
    }
}
