//! Talking: the state machine of quests, their rewards, `HopFrog`'s trivia and the
//! wizard's challenge.

use glam::vec2;

use super::feats::feat;
use super::{Line, Speech};
use crate::combat::Species;
use crate::map::Area;
use crate::registry::{self, Npc, Outcome, Reward, State};
use crate::{CHEST, CHEST_SMALL, Change, Object, PlayerId, Sfx, Vec2, World, dungeon};

pub const HOP_FROG: &str = "objHopFrog";
pub(super) const ARCHAEOLOGIST: &str = "objArchaeologist";
const GHOST: &str = "objGhost";
const FAIRY_QUEEN: &str = "objFairyQueen";
pub(crate) const GIANT_CRYSTAL: &str = "objGiantCrystal";
const MINER: &str = "objMiner";
pub(super) const NONE: &str = "<noone>";
pub(super) const SEAL_NINE: &str = "Forager.SealNine";
/// The round after whose answer the frog leaves.
pub const TRIVIA_LAST_ROUND: u8 = 17;
/// The gap within which the ghost shows itself.
pub const GHOST_SIGHT: f32 = 8.0;
/// `8 + 8 * size`.
const REACH: f32 = 16.0;
const QUEEN_REACH: f32 = 24.0;
/// What a fresh greeting is worth to the feat for meeting everybody.
const MEETING: f64 = 7.7;
const QUEST_DONE: f64 = 6.67;
/// Where the wizard's brothers appear around where he stood.
const BROTHERS: [Vec2; 4] = [
    Vec2::new(0.0, -64.0),
    Vec2::new(0.0, 64.0),
    Vec2::new(-64.0, 0.0),
    Vec2::new(64.0, 0.0),
];
const ANSWERS: u8 = 3;
/// `Dialogue(array)` reads no further.
const SHOWN_LINES: usize = 4;

/// The record of a quest's state; of a state the quest lacks, its first.
pub(super) fn state_of(npc: &Npc, quest: &str, state: &str) -> Option<&'static State> {
    let quest = registry::npc(npc.object)?
        .quests
        .iter()
        .find(|found| found.name == quest)?;

    quest
        .states
        .iter()
        .find(|found| found.name == state)
        .or_else(|| quest.states.first())
}

impl World {
    /// Whether the interact key has something to say to this object right now.
    pub fn welcomes(&self, object: &Object) -> bool {
        if object.name == crate::BED {
            return self.bed_open(object);
        }

        if object.name == super::MUSEUM_BUNDLE {
            return self.bundle_open(object);
        }

        if object.name == super::BOOKCASE {
            return self.has_book(object.id);
        }

        let Some(person) = self.person(object) else {
            return true;
        };

        if person.listener.is_some() {
            return false;
        }

        if object.name == HOP_FROG {
            return person.round == 0;
        }

        if object.name == FAIRY_QUEEN && !self.clock.is_night() {
            return false;
        }

        if object.name == GHOST && !person.spoken && !self.anybody_near(object.area(), GHOST_SIGHT)
        {
            return false;
        }

        let met = person.requirement.is_none_or(|(item, count)| {
            registry::item_number(item).is_some_and(|item| self.stock(item.key) >= count)
        });

        person.quest.is_some() && person.state.is_some() && met
    }

    fn anybody_near(&self, area: Area, gap: f32) -> bool {
        self.players
            .values()
            .any(|player| area.gap(self.body.at(player.position)) <= gap)
    }

