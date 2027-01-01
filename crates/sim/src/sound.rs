//! What can be heard of the world. The rules only name what happened; which recording
//! plays, how loud and at what pitch is the listener's business.

use std::collections::BTreeMap;

use glam::Vec2;

use crate::gear::Tool;
use crate::{Command, Object, PlayerId, World, registry};

/// Ticks between two steps heard of somebody walking.
const STEP_TICKS: u8 = 15;
pub(crate) const STAR_FRAGMENT: u16 = 211;
/// Gems and treasures that ring out when gathered, as ranges of item numbers.
const RARE_ITEMS: [(u16, u16); 4] = [(31, 34), (46, 52), (78, 81), (110, 110)];

macro_rules! sounds {
    ($($name:ident),+ $(,)?) => {
        /// Something that happened that makes a sound, after the original's play sites.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Sfx {
            $($name),+
        }

        impl Sfx {
            /// In the order of their numbers.
            pub const ALL: &[Self] = &[$(Self::$name),+];
        }
    };
}

sounds!(
    HitWood,
    HitRock,
    HitHerb,
    StarMined,
    StarBroken,
    RockClang,
    TreeDown,
    RockDown,
    HerbDown,
    BridgeDown,
    RockShatter,
    LandfillRemoved,
    ResourceSpawn,
    GemDrop,
    StarDrop,
    CoinSpawn,
    Swing,
    PickSwing,
    HeavySwing,
    LiftFloor,
    Step,
    Roll,
    Dodge,
    Hurt,
    Heal,
    PetSoothed,
    LevelUp,
    FairyHeal,
    NewBuff,
    ShrineBoon,
    BloodSacrifice,
    Eat,
    Drink,
    Scroll,
    Sigil,
    OrbSpent,
    Coin,
    Pickup,
    RarePickup,
    KeyPickup,
    StarPickup,
    DroidStarted,
    Secret,
    Shovel,
    Plant,
    Water,
    Unpaint,
    Liquid,
    Critter,
    Hammer,
    RepairKit,
    NuclearUpgrade,
    PoisonShot,
    PoisonHit,
    ToxinHit,
    EnemyHit,
    BowDraw,
    BowRelease,
    BowCharged,
    BowFull,
    Arrow,
    SiegeArrow,
    NuclearArrow,
    ThunderRod,
    IceBolt,
    Fireball,
    Summon,
    Freeze,
    BombPlace,
    Explosion,
    AtomicBoom,
    Zap,
    SlimeDown,
    KingSlimeDown,
    SlimeJump,
    SlimeLand,
    KingJump,
    KingLand,
    BoarCharge,
    BoarDown,
    UndeadCharge,
    UndeadDown,
    SkeletonAttack,
    SkeletonDown,
    ArcherDown,
    SkullDown,
    DemonSpawn,
    DemonAttack,
    DemonYell,
    DemonDown,
    WizrobDown,
    SpiritDash,
    SpiritRecoil,
    Spikes,
    WatcherFired,
    BoneCatch,
    BoneAttack,
    BoneSpawn,
    BoneKingDown,
    BeetBurst,
    BeetShot,
    BeetCircle,
    BeetBurrow,
    BeetUnburrow,
    BeetDown,
    CrystalToss,
    CrystalRing,
    GuardianLaserFire,
    UseStructure,
    Challenge,
    FeatUnlocked,
    ChooseSkill,
    Collect,
    FishTaken,
    ChestDrop,
    ChestSpawn,
    ChestOpen,
    SmallChestOpen,
    CraftAccept,
    Built,
    MadeAnvil,
    MadeFurnace,
    MadeSewing,
    MadeCooking,
    MadeInscription,
    MadeFactory,
    MadeMill,
    MadePress,
    MadeSigil,
    MadeCauldron,
    MadeNuclear,
    MarketBuy,
    MarketSell,
    BuyLand,
    DroidOut,
    DroidIn,
    PowerUp,
    PowerDown,
    MiningLaser,
    DroidLaser,
    SlotTick,
    SlotLow,
    SlotMiddle,
    SlotHigh,
    SlotLost,
    Poop,
    CowDies,
    ChickenDies,
    SheepDies,
    DeerDies,
    DeerDiesSheep,
    CowMilked,
    CowFed,
    ChickenFed,
    SheepFed,
    DeerFed,
    DeerFedSheep,
    PetDog,
    PetCat,
    PetChicken,
    CastOut,
    ReelIn,
    Splash,
    Missed,
    Bite,
    CatchTaken,
    PillarDown,
    PillarDownLow,
    PillarDownHigh,
    PillarFail,
    Bell1,
    Bell2,
    Bell3,
    Torch,
    ElectricHit,
    ReceptorOn,
    ReceptorOff,
    Terminal,
    StarCalled,
    StarImpact,
    LocomotiveBoard,
    Horn,
    VoidPortalOpen,
    VoidPortalClose,
    VoidChestSpawn,
    VoidChestOpen,
    DroidCollect,
    DroidFish,
    DroidChest,
    HitSlime,
    CrystalBurst,
);

