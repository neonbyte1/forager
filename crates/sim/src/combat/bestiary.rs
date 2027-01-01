//! Every kind of enemy: its numbers and what it leaves behind. Values are those of
//! Forager 4.1.9.

use crate::rng::Rng;

/// A big skeleton has this many times the health.
pub(crate) const BIG_HEALTH: f32 = 2.0;
const GREAT_SKULL: &str = "Forager.greatskull";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Species {
    Slime,
    Boar,
    UndeadBoar,
    Skeleton,
    Archer,
    Demon,
    ThunderSpirit,
    ThunderBoss,
    Watcher,
    ElectricSpikes,
    Spikes,
    Wizrob,
    WizrobBoss,
    FloatingSkull,
    DemonBoss,
}

/// The numbers of a kind.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stats {
    pub health: f32,
    /// Hearts a blow takes.
    pub damage: u8,
    /// Ticks between attacks.
    pub cooldown: u16,
    /// Experience for each point of full health.
    pub experience: f32,
    /// Pixels walked per tick, slowest and fastest.
    pub speed: (f32, f32),
}

const fn stats(
    health: f32,
    damage: u8,
    cooldown: u16,
    experience: f32,
    speed: (f32, f32),
) -> Stats {
    Stats {
        health,
        damage,
        cooldown,
        experience,
        speed,
    }
}

