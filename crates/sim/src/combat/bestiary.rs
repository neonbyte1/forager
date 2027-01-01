//! Every kind of enemy: its numbers and what it leaves behind. Values are those of
//! Forager 4.1.9.

use crate::TILE;
use crate::combat::Pose;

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
    SlimeKing,
    SkeletonKing,
    DarkBeet,
    ToxicGuardian,
    /// What the toxic guardian leaves lying, which bursts unless broken in time.
    ToxicCrystal,
}

/// The numbers of a kind.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stats {
    pub health: f32,
    /// Hearts a blow takes.
    pub damage: u8,
    /// Ticks between attacks, the shortest and the longest.
    pub cooldown: (u32, u32),
    /// Experience for each point of full health, the least and the most.
    pub experience: (f32, f32),
}

const fn stats(health: f32, damage: u8, cooldown: (u32, u32), experience: (f32, f32)) -> Stats {
    Stats {
        health,
        damage,
        cooldown,
        experience,
    }
}

/// The numbers of the big kind of skeleton, which differ from the small one's.
pub(crate) const BIG_HEALTH: f32 = 30.0;
pub(crate) const BIG_DAMAGE: u8 = 2;
pub(crate) const BIG_EXPERIENCE: (u32, u32) = (30, 60);
/// How much larger than its picture the slime king is.
const KING_SCALE: f32 = 1.5;

/// An item a kill leaves: how many at least and at most, and whether lighthouses
/// add to it.
#[derive(Clone, Copy)]
pub(crate) struct Roll {
    pub item: &'static str,
    pub count: (u32, u32),
    pub lit: bool,
}

const fn lit(item: &'static str, low: u32, high: u32) -> Roll {
    Roll {
        item,
        count: (low, high),
        lit: true,
    }
}

const fn unlit(item: &'static str, low: u32, high: u32) -> Roll {
    Roll {
        item,
        count: (low, high),
        lit: false,
    }
}

const BONES: &[Roll] = &[lit("Forager.bone", 1, 2)];
const BIG_BONES: &[Roll] = &[lit("Forager.bone", 3, 4), lit("Forager.greatskull", 1, 1)];
const JELLY: &[Roll] = &[lit("Forager.jelly", 1, 2)];
const HIDE: Roll = unlit("Forager.hide", 1, 4);
const BOAR: &[Roll] = &[lit("Forager.meat", 1, 2), HIDE];
const ROAST_BOAR: &[Roll] = &[lit("Forager.cookedmeat", 1, 2), HIDE];
const HORNS: &[Roll] = &[lit("Forager.demonhorn", 1, 2)];
const INGOTS: &[Roll] = &[unlit("Forager.ironingot", 1, 2)];
const LEATHER: &[Roll] = &[unlit("Forager.leather", 1, 2)];
const SKULL_BONES: &[Roll] = &[unlit("Forager.bone", 4, 8)];

