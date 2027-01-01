//! What players hurt with: sword, pickaxe, bow, rods, bombs and what buffs add.
//! Reaches, costs and timings are those of Forager 4.1.9.

use crate::Sfx;
use crate::mask::Shape;
use crate::story::feat;
use std::collections::BTreeMap;

use glam::Vec2;

use super::shots::{self, Owner};
use super::{Beam, BeamKind, Blow, Impact, Shot, ShotKind, Species, Weapon};
use crate::gear::Tool;
use crate::map::Area;
use crate::stats::skill;
use crate::vitals::buff;
use crate::{Command, PlayerId, TILE, World, gather, registry, vec2};

/// Things one slash has to hit for its feat.
const BOMBS_FOR_FEAT: usize = 3;
const SWORDMASTER_HITS: usize = 3;
const ARROW: &str = "Forager.arrow";
pub(crate) const BOMB: &str = "Forager.bomb";
pub(crate) const EMP: &str = "Forager.empgrenade";
const QUIVER: &str = "Forager.Quiver";
const SCEPTER: &str = "Forager.MagicScepter";
/// Damage with nothing in hand.
const BARE_DAMAGE: f32 = 0.1;
const SWORD_ENERGY: f32 = 0.25;
/// How far towards the aim the sword's picture sits, and half its size, which turns
/// with the aim.
const SWORD_REACH: f32 = 16.0;
const SWORD_HALF: Vec2 = vec2(24.0, 16.0);
/// The swords with a freeze, a fireball and that cut what grows.
const CRYSTAL_SWORD: u16 = 124;
const VOID_SWORD: u16 = 283;
const COSMIC_SWORD: u16 = 284;
const DEMON_PICKAXE: u16 = 119;
const PERK_PERCENT: u32 = 30;
const FREEZE_TICKS: u16 = 240;
const PICKAXE_BURN: u16 = 300;
/// Ticks of drawing before an arrow flies, and the most a draw counts.
const DRAW_TICKS: u16 = 30;
/// A drawn bow clicks here, and once more when it can be drawn no further.
const CHARGED_TICKS: u16 = 24;
const MOST_DRAW: u16 = 90;
const ARROW_SPEED: f32 = 6.0;
/// Degrees off the aim of the extra arrows of the archery skill.
const ARROW_SPREAD: f32 = 15.0;
/// What a rod holds when new, and at most, in ticks of filling.
pub(crate) const ROD_START: i32 = 180;
const ROD_FULL: i32 = 360;
const ICE_COST: i32 = 90;
const FIRE_COST: i32 = 180;
/// Ticks an emptied thunder rod does nothing.
const THUNDER_LOCKOUT: u16 = 240;
const ICE_ENERGY: f32 = 0.35;
const FIRE_ENERGY: f32 = 0.35;
const NECRO_ENERGY: f32 = 0.75;
const ICE_SPEED: f32 = 5.0;
const BLIZZARD_ANGLES: [f32; 6] = [-30.0, -20.0, -15.0, 15.0, 20.0, 30.0];
const BLIZZARD_SPEED: (f32, f32) = (5.0, 7.0);
const FIRE_MUZZLE: f32 = 15.0;
const ROD_FIRE_SPEED: (f32, f32) = (3.5, 6.5);
const METEOR_ANGLES: [f32; 3] = [0.0, 20.0, -20.0];
/// How far from the player a skeleton rises, and the others of the death rod.
const NECRO_REACH: f32 = 72.0;
const NECRO_BESIDE: [Vec2; 4] = [
    vec2(20.0, 0.0),
    vec2(-20.0, 0.0),
    vec2(0.0, 20.0),
    vec2(0.0, -20.0),
];
const NECRO_BIG_PERCENT: u32 = 15;
/// The beam takes this share of all energy every tick.
const THUNDER_ENERGY_SHARE: f32 = 1.0 / 5000.0;
const THUNDER_REACH: f32 = 192.0;
const STORM_ANGLES: [f32; 3] = [-15.0, 0.0, 15.0];
const THUNDER_DAMAGE: f32 = 0.3;
const THUNDER_BOSS_DAMAGE: f32 = 0.15;
/// What the ancient tomb adds to the beam against all but its boss.
const THUNDER_TOMB_DAMAGE: f32 = 0.2;
const THUNDER_OBJECT_DAMAGE: f32 = 0.1;
const BEAM_TICKS: u16 = 2;
/// Percent chance per tick that a dragonheart spits a fireball, and that the
/// thunderbound zap something within reach.
const DRAGON_PERCENT: u32 = 1;
const SPARK_PERCENT: u32 = 8;
const SPARK_REACH: f32 = 96.0;
const SPARK_LINKS: u8 = 7;
const VENOM_SPEED: f32 = 0.5;
const VENOM_ANGLES: [f32; 4] = [-30.0, -15.0, 0.0, 15.0];

