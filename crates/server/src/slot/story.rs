//! What a save keeps of people, feats, cosmetics, the museum and other things of
//! the story.

use forager_save::{Field, SaveFile, Value};
use forager_sim::{
    BUNDLE_SLOTS, BundleState, Feats, HOP_FROG, Outfit, Person, TRIVIA_LAST_ROUND, registry,
};

use super::{string, whole};

pub(crate) const FEATS_UNLOCKED: &str = "FeatsUnlocked";
pub(crate) const FEATS_PROGRESS: &str = "FeatsProgress";
pub(crate) const FEATS_COMPLETED: &str = "FeatsCompleted";
pub(crate) const COSMETIC_DATA: &str = "CosmeticData";
pub(crate) const COSMETIC_UNLOCKS: &str = "CosmeticUnlocks";
pub(crate) const BUNDLES: &str = "Bundles";
pub(crate) const SCROLL_TIMER: &str = "ScrollTimer";
pub(crate) const HINTS: &str = "Hints";
pub(crate) const PLAYTIME: &str = "Playtime";
pub(crate) const COUNTS: &str = "Counts";
pub(crate) const COMPLETE: &str = "Complete";
pub(crate) const COLLECTED: &str = "Collected";
pub(crate) const QUEST: &str = "Quest";
pub(crate) const STATE: &str = "State";
pub(crate) const SPOKEN: &str = "HasSpoken";
pub(crate) const REQUIREMENT: &str = "ItemRequirement";
pub(crate) const DROPS_CHEST: &str = "DropsChest";
/// What the save writes for no quest or state.
pub(crate) const NOBODY: &str = "<noone>";

/// The story's part of a save's globals.
#[derive(Clone, Debug, Default)]
pub struct Saga {
    pub feats: Feats,
    pub outfit: Outfit,
    pub bundles: [BundleState; 8],
    pub scroll_timer: u16,
    pub hints: [bool; 4],
    pub playtime: u32,
}

fn list<'a>(save: &SaveFile, fields: &'a [Field], name: &str) -> &'a [Value] {
    match save.value(fields, name) {
        Some(Value::Array { items, .. }) => items,
        _ => &[],
    }
}

fn truth(save: &SaveFile, fields: &[Field], name: &str) -> bool {
    matches!(save.value(fields, name), Some(Value::Bool(1..)))
}

fn set(save: &SaveFile, fields: &[Field], name: &str) -> Vec<u16> {
    match save.value(fields, name) {
        Some(Value::Bits { len, bytes }) => super::set_bits(*len, bytes).collect(),
        _ => Vec::new(),
    }
}

/// A value the save lacks is that of a new game.
pub(crate) fn saga(game: &SaveFile, globals: &[Field]) -> Saga {
    let mut saga = Saga::default();

    for number in set(game, globals, FEATS_UNLOCKED) {
        if let Some(unlocked) = saga.feats.unlocked.get_mut(usize::from(number)) {
            *unlocked = true;
        }
    }

    for (progress, value) in saga
        .feats
        .progress
        .iter_mut()
        .zip(list(game, globals, FEATS_PROGRESS))
    {
        if let Value::F32(saved) = *value
            && saved.is_finite()
        {
            *progress = saved.into();
        }
    }

    saga.outfit = outfit(game, globals);

    if let Some(Value::Records(records)) = game.value(globals, BUNDLES) {
        for (bundle, record) in saga.bundles.iter_mut().zip(records) {
            for (count, value) in bundle
                .counts
                .iter_mut()
                .zip(list(game, record, COUNTS).iter().take(BUNDLE_SLOTS))
            {
                *count = whole(value).and_then(|n| u8::try_from(n).ok()).unwrap_or(0);
            }

            bundle.complete = truth(game, record, COMPLETE);
            bundle.collected = truth(game, record, COLLECTED);
        }
    }

    saga.scroll_timer = game
        .value(globals, SCROLL_TIMER)
        .and_then(whole)
        .and_then(|ticks| u16::try_from(ticks).ok())
        .unwrap_or(0);

    for (hint, value) in saga.hints.iter_mut().zip(list(game, globals, HINTS)) {
        *hint = matches!(value, Value::Bool(1..));
    }

    if let Some(&Value::U32(ticks)) = game.value(globals, PLAYTIME) {
        saga.playtime = ticks;
    }

    saga
}

/// The number of the cosmetic a save spells this way.
pub(crate) fn cosmetic_of(key: &str) -> Option<u8> {
    registry::cosmetics()
        .iter()
        .position(|cosmetic| cosmetic.key == key)
        .and_then(|number| u8::try_from(number).ok())
}

/// A name the game no longer knows leaves the slot as a new character has it.
fn outfit(game: &SaveFile, globals: &[Field]) -> Outfit {
    let mut outfit = Outfit {
        found: set(game, globals, COSMETIC_UNLOCKS)
            .into_iter()
            .filter_map(|number| u8::try_from(number).ok())
            .collect(),
        ..Outfit::default()
    };

    for (worn, value) in outfit
        .worn
        .iter_mut()
        .zip(list(game, globals, COSMETIC_DATA))
    {
        if let Some(number) = string(value).as_deref().and_then(cosmetic_of) {
            *worn = number;
        }
    }

    outfit
}

/// What a person's record says, `None` for what is no person's.
pub(crate) fn person(save: &SaveFile, record: &[Field], name: &str) -> Option<Person> {
    registry::npc(name)?;

    let text = |field| {
        save.value(record, field)
            .and_then(string)
            .filter(|text| text != NOBODY)
    };
    let mut person = Person {
        state: text(STATE),
        spoken: truth(save, record, SPOKEN),
        ..Person::default()
    };

    if name == HOP_FROG {
        let round = save
            .value(record, QUEST)
            .and_then(whole)
            .and_then(|round| u8::try_from(round).ok())
            .unwrap_or(0);

        // A game left during the trivia starts it over.
        person.round = if round >= TRIVIA_LAST_ROUND { round } else { 0 };
    } else {
        person.quest = text(QUEST);
    }

    if let [item, count] = list(save, record, REQUIREMENT)
        && let (Some(item), Some(count)) = (whole(item), whole(count))
    {
        person.requirement = u16::try_from(item).ok().zip(u32::try_from(count).ok());
    }

    Some(person)
}

/// What a trader offered, with nothing of how many are left: the game rolls that
/// anew.
pub(crate) fn offers(save: &SaveFile, record: &[Field]) -> Vec<(u16, u32)> {
    list(save, record, "Items")
        .iter()
        .zip(list(save, record, "Values"))
        .map(|(id, price)| {
            let item = string(id)
                .and_then(|key| registry::item_of(&key))
                .map(|item| item.number);
            let price = whole(price).and_then(|price| u32::try_from(price).ok());

            (item.unwrap_or(0), price.unwrap_or(0))
        })
        .collect()
}

#[cfg(test)]
mod tests;