/// An item and how many of it.
pub(crate) type Stack = (&'static str, u32);

/// A pile of random picks a boss leaves.
const BOSS_PICKS: [(Species, u32, &[&str]); 2] = [
    (
        Species::ThunderBoss,
        8,
        &[
            "Forager.thunderstrike",
            "Forager.steel",
            "Forager.steel",
            "Forager.royalsteel",
            "Forager.ironingot",
            "Forager.steel",
        ],
    ),
    (
        Species::WizrobBoss,
        12,
        &[
            "Forager.leather",
            "Forager.topaz",
            "Forager.ruby",
            "Forager.amethyst",
            "Forager.emerald",
        ],
    ),
];

impl Species {
    pub const ALL: [Self; 15] = [
        Self::Slime,
        Self::Boar,
        Self::UndeadBoar,
        Self::Skeleton,
        Self::Archer,
        Self::Demon,
        Self::ThunderSpirit,
        Self::ThunderBoss,
        Self::Watcher,
        Self::ElectricSpikes,
        Self::Spikes,
        Self::Wizrob,
        Self::WizrobBoss,
        Self::FloatingSkull,
        Self::DemonBoss,
    ];

    /// The game's object of this kind.
    pub const fn object_name(self) -> &'static str {
        match self {
            Self::Slime => "objSlime",
            Self::Boar => "objBoar",
            Self::UndeadBoar => "objUndeadBoar",
            Self::Skeleton => "objSkeleton",
            Self::Archer => "objSkeletonArcher",
            Self::Demon => "objDemon",
            Self::ThunderSpirit => "objThunderSpirit",
            Self::ThunderBoss => "objThunderSpiritBoss",
            Self::Watcher => "objWatcher",
            Self::ElectricSpikes => "objElectricSpikes",
            Self::Spikes => "objSpikes",
            Self::Wizrob => "objWizrob",
            Self::WizrobBoss => "objWizrobBoss",
            Self::FloatingSkull => "objFloatingSkull",
            Self::DemonBoss => "objDemonBoss",
        }
    }

    pub fn of(object: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|species| species.object_name() == object)
    }

    /// The picture of one standing, which the save names.
    pub const fn sprite(self) -> &'static str {
        match self {
            Self::Slime => "sprSlime",
            Self::Boar => "sprBoarIdle",
            Self::UndeadBoar => "sprUndeadBoarIdle",
            Self::Skeleton => "sprSkeletonIdle",
            Self::Archer => "sprSkeletonArcherIdle",
            Self::Demon => "sprDemonWalk",
            Self::ThunderSpirit => "sprThunderSpirit",
            Self::ThunderBoss => "sprThunderSpirirtBoss",
            Self::Watcher => "sprWatcher",
            Self::ElectricSpikes => "sprElectricSpikes",
            Self::Spikes => "sprSpikes",
            Self::Wizrob => "sprWizrob",
            Self::WizrobBoss => "sprIceWizardBoss",
            Self::FloatingSkull => "sprFloatingSkull",
            Self::DemonBoss => "sprDemonBossWalk",
        }
    }

    /// The value the save keeps in an enemy's `Enemy` field: the game stores the
    /// number of the kind as the name of the item with that number.
    pub const fn save_tag(self) -> &'static str {
        match self {
            Self::Slime => "Forager.wood",
            Self::Boar => "Forager.ironore",
            Self::UndeadBoar => "Forager.goldore",
            Self::Skeleton => "Forager.coal",
            Self::Archer => "Forager.coalalt",
            Self::Demon => "Forager.fiber",
            Self::ThunderSpirit => "Forager.bone",
            Self::ThunderBoss => "Forager.jelly",
            Self::Watcher => "Forager.bottledtorchbug",
            Self::ElectricSpikes => "Forager.bottledbeetle",
            Self::Spikes => "Forager.nightshade",
            Self::Wizrob => "Forager.bottledbutterfly",
            Self::WizrobBoss => "Forager.lavender",
            Self::FloatingSkull => "Forager.bottleddeathmoth",
            Self::DemonBoss => "Forager.poop",
        }
    }

    pub const fn is_boss(self) -> bool {
        matches!(self, Self::ThunderBoss | Self::WizrobBoss | Self::DemonBoss)
    }

    pub(crate) const fn stats(self) -> Stats {
        match self {
            Self::Slime => stats(5.0, 1, 180, 1.0, (0.8, 1.0)),
            Self::Boar => stats(8.0, 1, 240, 1.0, (0.3, 0.5)),
            Self::UndeadBoar => stats(16.0, 1, 120, 1.0, (0.4, 0.8)),
            Self::Skeleton => stats(6.0, 1, 180, 1.0, (0.2, 0.3)),
            Self::Archer => stats(6.0, 2, 180, 1.0, (0.2, 0.3)),
            Self::Demon => stats(24.0, 1, 180, 1.0, (0.8, 1.2)),
            Self::ThunderSpirit => stats(20.0, 1, 180, 0.5, (0.0, 0.0)),
            Self::ThunderBoss => stats(300.0, 1, 240, 0.25, (0.0, 0.0)),
            Self::Watcher => stats(32.0, 1, 210, 0.5, (0.0, 0.0)),
            Self::ElectricSpikes => stats(15.0, 1, 0, 0.5, (1.2, 1.2)),
            Self::Spikes => stats(8.0, 3, 180, 1.0, (0.0, 0.0)),
            Self::Wizrob => stats(24.0, 1, 120, 0.5, (0.5, 1.0)),
            Self::WizrobBoss => stats(500.0, 1, 360, 0.5, (0.0, 0.0)),
            Self::FloatingSkull => stats(24.0, 1, 120, 0.5, (0.5, 1.0)),
            Self::DemonBoss => stats(700.0, 1, 180, 1.0, (0.01, 0.01)),
        }
    }

    pub(crate) fn experience(self, max_health: f32) -> u32 {
        (max_health * self.stats().experience).floor() as u32
    }

    /// What one of this kind leaves, before what multiplies gathering.
    pub(crate) fn loot(self, big: bool, rng: &mut Rng) -> Vec<Stack> {
        let mut loot = match self {
            Self::Slime => vec![("Forager.jelly", 1)],
            Self::Boar => vec![("Forager.meat", 1), ("Forager.hide", 1)],
            Self::UndeadBoar | Self::Skeleton | Self::Archer => vec![("Forager.bone", 1)],
            Self::Demon => vec![("Forager.demonhorn", 1)],
            Self::ThunderSpirit | Self::ElectricSpikes => vec![("Forager.ironingot", 1)],
            Self::Watcher => vec![("Forager.steel", 1)],
            Self::Spikes => vec![("Forager.spiketrap", 1)],
            Self::Wizrob => vec![("Forager.leather", 1)],
            Self::FloatingSkull => vec![("Forager.bone", 4)],
            Self::DemonBoss => vec![
                ("Forager.demonhorn", 5),
                ("Forager.meat", 5),
                ("Forager.ruby", 5),
            ],
            Self::ThunderBoss | Self::WizrobBoss => Vec::new(),
        };

        if let Some(&(_, picks, items)) = BOSS_PICKS.iter().find(|&&(boss, ..)| boss == self) {
            loot.extend((0..picks).filter_map(|_| rng.pick(items).map(|item| (item, 1))));
        }

        if big {
            loot.push((GREAT_SKULL, 1));
        }

        loot
    }
}