/// The four rods; the number is also where a fighter keeps the rod's charge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RodKind {
    Thunder,
    Ice,
    Fire,
    Necro,
}

impl RodKind {
    pub const ALL: [Self; 4] = [Self::Thunder, Self::Ice, Self::Fire, Self::Necro];

    pub const fn category(self) -> &'static str {
        match self {
            Self::Thunder => "Forager.ThunderRod",
            Self::Ice => "Forager.IceRod",
            Self::Fire => "Forager.FireRod",
            Self::Necro => "Forager.NecroRod",
        }
    }

    /// The crafted upgrade of the rod.
    pub(crate) const fn upgrade(self) -> &'static str {
        match self {
            Self::Thunder => "Forager.stormrod",
            Self::Ice => "Forager.blizzardrod",
            Self::Fire => "Forager.meteorrod",
            Self::Necro => "Forager.deathrod",
        }
    }

    /// Whether it is swung, not held.
    pub(crate) const fn swings(self) -> bool {
        !matches!(self, Self::Thunder)
    }
}

/// What of a player fights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fighter {
    pub hp: u8,
    /// Ticks nothing can hurt.
    pub safe: u16,
    /// Ticks the player cannot move.
    pub frozen: u16,
    /// A roll starts with the next step, this way if one was given.
    pub(crate) rolling: bool,
    pub(crate) roll_way: Option<Vec2>,
    /// Ticks until a dead player is back; zero while alive.
    pub dead: u16,
    /// Ticks the bow has been drawn.
    pub draw: u16,
    /// Sits in a minecart, which does the moving.
    pub riding: bool,
    pub(crate) sleep: Option<crate::sleep::Slumber>,
    /// What each rod holds.
    pub charge: [i32; 4],
    /// Ticks an emptied thunder rod does nothing.
    pub(crate) lockout: u16,
    /// Whether the thunder rod shines, which slows.
    pub(crate) shining: bool,
    pub(crate) roll_rest: u16,
    aim: Vec2,
}

impl Default for Fighter {
    fn default() -> Self {
        Self {
            hp: 0,
            safe: 0,
            frozen: 0,
            rolling: false,
            roll_way: None,
            dead: 0,
            draw: 0,
            riding: false,
            sleep: None,
            charge: [ROD_START; 4],
            lockout: 0,
            shining: false,
            roll_rest: 0,
            aim: Vec2::ZERO,
        }
    }
}

impl Fighter {
    /// Whether a rod holds enough to be swung.
    pub(crate) fn charged(&self, kind: RodKind) -> bool {
        match kind {
            RodKind::Necro => self.charge[kind as usize] >= ROD_FULL,
            _ => self.charge[kind as usize] > 0,
        }
    }
}

/// The box around a turned rectangle, and whether it overlaps an area.
struct Blade {
    middle: Vec2,
    way: Vec2,
}

