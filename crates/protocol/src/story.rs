//! People, feats, cosmetics and the museum, on the wire.

use forager_sim::{
    BundleState, FEATS, Feats, Line, Outfit, Person, PlayerId, Speech, World, registry,
};
use serde::{Deserialize, Serialize};

/// Far above the longest name of a quest or state.
const MAX_NAME: usize = 64;
/// Far above the longest line of a box.
const MAX_LINE: usize = 256;
/// Far above the lines of any speech.
const MAX_LINES: usize = 16;
/// Far above the number of people and bookcases in a world.
pub(crate) const MAX_PEOPLE: usize = 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PersonData {
    quest: Option<String>,
    state: Option<String>,
    spoken: bool,
    requirement: Option<(u16, u32)>,
    round: u8,
    listener: Option<u32>,
}

impl From<&Person> for PersonData {
    fn from(person: &Person) -> Self {
        Self {
            quest: person.quest.clone(),
            state: person.state.clone(),
            spoken: person.spoken,
            requirement: person.requirement,
            round: person.round,
            listener: person.listener.map(PlayerId::number),
        }
    }
}

impl PersonData {
    /// `None` if a name is longer than any the game has.
    pub fn into_person(self) -> Option<Person> {
        let short = |name: &Option<String>| name.as_ref().is_none_or(|name| name.len() <= MAX_NAME);

        (short(&self.quest) && short(&self.state)).then(|| Person {
            quest: self.quest,
            state: self.state,
            spoken: self.spoken,
            requirement: self.requirement,
            round: self.round,
            listener: self.listener.map(PlayerId::from_number),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpeechData {
    to: u32,
    speaker: Option<u32>,
    /// Keys of the game's texts, or the words themselves if the flag says so.
    lines: Vec<(bool, String)>,
    question: Option<u8>,
}

impl From<&Speech> for SpeechData {
    fn from(speech: &Speech) -> Self {
        Self {
            to: speech.to.number(),
            speaker: speech.speaker,
            lines: speech
                .lines
                .iter()
                .map(|line| match line {
                    Line::Key(key) => (false, key.clone()),
                    Line::Text(text) => (true, text.clone()),
                })
                .collect(),
            question: speech.question,
        }
    }
}

impl SpeechData {
    pub fn into_speech(self) -> Option<Speech> {
        let sound = self.lines.len() <= MAX_LINES
            && self.lines.iter().all(|(_, line)| line.len() <= MAX_LINE);

        sound.then(|| Speech {
            to: PlayerId::from_number(self.to),
            speaker: self.speaker,
            lines: self
                .lines
                .into_iter()
                .map(|(words, line)| {
                    if words {
                        Line::Text(line)
                    } else {
                        Line::Key(line)
                    }
                })
                .collect(),
            question: self.question,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeatsData {
    progress: Vec<f64>,
    unlocked: Vec<bool>,
    most_ever: u8,
}

impl From<&Feats> for FeatsData {
    fn from(feats: &Feats) -> Self {
        Self {
            progress: feats.progress.to_vec(),
            unlocked: feats.unlocked.to_vec(),
            most_ever: feats.most_ever,
        }
    }
}

impl FeatsData {
    /// `None` unless there is a finite progress and a flag for every feat.
    pub fn into_feats(self) -> Option<Feats> {
        let progress: [f64; FEATS] = self.progress.try_into().ok()?;
        let unlocked: [bool; FEATS] = self.unlocked.try_into().ok()?;

        progress
            .iter()
            .all(|value| value.is_finite())
            .then_some(Feats {
                progress,
                unlocked,
                most_ever: self.most_ever,
            })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OutfitData {
    worn: [u8; 4],
    found: Vec<u8>,
}

impl From<&Outfit> for OutfitData {
    fn from(outfit: &Outfit) -> Self {
        Self {
            worn: outfit.worn,
            found: outfit.found.clone(),
        }
    }
}

impl OutfitData {
    pub fn into_outfit(self) -> Option<Outfit> {
        let count = registry::cosmetics().len();
        let known = |&number: &u8| usize::from(number) < count;

        (self.found.len() <= count && self.worn.iter().all(known)).then_some(Outfit {
            worn: self.worn,
            found: self.found,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BundleData {
    counts: [u8; 10],
    complete: bool,
    collected: bool,
}

impl From<BundleState> for BundleData {
    fn from(state: BundleState) -> Self {
        Self {
            counts: state.counts,
            complete: state.complete,
            collected: state.collected,
        }
    }
}

impl From<BundleData> for BundleState {
    fn from(data: BundleData) -> Self {
        Self {
            counts: data.counts,
            complete: data.complete,
            collected: data.collected,
        }
    }
}

/// All of it, for a guest who joins.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct StoryData {
    people: Vec<(u32, PersonData)>,
    feats: FeatsData,
    outfit: OutfitData,
    bundles: [BundleData; 8],
    books: Vec<u32>,
}

impl StoryData {
    pub(crate) fn of(world: &World) -> Self {
        Self {
            people: world
                .people()
                .map(|(id, person)| (id, person.into()))
                .collect(),
            feats: world.feats().into(),
            outfit: world.outfit().into(),
            bundles: world.bundles().map(BundleData::from),
            books: world.books().iter().copied().collect(),
        }
    }

    /// `None` if the values make no sense.
    pub(crate) fn tell(self, world: &mut World) -> Option<()> {
        if self.people.len() > MAX_PEOPLE || self.books.len() > MAX_PEOPLE {
            return None;
        }

        for (id, person) in self.people {
            world.set_person(id, person.into_person()?);
        }

        world.set_feats(self.feats.into_feats()?);
        world.set_outfit(self.outfit.into_outfit()?);
        world.set_bundles(self.bundles.map(BundleState::from));

        world.apply(forager_sim::Change::Books(self.books));

        Some(())
    }
}