/// What structures sound like wood when struck; every other one like rock.
const WOODEN: [&str; 16] = [
    "objBallista",
    "objBed",
    "objBeetStatue",
    "objBench",
    "objCarpentryStation",
    "objDisplayCase",
    "objFairyStatue",
    "objFishTrap",
    "objFlowerPot",
    "objInscriptionTable",
    "objMarket",
    "objMill",
    "objSewingStation",
    "objSigilMaker",
    "objThrone",
    "objTorch",
];
const WOOD_THINGS: [&str; 10] = [
    "objTree",
    "objBonePile",
    "objBookcase",
    "objBloodAltar",
    "objSignpost",
    "objWardrobe",
    "objTreasureChest",
    "objTreasureChestSmall",
    "objTreasureChestSmallFrozen",
    "objTreasureChestVoid",
];
/// What stands in puzzles and dungeons and rings like rock when struck.
const PROPS: [&str; 17] = [
    "objBell",
    "objDungeonLantern",
    "objEyeStatue",
    "objFireTempleBrazier",
    "objFrozenChest",
    "objGemSocketPillar",
    "objMinecart",
    "objMirror",
    "objObelisk",
    "objPictographMonolith",
    "objPushDownPillar",
    "objReceptorBig",
    "objRunicPillar",
    "objSkullBrazier",
    "objSleepingStatue",
    "objSlimePortal",
    "objVolcanoPushDownPillar",
];
/// A training dummy sounds of flesh, as a giant beet does.
const DUMMY: &str = "objDummy";
const ROCKS: [&str; 10] = [
    "objRock",
    "objDesertRock",
    "objObsidianRock",
    "objUraniumRock",
    "objVoidstoneRock",
    "objVolcanoRock",
    "objVolcanoRockBig",
    "objCrystal",
    "objGiantCrystal",
    "objGrave",
];
const HERBS: [&str; 13] = [
    "objBeet",
    "objBush",
    "objCactus",
    "objCinderbloom",
    "objCotton",
    "objFlower",
    "objLavender",
    "objNightshade",
    "objPumpkin",
    "objWheat",
    "objVoidRose",
    "objHotPepper",
    "objMushroom",
];
const GIANT_BEETS: &str = "objGiantBeet";
const STARFALL: &str = "objStarfall";
const CHESTS: &str = "objTreasureChest";
const CACTUS: &str = "objCactus";
const TREE: &str = "objTree";
const BONE_PILE: &str = "objBonePile";

/// Whether the game's data names a structure of the player's.
fn is_structure(name: &str) -> bool {
    registry::structure_of_object(name).is_some()
}

/// What a blow on an object sounds like, if anything.
pub(crate) fn hit_of(object: &Object) -> Option<Sfx> {
    let name = object.name.as_str();

    if name == STARFALL {
        Some(Sfx::StarMined)
    } else if crate::fences::is_fence(name) {
        Some(fence_hit(object.sprite.as_deref()))
    } else if name == DUMMY || name.starts_with(GIANT_BEETS) {
        Some(Sfx::EnemyHit)
    } else if name == CACTUS {
        Some(Sfx::HitHerb)
    } else if WOOD_THINGS.contains(&name) || WOODEN.contains(&name) {
        Some(Sfx::HitWood)
    } else if ROCKS.contains(&name) || PROPS.contains(&name) || is_structure(name) {
        Some(Sfx::HitRock)
    } else {
        None
    }
}

/// A fence or gate sounds of its material, which its picture is named after; the
/// plain one is wood.
fn fence_hit(sprite: Option<&str>) -> Sfx {
    match sprite {
        None | Some("sprFence" | "sprGate" | "sprPlasticFence" | "sprPlasticGate") => Sfx::HitWood,
        Some(sprite) if sprite.starts_with("sprSlime") => Sfx::HitSlime,
        Some(_) => Sfx::HitRock,
    }
}

/// What the breaking of something that grows or is mined sounds like.
pub(crate) fn fall_of(name: &str) -> Option<Sfx> {
    if name == STARFALL {
        Some(Sfx::StarBroken)
    } else if name == TREE || name == BONE_PILE {
        Some(Sfx::TreeDown)
    } else if ROCKS.contains(&name) {
        Some(Sfx::RockDown)
    } else if HERBS.contains(&name) || name.starts_with(GIANT_BEETS) {
        Some(Sfx::HerbDown)
    } else {
        None
    }
}

/// Whether one turning up in a running game is heard.
pub(crate) fn is_resource(name: &str) -> bool {
    name == TREE || ROCKS.contains(&name) || HERBS.contains(&name)
}

