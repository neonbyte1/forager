//! What is not about surviving: the people and their quests, feats, the museum,
//! cosmetics, the trader and the small things of rooms. Rules are those of Forager
//! 4.1.9.

use std::collections::{BTreeMap, BTreeSet};

use crate::map::Area;
use crate::registry::{self, Npc, Outcome};
use crate::{Object, PlayerId, Sfx, Vec2, World};

pub(crate) use self::feats::feat;
pub use self::feats::{FEATS, Feats};
pub use self::museum::{BUNDLE_SLOTS, BundleState, MUSEUM_BUNDLE};
pub use self::rooms::{BOOKCASE, FAIRY_POND, SIGNPOST_LETTERS, WARDROBE};
pub(crate) use self::talk::GIANT_CRYSTAL;
pub use self::talk::{GHOST_SIGHT, HOP_FROG, TRIVIA_LAST_ROUND};
pub use self::trader::TRADER;
pub use self::wardrobe::Outfit;

mod barks;
mod collecting;
mod feats;
mod foxmage;
mod museum;
mod props;
mod rooms;
mod talk;
mod trader;
mod wardrobe;

/// Where a person is in what they have to say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person {
    pub quest: Option<String>,
    pub state: Option<String>,
    pub spoken: bool,
    /// Item number and count they wait for.
    pub requirement: Option<(u16, u32)>,
    /// `HopFrog`'s place in his trivia.
    pub round: u8,
    /// Who they are talking to; nobody else can until that is over.
    pub listener: Option<PlayerId>,
}

/// One line of a dialogue box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// A key of the game's texts.
    Key(String),
    /// Words as they are, as on signposts.
    Text(String),
}

/// A dialogue box to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Speech {
    /// Who it is for.
    pub to: PlayerId,
    /// The object it hangs over; nothing for the player's own remarks.
    pub speaker: Option<u32>,
    pub lines: Vec<Line>,
    /// A trivia round of `HopFrog`'s that wants one of three answers.
    pub question: Option<u8>,
}

impl Speech {
    /// Whether it halts the world and waits for a press on every line.
    pub fn is_conversation(&self) -> bool {
        self.lines.len() > 1
    }
}

#[derive(Default)]
pub(crate) struct Story {
    /// Those whose state differs from how they were made.
    people: BTreeMap<u32, Person>,
    /// What follows once a person's listener is done.
    owed: BTreeMap<u32, &'static Outcome>,
    feats: Feats,
    /// The bars of the feats as guests were last told.
    reported: Option<[u16; FEATS]>,
    outfit: Outfit,
    bundles: [BundleState; 8],
    /// The reward chests of bundles, by object.
    bundle_chests: BTreeMap<u32, u8>,
    /// Ticks until the wizard's books can be read again.
    scroll_timer: u16,
    /// The bookcases that still have something to say.
    books: BTreeSet<u32>,
    /// Which of the player's first remarks were made.
    hints: [bool; 4],
    /// Ticks the game was ever played.
    playtime: u32,
    /// Ticks towards the fairy pond's next fairy.
    pond: u32,
    /// Whether nobody was hurt since a dungeon was entered.
    unscarred: bool,
    barks: barks::Barks,
    foxes: BTreeMap<u32, foxmage::Habit>,
}

