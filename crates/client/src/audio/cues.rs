//! Which recording each thing that is heard plays, and how: the original's play sites,
//! with their pitches. Numbers are those of the sounds in `data.win`.

use forager_sim::Sfx;

/// Numbers of sounds the client plays or stops by itself.
pub mod sound {
    pub const BOW_DRAW: u16 = 152;
    pub const WATCHER_ALARM_LOOP: u16 = 24;
    pub const WATCHER_LASER_LOOP: u16 = 26;
    pub const BONE_LOOP: u16 = 35;
    pub const GUARDIAN_CHARGING: u16 = 48;
    pub const GUARDIAN_MOVING: u16 = 51;
    pub const STAR_FALLING: u16 = 80;
    pub const STAR_IDLE: u16 = 82;
    pub const LOCOMOTIVE_MOVING: u16 = 108;
    pub const MINECART_START: u16 = 117;
    pub const MINECART_LOOP: u16 = 118;
    pub const BOMB_FUSE: u16 = 146;
    pub const SKILL_LOOP: u16 = 174;
    pub const SKILL_LOOP_RISE: u16 = 175;
    pub const DELETE_LOOP: u16 = 172;
    pub const THUNDER: u16 = 198;
    pub const VOID_PORTAL_OPEN: u16 = 129;
    pub const VOID_PORTAL_LOOP: u16 = 130;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pitch {
    /// Whatever the sound was last given, as the original leaves it.
    Kept,
    /// Given to the sound, which keeps it.
    Sound(f32, f32),
    /// Given to this voice alone.
    Voice(f32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Play,
    /// Once for each window of a few ticks.
    Balanced,
    /// While it plays, only this percentage of further ones is heard.
    Limited(u8),
    /// Not while it plays.
    Alone,
    /// Ends what plays of it.
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    /// One of these, picked at random.
    pub sounds: &'static [u16],
    pub pitch: Pitch,
    pub mode: Mode,
}

const fn cue(sounds: &'static [u16], pitch: Pitch, mode: Mode) -> Cue {
    Cue {
        sounds,
        pitch,
        mode,
    }
}

const fn kept(sounds: &'static [u16]) -> Cue {
    cue(sounds, Pitch::Kept, Mode::Play)
}

const fn tuned(sounds: &'static [u16], low: f32, high: f32) -> Cue {
    cue(sounds, Pitch::Sound(low, high), Mode::Play)
}

/// The original's usual spread of pitches.
const fn varied(sounds: &'static [u16]) -> Cue {
    tuned(sounds, 0.9, 1.1)
}

const fn balanced(sounds: &'static [u16]) -> Cue {
    cue(sounds, Pitch::Voice(0.9, 1.1), Mode::Balanced)
}

const fn limited(sounds: &'static [u16], percent: u8) -> Cue {
    cue(sounds, Pitch::Sound(0.9, 1.1), Mode::Limited(percent))
}

const fn alone(sounds: &'static [u16], pitch: Pitch) -> Cue {
    cue(sounds, pitch, Mode::Alone)
}

/// The sounds of menus and prompts.
pub mod ui {
    use super::{Cue, kept, tuned, varied};

    /// A pointer moving over something, in the menus built of the original's parts.
    pub const HOVER: Cue = varied(&[163]);
    /// The same in the other menus.
    pub const MOVE: Cue = tuned(&[163], 0.85, 1.15);
    pub const PROMPT: Cue = varied(&[164]);
    pub const MENU_OPEN: Cue = varied(&[165]);
    pub const MENU_CLOSE: Cue = varied(&[166]);
    pub const CRAFTING_CLOSE: Cue = kept(&[166]);
    pub const CANCEL: Cue = varied(&[168]);
    pub const SCROLL: Cue = tuned(&[169], 0.85, 1.15);
    /// `sndUiScroll` as the wardrobe turns a garment over.
    pub const TURN: Cue = varied(&[169]);
    pub const TRANSFER: Cue = kept(&[169]);
    pub const SELECT: Cue = varied(&[170]);
    pub const CONFIRM: Cue = varied(&[171]);
    pub const CHOOSE_SKILL: Cue = kept(&[173]);
    pub const SKILL_VIEW: Cue = varied(&[176]);
    pub const SKILL_CANCEL: Cue = varied(&[177]);
    pub const BUILD_OPEN: Cue = tuned(&[178], 1.0, 1.0);
    pub const BUILD_CLOSE: Cue = tuned(&[179], 1.0, 1.0);
    pub const BUILD_HOVER: Cue = varied(&[180]);
    pub const CATEGORY_HOVER: Cue = varied(&[181]);
    /// A station, vault or market opening.
    pub const OPEN: Cue = varied(&[95]);
    pub const ORB: Cue = varied(&[187]);
    pub const NEW_BUFF: Cue = kept(&[184]);
    pub const CHEST_JINGLE: Cue = kept(&[139]);
    pub const ITEM_GET: Cue = kept(&[140]);
    pub const ITEM_GET_ECHO: Cue = kept(&[141]);
    pub const DIALOGUE: Cue = tuned(&[163], 0.85, 1.15);

    /// `sndUiScroll` as a bundle takes an item.
    pub const fn donation(pitch: f32) -> Cue {
        super::tuned(&[169], pitch, pitch)
    }

    /// `sndTriviaAnswer`.
    pub const TRIVIA_ANSWER: Cue = tuned(&[53], 0.85, 1.15);
    /// `sndDialogue` as the dialogue box types.
    pub const TYPING: Cue = tuned(&[163], 0.9, 1.1);
}

/// What an event of the world sounds like. `None` for the one that only starts a
/// loop.
pub const fn world(sfx: Sfx) -> Option<Cue> {
    const SWINGS: &[u16] = &[2, 3, 4];
    const THUNDER: &[u16] = &[9, 10, 11];
    const ROCK: &[u16] = &[72, 73];

    Some(match sfx {
        Sfx::HitWood => balanced(&[69, 70]),
        Sfx::HitRock => balanced(ROCK),
        Sfx::HitSlime => balanced(&[17, 18]),
        Sfx::CrystalBurst => balanced(&[148]),
        Sfx::HitHerb => balanced(&[75, 76]),
        Sfx::StarMined => cue(&[83, 84, 85, 86], Pitch::Sound(0.99, 1.01), Mode::Play),
        Sfx::StarBroken => kept(&[87]),
        Sfx::RockClang => varied(ROCK),
        Sfx::TreeDown => limited(&[71], 25),
        Sfx::RockDown => limited(&[74], 25),
        Sfx::HerbDown => balanced(&[77]),
        Sfx::BridgeDown => varied(&[71]),
        Sfx::RockShatter => varied(&[74]),
        Sfx::LandfillRemoved => varied(&[77]),
        Sfx::ResourceSpawn => varied(&[79]),
        Sfx::GemDrop => varied(&[134]),
        Sfx::StarDrop => varied(&[155]),
        Sfx::CoinSpawn => varied(&[150]),
        Sfx::Swing | Sfx::PickSwing => varied(SWINGS),
        Sfx::HeavySwing => tuned(SWINGS, 0.8, 1.0),
        Sfx::LiftFloor => varied(&[0]),
        Sfx::Step => varied(&[0, 1]),
        Sfx::Roll => tuned(&[8], 0.85, 1.15),
        Sfx::Dodge => varied(&[12]),
        Sfx::Hurt => varied(&[6]),
        Sfx::Heal => varied(&[13]),
        Sfx::PetSoothed => cue(&[13], Pitch::Voice(1.3, 1.5), Mode::Play),
        Sfx::LevelUp => kept(&[7]),
        Sfx::FairyHeal => kept(&[188]),
        Sfx::NewBuff => ui::NEW_BUFF,
        Sfx::ShrineBoon => varied(&[103]),
        Sfx::BloodSacrifice => varied(&[125]),
        Sfx::Eat => varied(&[5]),
        Sfx::Drink => varied(&[149]),
        Sfx::Scroll => varied(&[154]),
        Sfx::Sigil => tuned(&[154], 0.5, 0.75),
        Sfx::OrbSpent => varied(&[141]),
        Sfx::Coin => balanced(&[136, 137]),
        Sfx::Pickup => balanced(&[138]),
        Sfx::RarePickup => varied(&[135]),
        Sfx::KeyPickup => kept(&[135]),
        Sfx::StarPickup => varied(&[156]),
        Sfx::DroidStarted => varied(&[14]),
        Sfx::Secret => kept(&[183]),
        Sfx::Challenge => varied(&[195]),
        Sfx::FeatUnlocked => kept(&[186]),
        Sfx::ChooseSkill => ui::CHOOSE_SKILL,
        Sfx::Shovel => varied(&[144]),
        Sfx::Plant => varied(&[124]),
        Sfx::Water => varied(&[145]),
        Sfx::Unpaint => tuned(&[145], 1.2, 1.4),
        Sfx::Liquid => varied(&[142]),
        Sfx::Critter => varied(&[143]),
        Sfx::Hammer => tuned(&[15], 0.8, 1.1),
        Sfx::RepairKit => tuned(&[14], 0.5, 0.75),
        Sfx::NuclearUpgrade => varied(&[112]),
        Sfx::PoisonShot => tuned(&[191], 0.85, 1.15),
        Sfx::PoisonHit => tuned(&[192, 193], 0.85, 1.15),
        Sfx::ToxinHit => varied(&[192]),
        Sfx::EnemyHit => varied(&[78]),
        Sfx::BowDraw => kept(&[sound::BOW_DRAW]),
        Sfx::BowRelease => cue(&[sound::BOW_DRAW], Pitch::Kept, Mode::Stop),
        Sfx::BowCharged => tuned(&[153], 1.0, 1.0),
        Sfx::BowFull => tuned(&[153], 1.2, 1.2),
        Sfx::Arrow => tuned(&[151], 1.0, 1.2),
        Sfx::SiegeArrow => balanced(&[151]),
        Sfx::NuclearArrow => balanced(&[162]),
        Sfx::ThunderRod => tuned(&[25], 1.0, 1.2),
        Sfx::IceBolt => tuned(&[194], 1.0, 1.2),
        Sfx::Fireball => limited(&[189], 20),
        Sfx::Summon => tuned(&[196], 0.85, 1.15),
        Sfx::Freeze => varied(&[190]),
        Sfx::BombPlace => varied(&[147]),
        Sfx::Explosion => limited(&[148], 20),
        Sfx::AtomicBoom => kept(&[161]),
        Sfx::Zap => varied(THUNDER),
        Sfx::SlimeDown => varied(&[16]),
        Sfx::KingSlimeDown => tuned(&[16], 0.7, 0.9),
        Sfx::SlimeJump => varied(&[17]),
        Sfx::SlimeLand => varied(&[18]),
        Sfx::KingJump => tuned(&[17], 0.7, 0.9),
        Sfx::KingLand => tuned(&[18], 0.7, 0.9),
        Sfx::BoarCharge => varied(&[19]),
        Sfx::BoarDown => varied(&[20]),
        Sfx::UndeadCharge => varied(&[33]),
        Sfx::UndeadDown => varied(&[34]),
        Sfx::SkeletonAttack => varied(&[22]),
        Sfx::SkeletonDown => balanced(&[23]),
        Sfx::ArcherDown => varied(&[23]),
        Sfx::SkullDown => tuned(&[23], 0.8, 1.0),
        Sfx::DemonSpawn => alone(&[31], Pitch::Sound(0.9, 1.1)),
        Sfx::DemonAttack => varied(&[30]),
        Sfx::DemonYell => tuned(&[32], 0.8, 1.2),
        Sfx::DemonDown => varied(&[29]),
        Sfx::WizrobDown => varied(&[28]),
        Sfx::SpiritDash => tuned(THUNDER, 1.0, 1.2),
        Sfx::SpiritRecoil => tuned(THUNDER, 0.8, 1.0),
        Sfx::Spikes => tuned(&[27], 0.9, 1.15),
        Sfx::WatcherFired => varied(&[25]),
        Sfx::BoneCatch => tuned(&[39], 0.95, 1.05),
        Sfx::BoneAttack => varied(&[36]),
        Sfx::BoneSpawn => varied(&[37]),
        Sfx::BoneKingDown => tuned(&[38], 0.7, 0.9),
        Sfx::BeetBurst => varied(&[43]),
        Sfx::BeetShot => varied(&[40, 41, 42]),
        Sfx::BeetCircle => varied(&[44]),
        Sfx::BeetBurrow => varied(&[45]),
        Sfx::BeetUnburrow => varied(&[46]),
        Sfx::BeetDown => tuned(&[47], 0.9, 1.0),
        Sfx::CrystalToss => kept(&[50]),
        Sfx::CrystalRing => kept(&[52]),
        Sfx::GuardianLaserFire => cue(&[49], Pitch::Voice(1.15, 1.3), Mode::Play),
        Sfx::UseStructure => varied(&[95]),
        Sfx::Collect | Sfx::DroidCollect => varied(&[95]),
        Sfx::FishTaken | Sfx::DroidFish => varied(&[93]),
        Sfx::ChestDrop => alone(&[120], Pitch::Kept),
        Sfx::ChestSpawn => alone(&[121], Pitch::Kept),
        Sfx::ChestOpen => kept(&[119]),
        Sfx::SmallChestOpen | Sfx::DroidChest => kept(&[119]),
        Sfx::CraftAccept => kept(&[96]),
        Sfx::Built => varied(&[88]),
        Sfx::MadeAnvil => balanced(&[90]),
        Sfx::MadeFurnace => balanced(&[91]),
        Sfx::MadeSewing => balanced(&[94]),
        Sfx::MadeCooking => balanced(&[97]),
        Sfx::MadeInscription => balanced(&[99]),
        Sfx::MadeFactory => balanced(&[100]),
        Sfx::MadeMill => balanced(&[104]),
        Sfx::MadePress => balanced(&[105]),
        Sfx::MadeSigil => balanced(&[106]),
        Sfx::MadeCauldron => balanced(&[142]),
        Sfx::MadeNuclear => balanced(&[89]),
        Sfx::MarketBuy => tuned(&[101], 0.85, 1.15),
        Sfx::MarketSell => tuned(&[102], 0.85, 1.15),
        Sfx::BuyLand => tuned(&[167], 0.95, 1.05),
        Sfx::DroidOut => tuned(&[14], 0.65, 0.85),
        Sfx::DroidIn => tuned(&[14], 1.0, 1.15),
        Sfx::PowerUp => balanced(&[111]),
        Sfx::PowerDown => balanced(&[110]),
        Sfx::MiningLaser => alone(&[98], Pitch::Sound(0.9, 1.1)),
        Sfx::DroidLaser => balanced(&[98]),
        Sfx::SlotTick => ui::PROMPT,
        Sfx::SlotLow => tuned(&[88], 0.85, 0.85),
        Sfx::SlotMiddle => tuned(&[88], 1.0, 1.0),
        Sfx::SlotHigh => tuned(&[88], 1.15, 1.15),
        Sfx::SlotLost => tuned(&[53], 1.0, 1.0),
        Sfx::Poop => tuned(&[60], 0.85, 1.15),
        Sfx::CowDies => varied(&[57]),
        Sfx::ChickenDies => varied(&[58]),
        Sfx::SheepDies => varied(&[59]),
        Sfx::DeerDiesSheep => tuned(&[59], 0.7, 0.9),
        Sfx::DeerDies => varied(&[62]),
        Sfx::CowMilked | Sfx::CowFed => varied(&[54]),
        Sfx::ChickenFed => varied(&[55]),
        Sfx::SheepFed => varied(&[56]),
        Sfx::DeerFed => varied(&[61]),
        Sfx::DeerFedSheep => tuned(&[56], 0.7, 0.9),
        Sfx::PetDog => cue(&[63, 64], Pitch::Voice(0.9, 1.1), Mode::Play),
        Sfx::PetCat => cue(&[68, 67], Pitch::Voice(0.9, 1.1), Mode::Play),
        Sfx::PetChicken => cue(&[65, 66], Pitch::Voice(0.9, 1.1), Mode::Play),
        Sfx::CastOut => varied(&[160]),
        Sfx::ReelIn => varied(&[158]),
        Sfx::Splash => varied(&[159]),
        Sfx::Missed => varied(&[157]),
        Sfx::Bite => varied(&[92]),
        Sfx::CatchTaken => varied(&[93]),
        Sfx::PillarDown => varied(&[122]),
        Sfx::PillarDownLow => tuned(&[122], 0.8, 1.0),
        Sfx::PillarDownHigh => tuned(&[122], 1.0, 1.2),
        Sfx::PillarFail => kept(&[123]),
        // `1 + number / 6`.
        Sfx::Bell1 => tuned(&[126], 7.0 / 6.0, 7.0 / 6.0),
        Sfx::Bell2 => tuned(&[126], 8.0 / 6.0, 8.0 / 6.0),
        Sfx::Bell3 => tuned(&[126], 1.5, 1.5),
        Sfx::Torch => varied(&[128]),
        Sfx::ElectricHit => tuned(&[116], 0.85, 1.15),
        Sfx::ReceptorOn => varied(&[113]),
        Sfx::ReceptorOff => varied(&[114]),
        Sfx::Terminal => tuned(&[127], 0.85, 1.15),
        Sfx::StarImpact => kept(&[81]),
        Sfx::LocomotiveBoard => kept(&[107]),
        Sfx::Horn => alone(&[109], Pitch::Kept),
        Sfx::VoidPortalOpen => kept(&[129]),
        Sfx::VoidPortalClose => kept(&[131]),
        Sfx::VoidChestSpawn => kept(&[132]),
        Sfx::VoidChestOpen => kept(&[133]),
        Sfx::StarCalled => return None,
    })
}