impl Species {
    pub const ALL: [Self; 20] = [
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
        Self::SlimeKing,
        Self::SkeletonKing,
        Self::DarkBeet,
        Self::ToxicGuardian,
        Self::ToxicCrystal,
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
            Self::SlimeKing => "objSlimeKing",
            Self::SkeletonKing => "objSkeletonKing",
            Self::DarkBeet => "objDarkBeet",
            Self::ToxicGuardian => "objToxicGuardian",
            Self::ToxicCrystal => "objToxicCrystal",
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
            Self::SlimeKing => "sprSlimeKing",
            Self::SkeletonKing => "sprSkeletonKingIdle",
            Self::DarkBeet => "sprDarkBeetIdle",
            Self::ToxicGuardian => "sprToxicGuardianIdle",
            Self::ToxicCrystal => "sprToxicCrystal",
        }
    }

    /// The picture it collides by while in a pose, where that changes its shape.
    pub(crate) const fn pose_sprite(self, pose: Pose) -> &'static str {
        match (self, pose) {
            (Self::Boar, Pose::Walk) => "sprBoarWalk",
            (Self::Boar, Pose::Attack) => "sprBoarCharge",
            (Self::UndeadBoar, Pose::Walk) => "sprUndeadBoarWalk",
            (Self::UndeadBoar, Pose::Attack) => "sprUndeadBoarCharge",
            _ => self.sprite(),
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
            Self::SlimeKing => "Forager.stone",
            Self::SkeletonKing => "Forager.flower",
            Self::DarkBeet => "Forager.crystal",
            Self::ToxicGuardian => "Forager.demonhorn",
            // No enemy to the game, and never saved.
            Self::ToxicCrystal => "",
        }
    }

    /// How many times its picture's size it is drawn and struck at.
    pub const fn scale(self) -> f32 {
        if matches!(self, Self::SlimeKing) {
            KING_SCALE
        } else {
            1.0
        }
    }

    pub const fn is_boss(self) -> bool {
        matches!(self, Self::ThunderBoss | Self::WizrobBoss | Self::DemonBoss) || self.is_overlord()
    }

    /// The bosses a sigil summons.
    pub const fn is_overlord(self) -> bool {
        matches!(
            self,
            Self::SlimeKing | Self::SkeletonKing | Self::DarkBeet | Self::ToxicGuardian
        )
    }

    /// Ice holds them a tenth as long.
    pub(crate) const fn shrugs_ice(self) -> bool {
        matches!(
            self,
            Self::ThunderBoss | Self::WizrobBoss | Self::DemonBoss | Self::SkeletonKing
        )
    }

    /// Neither tool nor blow reaches a natural spike.
    pub(crate) const fn unbreakable(self) -> bool {
        matches!(self, Self::Spikes)
    }

    /// The number of tiles of a room's boss, used for its box before `data.win` says.
    pub(crate) const fn fallback_half(self) -> f32 {
        if self.is_overlord() { TILE } else { TILE * 0.5 }
    }

    pub(crate) const fn stats(self) -> Stats {
        match self {
            Self::Slime => stats(5.0, 1, (180, 300), (1.0, 2.0)),
            Self::Boar => stats(8.0, 1, (240, 240), (1.0, 2.0)),
            Self::UndeadBoar => stats(16.0, 1, (120, 120), (1.0, 2.0)),
            Self::Skeleton => stats(6.0, 1, (180, 180), (1.0, 2.0)),
            Self::Archer => stats(6.0, 2, (180, 180), (1.0, 2.0)),
            Self::Demon => stats(24.0, 1, (180, 180), (1.0, 2.0)),
            Self::ThunderSpirit => stats(20.0, 1, (180, 360), (0.5, 1.0)),
            Self::ThunderBoss => stats(300.0, 1, (240, 460), (0.25, 0.5)),
            Self::Watcher => stats(32.0, 1, (0, 0), (0.5, 1.0)),
            Self::ElectricSpikes => stats(15.0, 1, (0, 0), (0.5, 1.0)),
            Self::Spikes => stats(8.0, 3, (0, 0), (1.0, 2.0)),
            Self::Wizrob => stats(24.0, 1, (120, 240), (0.5, 2.0)),
            Self::WizrobBoss => stats(500.0, 1, (360, 360), (0.5, 1.0)),
            Self::FloatingSkull => stats(24.0, 1, (120, 240), (0.5, 1.0)),
            Self::DemonBoss => stats(700.0, 1, (180, 180), (1.0, 2.0)),
            Self::SlimeKing => stats(1500.0, 3, (180, 180), (0.5, 1.0)),
            Self::SkeletonKing => stats(3000.0, 4, (180, 180), (0.5, 1.0)),
            Self::DarkBeet => stats(5000.0, 5, (360, 360), (0.5, 1.0)),
            Self::ToxicGuardian => stats(4000.0, 4, (180, 180), (0.5, 1.0)),
            Self::ToxicCrystal => stats(3.0, 0, (0, 0), (0.0, 0.0)),
        }
    }

    /// What one of this kind leaves, but for the piles of the bosses.
    pub(crate) const fn loot(self, big: bool, burning: bool) -> &'static [Roll] {
        match self {
            Self::Slime => JELLY,
            Self::Boar if burning => ROAST_BOAR,
            Self::Boar => BOAR,
            Self::UndeadBoar => BONES,
            Self::Skeleton | Self::Archer if big => BIG_BONES,
            Self::Skeleton | Self::Archer => BONES,
            Self::Demon => HORNS,
            Self::ThunderSpirit | Self::ElectricSpikes => INGOTS,
            Self::Wizrob => LEATHER,
            Self::FloatingSkull => SKULL_BONES,
            // The rest is rolled where they die.
            Self::Watcher
            | Self::Spikes
            | Self::ThunderBoss
            | Self::WizrobBoss
            | Self::DemonBoss
            | Self::SlimeKing
            | Self::SkeletonKing
            | Self::DarkBeet
            | Self::ToxicGuardian
            | Self::ToxicCrystal => &[],
        }
    }
}