impl Blade {
    fn bounds(&self) -> Area {
        let across = self.way.perp();
        let half = Vec2::new(
            (self.way.x * SWORD_HALF.x).abs() + (across.x * SWORD_HALF.y).abs(),
            (self.way.y * SWORD_HALF.x).abs() + (across.y * SWORD_HALF.y).abs(),
        );

        Area {
            min: self.middle - half,
            max: self.middle + half,
        }
    }

    fn cuts(&self, shape: Shape<'_>) -> bool {
        let across = self.way.perp();

        self.covers(shape.area)
            && shape.any(self.bounds(), |point| {
                let away = point - self.middle;

                away.dot(self.way).abs() < SWORD_HALF.x && away.dot(across).abs() < SWORD_HALF.y
            })
    }

    /// Whether it overlaps a box with nothing cut out.
    fn covers(&self, area: Area) -> bool {
        if !self.bounds().overlaps(area) {
            return false;
        }

        let half = (area.max - area.min) * 0.5;
        let away = (area.min + area.max) * 0.5 - self.middle;
        let across = self.way.perp();

        [(self.way, SWORD_HALF.x), (across, SWORD_HALF.y)]
            .into_iter()
            .all(|(axis, length)| away.dot(axis).abs() < length + half.dot(axis.abs()))
    }
}

impl World {
    /// Damage of a blow with a weapon of `base` damage.
    pub(crate) fn power(&self, base: f32) -> f32 {
        let strength = if self.character.has(skill::STRENGTH) {
            1.0
        } else {
            0.0
        };
        let enraged = if self.has_buff(buff::ENRAGED) {
            1.0
        } else {
            0.0
        };

        base + self.character.wrath + strength + enraged
    }

    /// What a blow of a player does now, by what they have in hand.
    pub(crate) fn damage_of(&self, id: PlayerId) -> f32 {
        let held = self
            .players
            .get(&id)
            .and_then(|player| self.held_item(player.position, player.selected));

        self.power(held.map_or(BARE_DAMAGE, |item| {
            registry::item_of(item).map_or(BARE_DAMAGE, |item| item.damage)
        }))
    }

    fn towards(from: Vec2, aim: Vec2) -> Vec2 {
        let way = (aim - from).normalize_or_zero();

        if way == Vec2::ZERO { Vec2::X } else { way }
    }