/// What a station's finished craft sounds like.
pub(crate) fn made_at(station: &str, nuclear: bool) -> Option<Sfx> {
    let sfx = match station {
        "objBank" | "objForge" | "objMasonryTable" => Sfx::MadeAnvil,
        "objFurnace" | "objCarpentryStation" => Sfx::MadeFurnace,
        "objSewingStation" => Sfx::MadeSewing,
        "objCookpot" => Sfx::MadeCooking,
        "objInscriptionTable" => Sfx::MadeInscription,
        "objFactory" => Sfx::MadeFactory,
        "objMill" => Sfx::MadeMill,
        "objFlowerPress" => Sfx::MadePress,
        "objSigilMaker" | "objSpiritCrystal" => Sfx::MadeSigil,
        "objCauldron" | "objOffshoreDrill" => Sfx::MadeCauldron,
        _ => return None,
    };

    Some(if nuclear { Sfx::MadeNuclear } else { sfx })
}

pub(crate) fn is_chest(name: &str) -> bool {
    name.starts_with(CHESTS)
}

impl World {
    /// What is heard of an item reaching the players.
    pub(crate) fn sound_gain(&mut self, item: &str) {
        let number = registry::item_of(item).map(|item| item.number);
        let sfx = if item == crate::gather::COIN {
            Sfx::Coin
        } else if number == Some(STAR_FRAGMENT) {
            Sfx::StarPickup
        } else if number.is_some_and(|number| {
            RARE_ITEMS
                .iter()
                .any(|&(low, high)| (low..=high).contains(&number))
        }) {
            Sfx::RarePickup
        } else {
            Sfx::Pickup
        };

        self.sound(sfx);
    }

    /// The whoosh of putting what is in hand to use. Food, rods, bows, bombs, seeds
    /// and the fishing rod have sounds of their own or none.
    pub(crate) fn sound_swing(&mut self, from: Vec2, selected: u8) {
        let sfx = match self.tool_for(from, selected) {
            Tool::Pickaxe => Sfx::PickSwing,
            Tool::Shovel(_) | Tool::Sword(_) => Sfx::Swing,
            Tool::Obliterator | Tool::Hammer | Tool::Place => Sfx::HeavySwing,
            Tool::Apply => match self.held_item(from, selected) {
                Some(item) if crate::farming::plant_of(item).is_some() => return,
                Some(item) if item == registry::key(registry::id::BOTTLED_WATER) => Sfx::Swing,
                _ => Sfx::HeavySwing,
            },
            Tool::Use | Tool::Bow(_) | Tool::Rod(..) | Tool::Bomb | Tool::Fishing | Tool::Other => {
                return;
            }
        };

        self.sound(sfx);
    }

    /// Steps of those who walk, and the horn of those who drive.
    pub(crate) fn sound_movement(&mut self, commands: &BTreeMap<PlayerId, Command>) {
        let driving: Vec<PlayerId> = self.drives.keys().copied().collect();
        let mut steps = 0;
        let mut horns = 0;

        for (id, player) in &mut self.players {
            player.step_rest = player.step_rest.saturating_sub(1);

            if player.velocity != Vec2::ZERO && !player.fighter.riding && player.step_rest == 0 {
                player.step_rest = STEP_TICKS;
                steps += 1;
            }

            let pressed = driving.contains(id)
                && commands
                    .get(id)
                    .is_some_and(|command| command.swing.is_some());

            if pressed && !player.honking {
                horns += 1;
            }

            player.honking = pressed;
        }

        for _ in 0..steps {
            self.sound(Sfx::Step);
        }

        for _ in 0..horns {
            self.sound(Sfx::Horn);
        }
    }

    /// What is heard of an object breaking into `loot`.
    pub(crate) fn sound_fall(&mut self, id: u32, loot: &[(&str, u32)]) {
        let Some(object) = self.map.objects().iter().find(|object| object.id == id) else {
            return;
        };
        let Some(fall) = fall_of(&object.name) else {
            return;
        };
        let gem = matches!(fall, Sfx::RockDown | Sfx::StarBroken)
            && loot.iter().any(|&(item, _)| {
                registry::id::GEMS
                    .iter()
                    .any(|&gem| registry::key(gem) == item)
            });

        self.sound(fall);

        if gem {
            self.sound(Sfx::GemDrop);
        }
    }

    /// Marks what was heard since `from` as a droid's doing, which
    /// `babyDroids` pitches up.
    pub(crate) fn heard_by_droid(&mut self, from: usize) {
        for sfx in self.sounds.iter_mut().skip(from) {
            *sfx = match *sfx {
                Sfx::Collect => Sfx::DroidCollect,
                Sfx::FishTaken => Sfx::DroidFish,
                Sfx::SmallChestOpen => Sfx::DroidChest,
                other => other,
            };
        }
    }

    /// Notes something to be heard by everybody.
    pub(crate) fn sound(&mut self, sfx: Sfx) {
        self.sounds.push(sfx);
    }

    /// What was to be heard since the last call.
    pub fn take_sounds(&mut self) -> Vec<Sfx> {
        std::mem::take(&mut self.sounds)
    }

    /// Runs what lays out the world all at once, which the original does unheard.
    pub(crate) fn unheard<T>(&mut self, change: impl FnOnce(&mut Self) -> T) -> T {
        let heard = self.sounds.len();
        let result = change(self);

        self.sounds.truncate(heard);

        result
    }
}
