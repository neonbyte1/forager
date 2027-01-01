//! What a save keeps of people, feats, cosmetics, the museum and other things of
//! the story.

use forager_save::{Field, SaveFile, Value};
use forager_sim::Feats;

use super::whole;

pub(crate) const FEATS_UNLOCKED: &str = "FeatsUnlocked";
pub(crate) const FEATS_PROGRESS: &str = "FeatsProgress";
pub(crate) const FEATS_COMPLETED: &str = "FeatsCompleted";
pub(crate) const SCROLL_TIMER: &str = "ScrollTimer";
pub(crate) const HINTS: &str = "Hints";
pub(crate) const PLAYTIME: &str = "Playtime";
pub(crate) const DROPS_CHEST: &str = "DropsChest";

/// The story's part of a save's globals.
#[derive(Clone, Debug, Default)]
pub struct Saga {
    pub feats: Feats,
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

#[cfg(test)]
mod tests;
