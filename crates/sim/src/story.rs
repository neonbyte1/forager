//! What is not about surviving: the people and their quests, feats, the museum,
//! cosmetics, the trader and the small things of rooms. Rules are those of Forager
//! 4.1.9.

use crate::map::Area;
use crate::{Object, PlayerId, World};

pub(crate) use self::feats::feat;
pub use self::feats::{FEATS, Feats};

mod collecting;
mod feats;

#[derive(Default)]
pub(crate) struct Story {
    feats: Feats,
    /// The bars of the feats as guests were last told.
    reported: Option<[u16; FEATS]>,
    /// Ticks the game was ever played.
    playtime: u32,
    /// Whether nobody was hurt since a dungeon was entered.
    unscarred: bool,
}

impl World {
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
            "objMagicDeer" => self.feat_done(feat::GREEDY),
            "objGiantBeet" if !stands(self, "objGiantBeetSmaller") => self.feat_done(feat::BEETS),
            "objGiantBeetSmaller" if !stands(self, "objGiantBeet") => self.feat_done(feat::BEETS),
            "objGrave" => self.feat_add(feat::GRAVES, 1.0),
            _ => {}
        }
    }
}

/// Whether the interact key does something with an object of this name, besides
/// what else can be used.
pub(crate) fn interactive(name: &str) -> bool {
    [].contains(&name)
}