    /// One swing of a sword or of the obliterator: everything in front is hit once.
    pub(crate) fn slash(&mut self, id: PlayerId, from: Vec2, aim: Vec2, tool: Tool) {
        let weapon = match tool {
            Tool::Sword(_) => Weapon::Sword,
            Tool::Obliterator => Weapon::Obliterator,
            _ => return,
        };
        let way = Self::towards(from, aim);
        let blade = Blade {
            middle: from + way * SWORD_REACH,
            way,
        };
        let damage = self.damage_of(id);
        let blow = Blow {
            weapon,
            by: Some(id),
        };
        let cuts_growth = weapon == Weapon::Obliterator || self.has_gear(id, COSMIC_SWORD);
        let freezes = self.has_gear(id, CRYSTAL_SWORD);
        let spits = self.has_gear(id, VOID_SWORD);

        self.tire_of(id, SWORD_ENERGY);
        self.arena.impacts.push(Impact::Sword {
            area: blade.bounds(),
            from,
            cuts: cuts_growth,
        });

        let mut hit = 0;

        for index in 0..self.arena.scene.enemies.len() {
            let enemy = &self.arena.scene.enemies[index];

            if !blade.cuts(enemy.shape()) {
                continue;
            }

            hit += 1;

            if freezes && enemy.species != Species::Spikes && self.rng.percent(PERK_PERCENT) {
                self.sounds.push(Sfx::Freeze);
                self.arena.scene.enemies[index].frozen = FREEZE_TICKS;
            }

            self.strike_foe(index, damage, blow);
        }

        let struck: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                blade.cuts(object.shape())
                    && (super::victims::is_animal(object)
                        || cuts_growth && object.structure.is_none() && gather::breakable(object))
            })
            .map(|object| object.id)
            .collect();
        let force = if weapon == Weapon::Obliterator {
            f32::MAX
        } else {
            damage
        };

        // A sword that cuts what grows also rings on what it cannot harm.
        if cuts_growth {
            let rung: Vec<Sfx> = self
                .map
                .objects()
                .iter()
                .filter(|object| object.structure.is_some() || !gather::breakable(object))
                .filter(|object| !super::victims::is_animal(object) && blade.cuts(object.shape()))
                .filter_map(crate::sound::hit_of)
                .collect();

            for sfx in rung {
                self.sound(sfx);
            }
        }

        if hit + struck.len() >= SWORDMASTER_HITS {
            self.feat_done(feat::SWORDMASTER);
        }

        for object in struck {
            let Some(index) = self.map.objects().iter().position(|o| o.id == object) else {
                continue;
            };

            if super::victims::is_animal(&self.map.objects()[index]) {
                self.hurt_animal(object, force);
            } else {
                let force = self.blow_force(index, force);

                self.damage_object(index, force, true);
            }
        }

        if weapon == Weapon::Obliterator {
            self.obliterate_puzzles(blade.bounds());
        }

        self.obliterate_props(|area| blade.covers(area));

        if spits && self.rng.percent(PERK_PERCENT) {
            self.fireball(from, way, blow);
        }

        self.spit_venom(id, from, way);
    }

    /// A pickaxe swing at an enemy. Says whether there was one to hit.
    pub(crate) fn strike_enemy_with_pickaxe(
        &mut self,
        id: PlayerId,
        from: Vec2,
        aim: Vec2,
    ) -> bool {
        let Some(index) = self
            .arena
            .scene
            .enemies
            .iter()
            .enumerate()
            .filter(|(_, enemy)| crate::gather::pointed(enemy.area(), from, aim))
            .map(|(index, enemy)| (index, enemy.area().distance(aim)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| index)
        else {
            return false;
        };
        let damage = self.damage_of(id);
        let blow = Blow {
            weapon: Weapon::Pickaxe,
            by: Some(id),
        };

        self.strike_foe(index, damage, blow);

        true
    }

    /// The demon pickaxe sets what it strikes on fire.
    pub(crate) fn scorch(&mut self, id: PlayerId, object: u32) {
        if self.has_gear(id, DEMON_PICKAXE) {
            self.ignite_object(object, PICKAXE_BURN);
        }
    }

    /// The venomous throw bolts with every swing.
    pub(crate) fn spit_venom(&mut self, id: PlayerId, from: Vec2, way: Vec2) {
        if !self.has_buff(buff::VENOMOUS) {
            return;
        }

        self.sound(Sfx::PoisonShot);

        for degrees in VENOM_ANGLES {
            let turned = Vec2::from_angle(degrees.to_radians()).rotate(way);

            self.arena.scene.shots.push(Shot::friendly(
                ShotKind::Venom,
                from,
                turned * VENOM_SPEED,
                Blow::of(id),
            ));
        }
    }

    /// A fireball of no rod.
    pub(crate) fn fireball(&mut self, from: Vec2, way: Vec2, blow: Blow) {
        self.sound(Sfx::Fireball);
        self.arena.scene.shots.push(Shot::friendly(
            ShotKind::Fireball,
            // Out from under the thrower.
            from + way * TILE,
            way * ShotKind::FIRE_START,
            blow,
        ));
    }

    /// Puts a bomb down on the tile under the player.
    pub(crate) fn drop_bomb(&mut self, id: PlayerId) {
        let Some((position, selected)) = self
            .players
            .get(&id)
            .map(|player| (player.position, player.selected))
        else {
            return;
        };
        let emp = self.held_item(position, selected) == Some(EMP);
        let item = if emp { EMP } else { BOMB };

        if !self.use_up(item) {
            return;
        }

        let tile = (position / TILE).floor() * TILE + Vec2::splat(TILE * 0.5);

        self.place_bomb(tile, emp);

        if self.arena.scene.bombs.len() >= BOMBS_FOR_FEAT {
            self.feat_done(feat::BOMBS);
        }

        self.report_inventory();
    }

    /// Bows, the thunder rod and buffs, which follow the button and not the swing.
    pub(super) fn wield(&mut self, commands: &BTreeMap<PlayerId, Command>) {
        let holding: Vec<(PlayerId, Vec2, Tool, Option<Vec2>)> = self
            .players
            .iter()
            .filter(|(_, player)| player.fighter.dead == 0)
            .map(|(&id, player)| {
                let aim = commands
                    .get(&id)
                    .and_then(|command| command.swing)
                    .filter(|_| player.fighter.frozen == 0);

                (
                    id,
                    player.position,
                    self.tool_for(player.position, player.selected),
                    aim,
                )
            })
            .collect();

        for (id, from, tool, aim) in holding {
            if let Some(aim) = aim
                && let Some(player) = self.players.get_mut(&id)
                && matches!(tool, Tool::Bow(_) | Tool::Rod(..))
            {
                player.fighter.aim = aim;
                player.facing_left = aim.x < from.x;
            }

            let mut shining = false;

            match tool {
                Tool::Bow(tier) => self.draw_bow(id, tier, aim.is_some()),
                Tool::Rod(RodKind::Thunder, upgraded) => {
                    if let Some(aim) = aim {
                        shining = self.thunder(id, from, aim, upgraded);
                    }
                }
                _ => {}
            }

            if let Some(player) = self.players.get_mut(&id) {
                let fighter = &mut player.fighter;

                if !matches!(tool, Tool::Bow(_)) {
                    fighter.draw = 0;
                }

                fighter.shining = shining;

                if !shining {
                    fighter.lockout = fighter.lockout.saturating_sub(1);
                }

                for kind in RodKind::ALL {
                    if !(shining && kind == RodKind::Thunder) {
                        let charge = &mut fighter.charge[kind as usize];

                        *charge = (*charge + 1).min(ROD_FULL);
                    }
                }
            }

            self.simmer(id, from);
        }
    }

    /// Lets go of a drawn bow without shooting.
    pub fn slacken(&mut self, id: PlayerId) {
        if let Some(player) = self.players.get_mut(&id) {
            if player.fighter.draw > 0 {
                self.sounds.push(Sfx::BowRelease);
            }

            player.fighter.draw = 0;
        }
    }

    /// The bow is drawn while the button is held and shoots when it is let go.
    fn draw_bow(&mut self, id: PlayerId, tier: u8, held: bool) {
        let quiver = self.worn(QUIVER).is_some();
        let stocked = quiver || self.stock(ARROW) > 0;
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        let fighter = &mut player.fighter;

        if held {
            if stocked && fighter.draw < MOST_DRAW {
                fighter.draw += 1;

                match fighter.draw {
                    1 => self.sounds.push(Sfx::BowDraw),
                    CHARGED_TICKS => self.sounds.push(Sfx::BowCharged),
                    MOST_DRAW => self.sounds.push(Sfx::BowFull),
                    _ => {}
                }
            }

            return;
        }

        let drawn = std::mem::take(&mut fighter.draw);

        if drawn > 0 {
            self.sounds.push(Sfx::BowRelease);
        }

        if drawn < DRAW_TICKS || !stocked {
            return;
        }

        let (from, aim) = (player.position, fighter.aim);

        if !quiver {
            self.use_up(ARROW);
            self.report_inventory();
        }

        self.loose(id, tier, from, Self::towards(from, aim));
    }

    fn loose(&mut self, id: PlayerId, tier: u8, from: Vec2, way: Vec2) {
        let spread: &[f32] = if self.character.has(skill::ARCHERY) {
            &[0.0, ARROW_SPREAD, -ARROW_SPREAD]
        } else {
            &[0.0]
        };
        let blow = Blow {
            weapon: Weapon::Bow,
            by: Some(id),
        };

        for &degrees in spread {
            let turned = Vec2::from_angle(degrees.to_radians()).rotate(way);

            self.sounds.push(Sfx::Arrow);
            self.feat_add(feat::ARROWS, 1.0);
            self.arena
                .scene
                .shots
                .push(Shot::arrow(from, turned * ARROW_SPEED, tier, blow));
        }
    }

    /// The thunder rod's beams. Says whether they shone.
    fn thunder(&mut self, id: PlayerId, from: Vec2, aim: Vec2, storm: bool) -> bool {
        let scepter = self.worn(SCEPTER).is_some();
        let Some(player) = self.players.get_mut(&id) else {
            return false;
        };
        let fighter = &mut player.fighter;
        let charge = &mut fighter.charge[RodKind::Thunder as usize];

        if *charge <= 0 || fighter.lockout > 0 {
            return false;
        }

        if !scepter {
            *charge -= 1;

            if *charge <= 0 {
                fighter.lockout = THUNDER_LOCKOUT;
            }
        }

        let way = Self::towards(from, aim);
        let angles: &[f32] = if storm { &STORM_ANGLES } else { &[0.0] };

        // Heard once for as long as the button is held.
        if !fighter.shining {
            self.sounds.push(Sfx::ThunderRod);
        }

        self.drain(id, self.vitals.max_energy * THUNDER_ENERGY_SHARE);

        for &degrees in angles {
            self.bolt(id, from, Vec2::from_angle(degrees.to_radians()).rotate(way));
        }

        true
    }

    /// One beam, which hurts the first thing in its way.
    fn bolt(&mut self, id: PlayerId, from: Vec2, way: Vec2) {
        let mut to = self.beam_end(from, way, THUNDER_REACH);
        let enemy = self
            .arena
            .scene
            .enemies
            .iter()
            .enumerate()
            .filter(|(_, enemy)| enemy.alive() && enemy.shape().crosses(from, to))
            .min_by(|a, b| {
                a.1.area()
                    .distance(from)
                    .total_cmp(&b.1.area().distance(from))
            })
            .map(|(index, enemy)| (index, enemy.species, enemy.centre()));
        let blow = Blow {
            weapon: Weapon::Rod(RodKind::Thunder),
            by: Some(id),
        };

        if let Some((index, species, centre)) = enemy {
            let mut harm = if species.is_boss() {
                THUNDER_BOSS_DAMAGE
            } else {
                THUNDER_DAMAGE
            };

            if species != Species::ThunderBoss && self.in_tomb(from) {
                harm += THUNDER_TOMB_DAMAGE;
            }

            to = from + way * from.distance(centre);
            self.damage_enemy(index, harm, blow);
        } else if let Some((struck, built)) = self
            .stopping(to)
            .map(|object| (object.id, object.structure.is_some()))
        {
            // A structure is not hurt but works harder.
            if built {
                self.electrify(struck);
            } else {
                self.wear_down(struck, THUNDER_OBJECT_DAMAGE);
            }
        }

        self.arena.scene.beams.push(Beam {
            kind: BeamKind::Thunder,
            from,
            to,
            ticks: BEAM_TICKS,
        });
        self.arena.impacts.push(Impact::Beam { from, to });
    }

    /// An ice, fire or necro rod as it is swung.
    pub(crate) fn cast(
        &mut self,
        id: PlayerId,
        from: Vec2,
        aim: Vec2,
        kind: RodKind,
        upgraded: bool,
    ) {
        let way = Self::towards(from, aim);

        if kind == RodKind::Necro && !self.open_ground(from + way * NECRO_REACH) {
            return;
        }

        let scepter = self.worn(SCEPTER).is_some();
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };

        if !player.fighter.charged(kind) {
            return;
        }

        if !scepter {
            let charge = &mut player.fighter.charge[kind as usize];

            *charge = match kind {
                RodKind::Ice => *charge - ICE_COST,
                RodKind::Fire => *charge - FIRE_COST,
                _ => 0,
            };
        }

        let blow = Blow {
            weapon: Weapon::Rod(kind),
            by: Some(id),
        };

        match kind {
            RodKind::Ice => {
                self.tire_of(id, ICE_ENERGY);
                self.sound(Sfx::IceBolt);

                if upgraded {
                    for degrees in [0.0].into_iter().chain(BLIZZARD_ANGLES) {
                        let speed = self.rng.between(BLIZZARD_SPEED.0, BLIZZARD_SPEED.1);
                        let turned = Vec2::from_angle(degrees.to_radians()).rotate(way);

                        self.arena.scene.shots.push(Shot::friendly(
                            ShotKind::IceBolt,
                            from,
                            turned * speed,
                            blow,
                        ));
                    }
                } else {
                    self.arena.scene.shots.push(Shot::friendly(
                        ShotKind::IceBolt,
                        from,
                        way * ICE_SPEED,
                        blow,
                    ));
                }
            }
            RodKind::Fire => {
                self.tire_of(id, FIRE_ENERGY);

                let angles: &[f32] = if upgraded { &METEOR_ANGLES } else { &[0.0] };

                for &degrees in angles {
                    let turned = Vec2::from_angle(degrees.to_radians()).rotate(way);
                    let top = self.rng.between(ROD_FIRE_SPEED.0, ROD_FIRE_SPEED.1);

                    self.sound(Sfx::Fireball);

                    self.arena.scene.shots.push(Shot::rod_fire(
                        from + turned * FIRE_MUZZLE,
                        turned,
                        top,
                        blow,
                    ));
                }
            }
            RodKind::Necro => {
                self.tire_of(id, NECRO_ENERGY);

                let centre = from + way * NECRO_REACH;

                self.raise_for_rod(centre);

                if upgraded {
                    for aside in NECRO_BESIDE {
                        if self.open_ground(centre + aside) {
                            self.raise_for_rod(centre + aside);
                        }
                    }
                }
            }
            RodKind::Thunder => {}
        }
    }

    /// A skeleton as hostile as any, which stays for good.
    fn raise_for_rod(&mut self, at: Vec2) {
        let big = self.rng.percent(NECRO_BIG_PERCENT);

        self.sound(Sfx::Summon);

        self.raise(Species::Skeleton, at, big);
    }

    /// What buffs do around a player all the time.
    fn simmer(&mut self, id: PlayerId, from: Vec2) {
        if self.has_buff(buff::DRAGONHEART) && self.rng.percent(DRAGON_PERCENT) {
            let turn = self.rng.between(0.0, std::f32::consts::TAU);

            self.fireball(from, Vec2::from_angle(turn), Blow::of(id));
        }

        if self.has_buff(buff::THUNDERBOUND) && self.rng.percent(SPARK_PERCENT) {
            self.zap_near(from, SPARK_REACH, Some(id), SPARK_LINKS);
        }
    }

    /// What the scroll of demons lets loose, which is nobody's.
    pub(crate) fn hurl_fire(&mut self, from: Vec2, way: Vec2) {
        let holder = self.players.keys().next().copied();
        let blow = Blow {
            weapon: Weapon::Other,
            by: holder,
        };

        self.fireball(from, way, blow);
    }

    /// What an explosion of a perk takes.
    pub(crate) fn perk_blast(&mut self, id: PlayerId, at: Vec2) {
        let damage = 12.0 + 2.0 * self.damage_of(id);

        self.explode(
            at,
            shots::PERK_RADIUS,
            damage,
            Owner::Player(id),
            Blow::of(id),
        );
    }
}