    /// Talks to a person. Says whether they had anything to say.
    pub(crate) fn talk(&mut self, player: PlayerId, object: &Object) -> bool {
        let Some(npc) = Self::npc_of(object) else {
            return false;
        };
        let reach = if object.name == FAIRY_QUEEN {
            QUEEN_REACH
        } else {
            REACH
        };

        if self
            .gap_to(player, object.area())
            .is_none_or(|gap| gap > reach)
            || !self.welcomes(object)
        {
            return false;
        }

        let Some(person) = self.person(object) else {
            return false;
        };

        if object.name == HOP_FROG {
            self.start_trivia(player, object.id);

            return true;
        }

        let (Some(quest), Some(state)) = (&person.quest, &person.state) else {
            return false;
        };
        let Some(record) = state_of(npc, quest, state) else {
            return false;
        };

        if !person.spoken {
            self.feat_add(feat::FRIENDLY, MEETING);
        }

        if let Some((item, count)) = person.requirement
            && let Some(item) = registry::item_number(item)
        {
            self.take(item.key, count);
            self.report_inventory();
        }

        let numbers: Vec<u16> = if record.random {
            self.rng.pick(record.lines).into_iter().collect()
        } else {
            record.lines.iter().take(SHOWN_LINES).copied().collect()
        };
        let lines = numbers
            .into_iter()
            .map(|number| Line::Key(format!("{}{number}", npc.lines)))
            .collect();
        let next = record.next.and_then(|next| {
            state_of(npc, quest, next).map(|state| (state.name, state.requirement))
        });

        if let Some(outcome) = &record.outcome {
            self.story.owed.insert(object.id, outcome);
        }

        self.change_person(object.id, |person| {
            person.spoken = true;
            person.listener = Some(player);

            if let Some((state, requirement)) = next {
                person.state = Some(state.to_owned());
                person.requirement = requirement;
            } else {
                person.quest = None;
                person.state = None;
                person.requirement = None;
            }
        });
        self.say(player, Some(object.id), lines, None);

        true
    }

    pub(crate) fn say(
        &mut self,
        to: PlayerId,
        speaker: Option<u32>,
        lines: Vec<Line>,
        question: Option<u8>,
    ) {
        self.changes.push(Change::Speech(Speech {
            to,
            speaker,
            lines,
            question,
        }));
    }

    /// A player has closed the box of what somebody told them.
    pub fn heard(&mut self, player: PlayerId, speaker: u32) {
        let listened = self
            .story
            .people
            .get(&speaker)
            .is_some_and(|person| person.listener == Some(player));

        if !listened {
            return;
        }

        let frog = self
            .map
            .objects()
            .iter()
            .any(|object| object.id == speaker && object.name == HOP_FROG);

        if frog {
            self.trivia_heard(player, speaker);

            return;
        }

        self.change_person(speaker, |person| person.listener = None);

        if let Some(outcome) = self.story.owed.remove(&speaker) {
            self.pay_out(speaker, outcome);
        }
    }

    /// What follows a talk.
    fn pay_out(&mut self, id: u32, outcome: &'static Outcome) {
        let Some(at) = self.place_of(id) else {
            return;
        };

        if let Some((quest, state)) = outcome.then {
            let npc = self
                .map
                .objects()
                .iter()
                .find(|object| object.id == id)
                .and_then(Self::npc_of);
            let requirement = npc
                .and_then(|npc| state_of(npc, quest, state))
                .and_then(|state| state.requirement);

            self.change_person(id, |person| {
                person.quest = Some(quest.to_owned());
                person.state = Some(state.to_owned());
                person.requirement = requirement;
            });
        }

        let fox = self
            .map
            .objects()
            .iter()
            .any(|object| object.id == id && object.name == super::foxmage::FOXMAGE);

        if fox {
            self.dab(id);
        }

        for &reward in outcome.rewards {
            match reward {
                Reward::Chest {
                    at: (x, y),
                    item,
                    free,
                } => self.gift(at + vec2(x, y), item, free),
                Reward::SmallChest(x, y) => {
                    self.spawn(CHEST_SMALL, at + vec2(x, y), 0);
                    self.cheer(at);
                }
                Reward::Drop(item, count) => {
                    if let Some(item) = registry::item_number(item) {
                        self.scatter(item.key, count, at, None, true);
                    }
                }
                Reward::Feat(id) => self.feat_done(id),
                Reward::Completed => self.feat_add(feat::QUESTS, QUEST_DONE),
                Reward::Challenge => self.summon_brothers(id, at),
            }
        }

        self.request_save();
    }

    fn cheer(&mut self, at: Vec2) {
        self.changes.push(Change::Solved(at));
        self.sound(Sfx::Secret);
    }

    /// A big chest somebody gives; none for gear that is already worn.
    fn gift(&mut self, at: Vec2, item: Option<u16>, free: bool) {
        let item = item.and_then(registry::item_number);

        if item.is_some_and(|item| self.wears_item(item.number)) {
            return;
        }

        self.spawn_with(CHEST, at, 0, |chest| {
            if free {
                chest.sprite = Some(dungeon::FREE_SPRITE.to_owned());
            }

            chest.riddle.socket = item.map(|item| item.key.to_owned());
        });
        self.cheer(at);
    }