impl World {
    /// The registry's entry for an object that is a person.
    pub fn npc_of(object: &Object) -> Option<&'static Npc> {
        registry::npc(&object.name)
    }

    /// Where a person is, as they were made if nothing happened to them.
    pub fn person(&self, object: &Object) -> Option<Person> {
        if let Some(person) = self.story.people.get(&object.id) {
            return Some(person.clone());
        }

        let npc = Self::npc_of(object)?;

        Some(self.fresh_person(npc))
    }

    pub(crate) fn fresh_person(&self, npc: &Npc) -> Person {
        let (mut quest, mut state) = npc.start;

        // The archaeologist has nothing left to give somebody with the seal.
        if npc.object == talk::ARCHAEOLOGIST && self.owns(talk::SEAL_NINE) {
            (quest, state) = ("funny", "talk");
        }

        let named = |name: &str| (name != talk::NONE).then(|| name.to_owned());

        Person {
            quest: named(quest),
            state: named(state),
            requirement: talk::state_of(npc, quest, state).and_then(|state| state.requirement),
            ..Person::default()
        }
    }

    /// Takes over what a save or the host says of a person.
    pub fn set_person(&mut self, id: u32, person: Person) {
        self.story.people.insert(id, person);
    }

    /// Every person something has happened to.
    pub fn people(&self) -> impl Iterator<Item = (u32, &Person)> {
        self.story.people.iter().map(|(&id, person)| (id, person))
    }

    pub(crate) fn change_person(&mut self, id: u32, change: impl FnOnce(&mut Person)) {
        let Some(object) = self.map.objects().iter().find(|object| object.id == id) else {
            return;
        };
        let Some(mut person) = self.person(object) else {
            return;
        };

        change(&mut person);
        self.story.people.insert(id, person.clone());
        self.changes.push(crate::Change::Person(id, person));
    }

    /// Talks, reads or whatever else the interact key does with a person or prop.
    /// `false` for everything that is none of this.
    pub(crate) fn use_story(&mut self, player: PlayerId, object: u32) -> bool {
        let Some(found) = self.map.objects().iter().find(|found| found.id == object) else {
            return false;
        };

        if !interactive(&found.name) {
            return false;
        }

        let found = found.clone();

        match found.name.as_str() {
            BOOKCASE => {
                self.read_book(player, &found);
            }
            rooms::SIGNPOST => {
                self.read_sign(player, &found);
            }
            // Their menus are the player's own.
            TRADER | MUSEUM_BUNDLE | WARDROBE => self.sound(Sfx::UseStructure),
            _ => {
                self.talk(player, &found);
            }
        }

        true
    }

    /// The museum and the wizard's tower are entered from below, the druid's tree
    /// from beside its trunk.
    pub(crate) fn at_entrance(&self, player: PlayerId, object: &Object) -> bool {
        let Some(at) = self.players.get(&player).map(|player| player.position) else {
            return false;
        };
        let across = at.x - object.position.x;
        let below = at.y >= object.position.y;
        let gap = self.gap_to(player, object.area()).unwrap_or(f32::INFINITY);

        match object.name.as_str() {
            "objMuseum" | "objWizardTower" => below && across.abs() <= 20.0 && gap <= 40.0,
            "objDruidTree" => below && (-15.0..=25.0).contains(&across) && gap <= 8.0,
            _ => true,
        }
    }

    /// One tick of everything here, in the world that owns the game.
    pub(crate) fn tell_story(&mut self) {
        self.story.playtime = self.story.playtime.saturating_add(1);
        self.run_rooms();
        self.run_foxes();
        self.run_traders();
        self.run_archaeologist();
        self.run_barks();
        self.run_feats();
        self.run_finish();
    }

    /// The timed modes end with a feat: a single island with the tool collector's,
    /// a speedrun with the feat for feats.
    fn run_finish(&mut self) {
        if self.clock.finished() {
            return;
        }

        let goal = if self.character.is_single_island() {
            feats::feat::TOOLS
        } else if self.character.is_speed_run() {
            feats::feat::FEATS
        } else {
            return;
        };

        if self.story.feats.unlocked[usize::from(goal)] {
            self.clock = self.clock.with_run(self.clock.run(), true);
            self.request_save();
        }
    }

    /// Where the players of this machine stand in relation to an object.
    pub(crate) fn gap_to(&self, player: PlayerId, area: Area) -> Option<f32> {
        let player = self.players.get(&player)?;

        Some(area.gap(self.body.at(player.position)))
    }

    /// The feats that go by what is broken.
    pub(crate) fn feat_broken(&mut self, index: usize) {
        let name = self.map.objects()[index].name.clone();
        let stands = |world: &Self, other: &str| {
            world
                .map
                .objects()
                .iter()
                .any(|object| object.name == other)
        };

        match name.as_str() {
            GIANT_CRYSTAL => {
                self.feat_done(feat::MINER);
                self.crystal_gone();
            }
            "objMagicDeer" => self.feat_done(feat::GREEDY),
            "objGiantBeet" if !stands(self, "objGiantBeetSmaller") => self.feat_done(feat::BEETS),
            "objGiantBeetSmaller" if !stands(self, "objGiantBeet") => self.feat_done(feat::BEETS),
            "objGrave" => self.feat_add(feat::GRAVES, 1.0),
            _ => {}
        }
    }

    /// Where an object is.
    pub(crate) fn place_of(&self, id: u32) -> Option<Vec2> {
        self.map
            .objects()
            .iter()
            .find(|object| object.id == id)
            .map(|object| object.position)
    }
}

/// Whether the interact key does something with an object of this name, besides
/// what else can be used.
pub(crate) fn interactive(name: &str) -> bool {
    registry::npc(name).is_some()
        || [TRADER, MUSEUM_BUNDLE, WARDROBE, BOOKCASE, rooms::SIGNPOST].contains(&name)
}
