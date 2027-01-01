//! The shapes of the tables of people, bundles and cosmetics.

/// Someone who can be talked to.
#[derive(Debug, PartialEq)]
pub struct Npc {
    pub object: &'static str,
    /// What the keys of their lines start with, before the number.
    pub lines: &'static str,
    /// The quest and state they are made with.
    pub start: (&'static str, &'static str),
    pub quests: &'static [Quest],
}

#[derive(Debug, PartialEq)]
pub struct Quest {
    pub name: &'static str,
    /// The first is what a state the quest lacks falls back to.
    pub states: &'static [State],
}

#[derive(Debug, PartialEq)]
pub struct State {
    pub name: &'static str,
    pub lines: &'static [u16],
    pub next: Option<&'static str>,
    /// Item number and count taken on talking.
    pub requirement: Option<(u16, u32)>,
    /// One line drawn at random instead of all of them.
    pub random: bool,
    /// What happens once the talk is over.
    pub outcome: Option<Outcome>,
}

#[derive(Debug, PartialEq)]
pub struct Outcome {
    pub rewards: &'static [Reward],
    /// The quest and state they go on with.
    pub then: Option<(&'static str, &'static str)>,
}

/// Places are offsets from the person.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reward {
    Chest {
        at: (f32, f32),
        /// The gear it holds; without, what any big chest holds.
        item: Option<u16>,
        /// Opens without a key.
        free: bool,
    },
    SmallChest(f32, f32),
    /// Item number and count dropped at their feet.
    Drop(u16, u32),
    /// The feat of this number is done.
    Feat(u8),
    /// Counts towards the feat for finishing every quest.
    Completed,
    /// The wizard's brothers appear.
    Challenge,
}

#[derive(Debug, PartialEq)]
pub struct Bundle {
    /// In the museum.
    pub position: (f32, f32),
    /// The frame of `sprSkills` it shows.
    pub picture: u8,
    /// Item number and how many of it.
    pub slots: &'static [(u16, u8)],
    /// Where donated items are shown once their slot is full.
    pub showcases: &'static [((f32, f32), u16)],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Head,
    Body,
    Backpack,
    Wings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlock {
    Always,
    /// With the feat of this number.
    Feat(u8),
    /// By having completed enough feats in any game.
    Veteran,
    /// Only if a save already says so.
    Saved,
}

#[derive(Debug, PartialEq)]
pub struct Cosmetic {
    /// How saves spell it.
    pub key: &'static str,
    pub slot: Slot,
    /// Standing and walking.
    pub sprites: Option<(&'static str, &'static str)>,
    pub unlock: Unlock,
}