    /// The challenger leaves and his brothers appear.
    fn summon_brothers(&mut self, id: u32, at: Vec2) {
        self.story.people.remove(&id);
        self.remove_object(id);
        self.sound(Sfx::Challenge);

        for offset in BROTHERS {
            let wizard = self.appear(Species::Wizrob, at + offset);

            self.set_chest_bearer(wizard);
        }
    }

    fn start_trivia(&mut self, player: PlayerId, frog: u32) {
        self.feat_add(feat::FRIENDLY, MEETING);

        let lines = registry::trivia_opening()
            .iter()
            .map(|number| Line::Key(format!("dialogueJester{number}")))
            .collect();

        self.change_person(frog, |person| {
            person.spoken = true;
            person.listener = Some(player);
        });
        self.say(player, Some(frog), lines, None);
    }

    /// Asks the question of the odd round the frog is at.
    fn ask(&mut self, player: PlayerId, frog: u32, round: u8) {
        let number = round / 2;

        if let Some(&(question, _)) = registry::trivia_rounds().get(usize::from(number)) {
            self.say(
                player,
                Some(frog),
                vec![Line::Key(format!("dialogueJester{question}"))],
                Some(number),
            );
        }
    }

    /// One of the three answers to the question that is open. None is right.
    pub fn answer(&mut self, player: PlayerId, frog: u32, choice: u8) {
        let round = self.story.people.get(&frog).map_or(0, |person| {
            if person.listener == Some(player) {
                person.round
            } else {
                0
            }
        });

        if round.is_multiple_of(2) || choice >= ANSWERS {
            return;
        }

        let Some(&(_, response)) = registry::trivia_rounds().get(usize::from(round / 2)) else {
            return;
        };
        let lines = response
            .iter()
            .map(|number| Line::Key(format!("dialogueJester{number}")))
            .collect();

        self.change_person(frog, |person| person.round = round + 1);
        self.say(player, Some(frog), lines, None);
    }

    /// The box of the opening or of a response closed: the next question, or the end.
    fn trivia_heard(&mut self, player: PlayerId, frog: u32) {
        let round = self
            .story
            .people
            .get(&frog)
            .map_or(0, |person| person.round);

        // A question waits for an answer, not for its box.
        if round % 2 == 1 {
            return;
        }

        let next = round + 1;

        if next < TRIVIA_LAST_ROUND {
            self.change_person(frog, |person| person.round = next);
            self.ask(player, frog, next);

            return;
        }

        let Some(at) = self.place_of(frog) else {
            return;
        };

        self.story.people.remove(&frog);
        self.remove_object(frog);
        self.spawn(CHEST, at, 0);
        self.cheer(at);
        self.feat_done(feat::JESTER);
        self.request_save();
    }

    /// Ends what somebody who leaves had going.
    pub(crate) fn stop_listening(&mut self, player: PlayerId) {
        let speakers: Vec<(u32, u8)> = self
            .story
            .people
            .iter()
            .filter(|(_, person)| person.listener == Some(player))
            .map(|(&id, person)| (id, person.round))
            .collect();

        for (id, round) in speakers {
            if round > 0 {
                // The frog starts over.
                self.change_person(id, |person| {
                    person.round = 0;
                    person.listener = None;
                });
            } else {
                self.heard(player, id);
            }
        }
    }

    /// What a destroyed giant crystal does to those who mined at it.
    pub(crate) fn crystal_gone(&mut self) {
        let miners: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == MINER)
            .map(|object| object.id)
            .collect();

        for id in miners {
            self.change_person(id, |person| {
                person.quest = Some("funny2".to_owned());
                person.state = Some("talk".to_owned());
            });
        }
    }

    /// With every bundle complete the archaeologist has his reward ready.
    pub(super) fn run_archaeologist(&mut self) {
        if !self.story.bundles.iter().all(|bundle| bundle.complete) {
            return;
        }

        let waiting: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == ARCHAEOLOGIST)
            .filter(|object| {
                self.person(object)
                    .is_some_and(|person| person.state.as_deref() == Some("notComplete"))
            })
            .map(|object| object.id)
            .collect();

        for id in waiting {
            self.change_person(id, |person| person.state = Some("complete".to_owned()));
        }
    }
}
