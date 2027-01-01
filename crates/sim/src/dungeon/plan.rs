//! What the creation code of the four dungeon rooms of Forager 4.1.9 makes of single
//! instances, by the number `data.win` gives them.

use glam::{Vec2, vec2};

/// The colour of a boss key and of the door it opens; also the frame of the key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tint {
    #[default]
    White,
    Red,
    Green,
    Blue,
}

impl Tint {
    pub const ALL: [Self; 4] = [Self::White, Self::Red, Self::Green, Self::Blue];
}

/// The frames of a fire turret, which are also where it shoots.
pub(super) const DOWN: u8 = 0;
pub(super) const UP: u8 = 1;
pub(super) const LEFT: u8 = 2;
pub(super) const RIGHT: u8 = 3;

pub(super) enum Plan {
    /// A part of a dungeon that stays hidden while its wall stands.
    Zone {
        wall: Option<u32>,
        boss: bool,
    },
    /// Opens once everybody listed is dead.
    EnemyDoor {
        listed: &'static [u32],
        frame: u8,
    },
    /// Melts in a laser.
    IceDoor {
        frame: u8,
    },
    /// Opens for the carrier of the key of its colour.
    KeyDoor {
        tint: Tint,
        boss: bool,
        frame: u8,
    },
    Key {
        tint: Tint,
        frozen: bool,
    },
    /// Opens once one of these receptors is powered.
    Barrier(&'static [u32]),
    /// Quiet once all of these receptors are powered.
    Watcher(&'static [u32]),
    /// A watcher that powers receptors itself.
    ElectricWatcher,
    Turret(u8),
    /// Where it goes, from the room's corner, and whether it carries a laser.
    Cart {
        path: &'static [Vec2],
        laser: bool,
    },
    /// Its place in the order the pillars are pressed, from one.
    Pillar(u8),
    /// A big chest with a piece of gear.
    Reward {
        category: &'static str,
        item: &'static str,
    },
}

const fn door(listed: &'static [u32], frame: u8) -> Plan {
    Plan::EnemyDoor { listed, frame }
}

const fn locked(tint: Tint, boss: bool, frame: u8) -> Plan {
    Plan::KeyDoor { tint, boss, frame }
}

const fn zone(wall: u32) -> Plan {
    Plan::Zone {
        wall: Some(wall),
        boss: false,
    }
}

const fn key(tint: Tint) -> Plan {
    Plan::Key {
        tint,
        frozen: false,
    }
}

const fn reward(category: &'static str, item: &'static str) -> Plan {
    Plan::Reward { category, item }
}

const FIRST_CART: [Vec2; 2] = [vec2(280.0, 840.0), vec2(280.0, 1032.0)];
const SECOND_CART: [Vec2; 3] = [vec2(328.0, 1240.0), vec2(120.0, 1240.0), vec2(120.0, 728.0)];
const LASER_CART: [Vec2; 2] = [vec2(280.0, 664.0), vec2(888.0, 664.0)];

pub(super) const fn plan(instance: u32) -> Option<Plan> {
    Some(match instance {
        // Ancient tomb.
        100_023 => zone(100_253),
        100_035 => zone(100_259),
        100_037 => zone(100_254),
        100_030 | 100_740 | 101_114 => Plan::Zone {
            wall: None,
            boss: true,
        },
        100_232 | 100_316 => Plan::Barrier(&[100_222]),
        100_233 | 100_317 | 100_318 => Plan::Barrier(&[100_230, 100_231]),
        100_234 | 100_328 => Plan::Barrier(&[100_227, 100_394]),
        100_235 | 100_326 => Plan::Barrier(&[100_226, 100_309]),
        100_236 | 100_327 => Plan::Barrier(&[100_224, 100_225]),
        100_237 | 100_329 | 100_330 => Plan::Barrier(&[100_229, 100_228]),
        100_240 | 100_323..=100_325 => Plan::Barrier(&[100_239, 100_238]),
        100_288 | 100_321 => Plan::Barrier(&[100_291]),
        100_289 | 100_319 | 100_320 => Plan::Barrier(&[100_290]),
        100_293 | 100_322 => Plan::Barrier(&[100_294, 100_295]),
        100_250 | 100_251 => Plan::Watcher(&[100_223]),
        100_252 => Plan::ElectricWatcher,
        100_265 => door(&[100_159], 3),
        100_266 => door(&[100_159], 2),
        100_267 => door(&[100_172, 100_173, 100_171], 0),
        100_268 => door(&[100_160, 100_161], 0),
        100_284 => locked(Tint::White, true, 0),
        100_283 => key(Tint::White),
        100_278 => reward("Forager.ThunderRod", "Forager.thunderrod"),
        // Skull maze.
        100_410 => zone(100_703),
        100_411 => zone(100_704),
        100_412 => zone(100_705),
        100_702 => reward("Forager.SealTwo", "Forager.skullseal"),
        100_722 => reward("Forager.NecroRod", "Forager.necrorod"),
        // Crystal cave.
        100_741 => zone(101_049),
        100_744 => zone(101_048),
        100_745 => zone(101_050),
        100_929 => Plan::IceDoor { frame: 3 },
        100_930 => Plan::IceDoor { frame: 1 },
        100_931 | 101_036 => Plan::IceDoor { frame: 3 },
        100_932..=100_934 => Plan::IceDoor { frame: 0 },
        101_069 => Plan::IceDoor { frame: 1 },
        101_074 => Plan::IceDoor { frame: 2 },
        101_099 => locked(Tint::White, true, 0),
        101_097 => Plan::Key {
            tint: Tint::White,
            frozen: true,
        },
        101_057 => Plan::Cart {
            path: &FIRST_CART,
            laser: false,
        },
        101_066 => Plan::Cart {
            path: &SECOND_CART,
            laser: false,
        },
        101_086 => Plan::Cart {
            path: &LASER_CART,
            laser: true,
        },
        101_075 => reward("Forager.IceRod", "Forager.icerod"),
        // Fire temple.
        101_104 => zone(101_406),
        101_118 => zone(101_403),
        101_122 => zone(101_405),
        101_125 => zone(101_404),
        101_129 => key(Tint::Green),
        101_155 => key(Tint::Blue),
        101_180 => key(Tint::White),
        101_186 => key(Tint::Red),
        101_421 => locked(Tint::White, true, 0),
        101_431 => locked(Tint::Green, false, 0),
        101_432 => locked(Tint::Blue, false, 3),
        101_433 => locked(Tint::Red, false, 3),
        101_446 => door(&[101_387, 101_388], 2),
        101_447 => door(&[101_171], 3),
        101_448 => door(&[101_171], 0),
        101_449 => door(&[101_390, 101_389, 101_436], 0),
        101_450 => door(&[101_145, 101_172, 101_146], 2),
        101_391 | 101_393..=101_395 | 101_407 | 101_408 => Plan::Turret(UP),
        101_392 | 101_396 | 101_409 | 101_410 => Plan::Turret(DOWN),
        101_411 => Plan::Turret(RIGHT),
        101_412 => Plan::Turret(LEFT),
        101_154 => Plan::Pillar(1),
        101_151 => Plan::Pillar(2),
        101_149 => Plan::Pillar(3),
        101_150 => Plan::Pillar(4),
        101_153 => Plan::Pillar(5),
        101_152 => Plan::Pillar(6),
        101_177 => reward("Forager.FireRod", "Forager.firerod"),
        _ => return None,
    })
}
