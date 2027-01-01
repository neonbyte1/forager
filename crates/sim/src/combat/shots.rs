//! What flies, explodes, burns, freezes and zaps. Speeds and amounts are those of
//! Forager 4.1.9.

use crate::Sfx;
use crate::map::Kind;
use crate::mask::Shape;
use crate::story::feat;
use glam::Vec2;

use super::{Blow, Impact, Species, Weapon, ai, victims};
use crate::vitals::buff;
use crate::{Object, PlayerId, RAINBOW, World, gather};

/// A shot that gets this near to a box hits it.
const HIT_SLACK: f32 = 3.0;
/// A shot that has flown this long is gone, should nothing else end it.
const MOST_TICKS: u32 = 1800;
const VENOM_SPEED: (f32, f32) = (0.5, 2.0);
const VENOM_ACCELERATION: f32 = 0.1;
const VENOM_TICKS: u32 = 150;
const VENOM_POISON: u16 = 120;
const FIRE_ACCELERATION: f32 = 0.1;
const FIRE_TOP_SPEED: f32 = 1.3;
/// Degrees a rod's fireball turns its sway by each tick, and how far it sways.
const SWAY_DEGREES: f32 = 12.0;
const SWAY: f32 = 8.0;
const FIRE_RADIUS: f32 = 32.0;
const ROD_FIRE_RADIUS: f32 = 16.0;
const FIRE_BONUS: f32 = 4.0;
/// What an explosion of a perk, and of a cosmic arrow, reaches.
pub(super) const PERK_RADIUS: f32 = 32.0;
const ARROW_BLAST_BONUS: f32 = 4.0;
/// An explosion reaches this much less far than its radius.
const BLAST_SLACK: f32 = 10.0;
const BOMB_RADIUS: f32 = 64.0;
const BOMB_FUSE: u16 = 151;
const BOMB_CHAIN: f32 = 54.0;
const BOMB_CHAINED: u16 = 10;
/// Where the three blasts of an electromagnetic grenade go off.
const EMP_BLASTS: [Vec2; 3] = [
    Vec2::new(32.0, 32.0),
    Vec2::new(-32.0, 32.0),
    Vec2::new(32.0, -32.0),
];
const EMP_ZAPS: u8 = 20;
const EMP_REACH: f32 = 300.0;
const BLAST_SHOWN: u16 = 30;
/// Hearts any explosion takes from a player.
const BLAST_HEARTS: u8 = 1;
const BURN_TICKS: u16 = 240;
const ICE_FREEZE: u16 = 240;
const CHILL_TICKS: u16 = 120;
const ARROW_BURN: u16 = 300;
/// The bows from which an arrow does more.
const GOLDEN_BOW: u16 = 127;
const CRYSTAL_BOW: u16 = 129;
const DEMON_BOW: u16 = 285;
const COSMIC_BOW: u16 = 286;
const PIERCING_BOW: u16 = 287;
const NUCLEAR_BOW: u16 = 305;
/// Coins a golden arrow leaves, the fewer the likelier.
const ARROW_COINS: [u32; 7] = [1, 1, 1, 1, 2, 2, 3];
/// Per thousand hits of a nuclear arrow that leave sludge, and what luck adds.
const SLUDGE: u32 = 35;
const LUCKY_SLUDGE: u32 = 60;
const TOXIC_SLUDGE: &str = "Forager.toxicsludge";
const BEET_SPEED: f32 = 3.0;
const BEET_HEARTS: u8 = 5;
const TOXIN_SPEED: f32 = 3.0;
const TOXIN_HEARTS: u8 = 2;
const SKULL_HEARTS: u8 = 1;
const BONE_SPEED: f32 = 1.0;
const BONE_ACCELERATION: f32 = 0.15;
const BONE_OUT_TICKS: u32 = 300;
const BONE_HEARTS: u8 = 4;
/// Ticks until the skeleton king throws again after a catch.
const BONE_REST: (u32, u32) = (360, 720);
const CHAIN_LINKS: u8 = 7;
const CRITTERS: [&str; 4] = ["objButterfly", "objBeetle", "objDeathMoth", "objTorchBug"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotKind {
    Arrow,
    /// A skeleton's.
    BoneArrow,
    IceBolt,
    Fireball,
    Venom,
    /// The dark beet's.
    Beet,
    /// The toxic guardian's.
    Toxin,
    /// The skeleton king's.
    Boomerang,
    /// A ballista's, which only enemies stop, and the nuclear one's.
    Siege,
    NuclearSiege,
}

impl ShotKind {
    pub const ALL: [Self; 10] = [
        Self::Arrow,
        Self::BoneArrow,
        Self::IceBolt,
        Self::Fireball,
        Self::Venom,
        Self::Beet,
        Self::Toxin,
        Self::Boomerang,
        Self::Siege,
        Self::NuclearSiege,
    ];
    /// A fireball starts slowly and gathers speed.
    pub(crate) const FIRE_START: f32 = 0.25;
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub kind: ShotKind,
    pub position: Vec2,
    pub velocity: Vec2,
    /// Whether it is meant for the players.
    pub hostile: bool,
    /// Hearts it takes from a player.
    hearts: u8,
    age: u32,
    blow: Blow,
    /// The speed a fireball stops gathering at.
    top_speed: f32,
    /// Where a rod's fireball would be without swaying.
    straight: Option<Vec2>,
    /// The bow's tier, for arrows.
    tier: u8,
    /// Who threw the bone.
    thrower: u32,
    /// What it has gone through already.
    struck: Vec<u32>,
}

impl Shot {
    /// A shot as a mirror sees it.
    pub fn seen(kind: ShotKind, position: Vec2, velocity: Vec2, hostile: bool) -> Self {
        Self {
            kind,
            position,
            velocity,
            hostile,
            hearts: 0,
            age: 0,
            blow: Blow::NOBODY,
            top_speed: FIRE_TOP_SPEED,
            straight: None,
            tier: 0,
            thrower: 0,
            struck: Vec::new(),
        }
    }

    pub(super) fn hostile(kind: ShotKind, position: Vec2, velocity: Vec2, hearts: u8) -> Self {
        Self {
            hearts,
            ..Self::seen(kind, position, velocity, true)
        }
    }

    pub(super) fn friendly(kind: ShotKind, position: Vec2, velocity: Vec2, blow: Blow) -> Self {
        Self {
            blow,
            ..Self::seen(kind, position, velocity, false)
        }
    }

    pub(crate) fn siege(kind: ShotKind, position: Vec2, velocity: Vec2, by: PlayerId) -> Self {
        Self::friendly(kind, position, velocity, Blow::of(by))
    }

    pub(super) fn arrow(position: Vec2, velocity: Vec2, tier: u8, blow: Blow) -> Self {
        Self {
            tier,
            ..Self::friendly(ShotKind::Arrow, position, velocity, blow)
        }
    }

    /// A fire rod's, which sways and speeds up far more.
    pub(super) fn rod_fire(position: Vec2, way: Vec2, top_speed: f32, blow: Blow) -> Self {
        Self {
            top_speed,
            straight: Some(position),
            ..Self::friendly(
                ShotKind::Fireball,
                position,
                way * ShotKind::FIRE_START,
                blow,
            )
        }
    }

    pub(super) fn enemy_fire(position: Vec2, turn: f32) -> Self {
        let velocity = Vec2::from_angle(turn) * ShotKind::FIRE_START;

        Self::hostile(ShotKind::Fireball, position, velocity, SKULL_HEARTS)
    }

    pub(super) fn beet(position: Vec2, turn: f32) -> Self {
        let velocity = Vec2::from_angle(turn) * BEET_SPEED;

        Self::hostile(ShotKind::Beet, position, velocity, BEET_HEARTS)
    }

    pub(super) fn toxin(position: Vec2, turn: f32) -> Self {
        let velocity = Vec2::from_angle(turn) * TOXIN_SPEED;

        Self::hostile(ShotKind::Toxin, position, velocity, TOXIN_HEARTS)
    }

    pub(super) fn boomerang(position: Vec2, turn: f32, thrower: u32) -> Self {
        Self {
            thrower,
            ..Self::hostile(
                ShotKind::Boomerang,
                position,
                Vec2::from_angle(turn) * BONE_SPEED,
                BONE_HEARTS,
            )
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeamKind {
    Thunder,
    Watcher,
    /// Of the crystal cave.
    Laser,
    /// Around the thunderbound.
    Lightning,
    /// The toxic guardian's.
    Toxic,
}

impl BeamKind {
    pub const ALL: [Self; 5] = [
        Self::Thunder,
        Self::Watcher,
        Self::Lightning,
        Self::Laser,
        Self::Toxic,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    pub kind: BeamKind,
    pub from: Vec2,
    pub to: Vec2,
    /// Ticks it stays seen.
    pub ticks: u16,
}

/// An explosion that is still seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blast {
    pub position: Vec2,
    pub radius: f32,
    /// Ticks it stays seen.
    pub ticks: u16,
}

/// A bomb that was put down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bomb {
    pub position: Vec2,
    pub fuse: u16,
    /// An electromagnetic grenade, which spares players.
    pub emp: bool,
}

impl Bomb {
    pub const fn new(position: Vec2, emp: bool) -> Self {
        Self {
            position,
            fuse: BOMB_FUSE,
            emp,
        }
    }
}

/// Whose explosion it is, which decides whom it spares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Owner {
    Player(PlayerId),
    Enemy,
    Nobody,
}

impl World {
    /// Where a straight beam ends: at the first solid thing, or after `reach`.
    pub(super) fn beam_end(&self, from: Vec2, way: Vec2, reach: f32) -> Vec2 {
        const STEP: f32 = 4.0;

        let steps = (reach / STEP) as u32;
        let mut end = from;

        for step in 1..=steps {
            end = from + way * (step as f32 * STEP);

            if self.stopping(end).is_some() {
                break;
            }
        }

        end
    }

    /// The object that stops what flies or shines at a point: anything solid, and
    /// outdoors what grows.
    pub(super) fn stopping(&self, point: Vec2) -> Option<&Object> {
        let outdoors = self.outdoors(point);

        self.map.objects().iter().find(|object| {
            object.name != RAINBOW
                && !crate::dungeon::lets_through(object)
                && (object.solid || outdoors && gather::breakable(object))
                && object.shape().contains(point)
        })
    }

    pub(crate) fn place_bomb(&mut self, position: Vec2, emp: bool) {
        self.sound(Sfx::BombPlace);
        self.arena.scene.bombs.push(Bomb::new(position, emp));
    }

    /// Where the bombs lie, for the save.
    pub fn bombs(&self) -> impl Iterator<Item = Vec2> {
        self.arena.scene.bombs.iter().map(|bomb| bomb.position)
    }

    /// Puts down the bombs a save holds, with fresh fuses.
    pub fn set_bombs(&mut self, places: impl IntoIterator<Item = Vec2>) {
        self.arena
            .scene
            .bombs
            .extend(places.into_iter().map(|at| Bomb::new(at, false)));
    }

    pub(super) fn run_bombs(&mut self) {
        let mut burst = Vec::new();

        self.arena.scene.bombs.retain_mut(|bomb| {
            bomb.fuse = bomb.fuse.saturating_sub(1);

            if bomb.fuse == 0 {
                burst.push(*bomb);
            }

            bomb.fuse > 0
        });

        for bomb in burst {
            let damage = self.blast_damage();
            let blow = Blow {
                weapon: Weapon::Bomb,
                by: None,
            };

            for other in &mut self.arena.scene.bombs {
                if other.position.distance(bomb.position) <= BOMB_CHAIN {
                    other.fuse = other.fuse.min(BOMB_CHAINED);
                }
            }

            if !bomb.emp {
                self.explode(bomb.position, BOMB_RADIUS, damage, Owner::Nobody, blow);

                continue;
            }

            for offset in EMP_BLASTS {
                self.explode_sparing(bomb.position + offset, BOMB_RADIUS, damage, blow);
            }

            for _ in 0..EMP_ZAPS {
                self.zap_near(bomb.position, EMP_REACH, None, CHAIN_LINKS);
            }
        }
    }

    /// What an explosion nobody aimed takes.
    pub(super) fn blast_damage(&self) -> f32 {
        let holder = self.players.keys().next().copied();

        12.0 + 2.0 * holder.map_or(0.0, |id| self.damage_of(id))
    }

    /// An explosion that leaves players alone.
    fn explode_sparing(&mut self, at: Vec2, radius: f32, damage: f32, blow: Blow) {
        self.burst(at, radius, damage, Owner::Nobody, false, blow);
    }

    /// Hurts what is around a point and sets it on fire.
    pub(super) fn explode(&mut self, at: Vec2, radius: f32, damage: f32, owner: Owner, blow: Blow) {
        self.burst(at, radius, damage, owner, true, blow);
    }

    fn burst(&mut self, at: Vec2, radius: f32, damage: f32, owner: Owner, hurts: bool, blow: Blow) {
        let reach = radius - BLAST_SLACK;
        let near = |shape: Shape<'_>| shape.within(at, reach);

        if owner != Owner::Enemy {
            for index in 0..self.arena.scene.enemies.len() {
                let enemy = &mut self.arena.scene.enemies[index];

                if near(enemy.shape()) && !enemy.species.unbreakable() {
                    enemy.burning = BURN_TICKS;
                    enemy.mind.hurt_by = blow.by;
                    self.damage_enemy(index, damage, blow);
                }
            }
        }

        if hurts && !matches!(owner, Owner::Player(_)) {
            let caught: Vec<PlayerId> = self
                .players
                .iter()
                .filter(|(_, player)| near(Shape::solid(self.body.at(player.position))))
                .map(|(&id, _)| id)
                .collect();

            for id in caught {
                self.hurt_player(id, BLAST_HEARTS);
            }
        }

        let caught: Vec<(u32, bool, bool)> = self
            .map
            .objects()
            .iter()
            .filter(|object| near(object.shape()))
            .filter_map(|object| {
                let animal = victims::is_animal(object);
                let critter = CRITTERS.contains(&object.name.as_str());

                (animal || critter || object.structure.is_none() && gather::breakable(object))
                    .then_some((object.id, animal, critter))
            })
            .collect();

        for (id, animal, critter) in caught {
            if critter {
                self.remove_object(id);
            } else {
                self.arena.burning.insert(id, BURN_TICKS);

                if animal {
                    self.hurt_animal(id, damage);
                } else {
                    self.wear_down(id, damage);
                }
            }
        }

        self.sound(Sfx::Explosion);
        self.arena.scene.blasts.push(Blast {
            position: at,
            radius,
            ticks: BLAST_SHOWN,
        });
        self.arena.impacts.push(Impact::Explosion { at, radius });
    }

    pub(super) fn run_shots(&mut self) {
        let scene = &mut self.arena.scene;

        scene.blasts.retain_mut(|blast| {
            blast.ticks = blast.ticks.saturating_sub(1);

            blast.ticks > 0
        });
        scene.beams.retain_mut(|beam| {
            beam.ticks = beam.ticks.saturating_sub(1);

            beam.ticks > 0
        });

        let shots = std::mem::take(&mut scene.shots);

        for mut shot in shots {
            if self.fly(&mut shot) {
                self.arena.scene.shots.push(shot);
            }
        }
    }

    /// Moves a shot on by a tick. Says whether it is still flying.
    fn fly(&mut self, shot: &mut Shot) -> bool {
        shot.age += 1;

        match shot.kind {
            ShotKind::Boomerang => return self.fly_bone(shot),
            ShotKind::Venom => {
                let speed = (shot.velocity.length() + VENOM_ACCELERATION).min(VENOM_SPEED.1);

                shot.velocity = shot.velocity.normalize_or_zero() * speed.max(VENOM_SPEED.0);
                shot.position += shot.velocity;
            }
            ShotKind::Fireball => {
                let speed = shot.velocity.length();
                let speed = if speed < shot.top_speed {
                    speed + FIRE_ACCELERATION
                } else {
                    speed
                };

                shot.velocity = shot.velocity.normalize_or_zero() * speed;

                if let Some(straight) = &mut shot.straight {
                    *straight += shot.velocity;

                    let phase = (SWAY_DEGREES * shot.age as f32).to_radians();
                    let aside = shot.velocity.normalize_or_zero().perp() * phase.sin() * SWAY;

                    shot.position = *straight + aside;
                } else {
                    shot.position += shot.velocity;
                }
            }
            _ => shot.position += shot.velocity,
        }

        let at = shot.position;

        match shot.kind {
            ShotKind::Arrow => self.arena.impacts.push(Impact::Arrow {
                at,
                direction: shot.velocity.normalize_or_zero(),
            }),
            ShotKind::IceBolt => self.arena.impacts.push(Impact::Ice {
                at,
                direction: shot.velocity.normalize_or_zero(),
            }),
            ShotKind::Fireball => self.arena.impacts.push(Impact::Fire { at }),
            _ => {}
        }

        let outside = at.cmplt(Vec2::ZERO).any() || at.cmpgt(self.map.size()).any();
        let gone = outside
            || shot.age >= MOST_TICKS
            || shot.kind == ShotKind::Venom && shot.age >= VENOM_TICKS;
        let spent = match shot.kind {
            ShotKind::Arrow => self.arrow_hits(shot),
            ShotKind::BoneArrow => self.bone_arrow_hits(shot),
            ShotKind::IceBolt => self.bolt_hits(shot),
            ShotKind::Fireball => self.fire_hits(shot),
            ShotKind::Venom => {
                self.venom_hits(shot);

                false
            }
            ShotKind::Beet | ShotKind::Toxin => {
                let spent = self.struck_player(shot, at)
                    || self.stopping(at).is_some_and(|object| object.solid);

                if spent && shot.kind == ShotKind::Toxin {
                    self.sound(Sfx::ToxinHit);
                }

                spent
            }
            ShotKind::Boomerang => false,
            ShotKind::Siege | ShotKind::NuclearSiege => self.siege_hits(shot),
        };
        let spent = spent || gone;

        if spent && shot.kind == ShotKind::Arrow {
            self.arrow_spent(shot);
        }

        !spent
    }

    /// A ballista's arrow deals what its owner would.
    fn siege_hits(&mut self, shot: &mut Shot) -> bool {
        let Some((index, by)) = self.enemy_near(shot).zip(shot.blow.by) else {
            return false;
        };
        let damage = self.damage_of(by);

        self.damage_enemy(index, damage, Blow::NOBODY);

        true
    }

    /// Hurts the player a hostile shot touches. Says whether it touched one.
    fn struck_player(&mut self, shot: &Shot, at: Vec2) -> bool {
        let Some(id) = self.player_near(at) else {
            return false;
        };

        self.hurt_player(id, shot.hearts);

        true
    }

    fn player_near(&self, at: Vec2) -> Option<PlayerId> {
        self.players
            .iter()
            .filter(|(_, player)| player.fighter.dead == 0)
            .find(|(_, player)| self.body.at(player.position).distance(at) <= HIT_SLACK)
            .map(|(&id, _)| id)
    }

    /// The first enemy a shot of a player touches and has not gone through.
    fn enemy_near(&self, shot: &Shot) -> Option<usize> {
        self.arena.scene.enemies.iter().position(|enemy| {
            enemy.alive()
                && !enemy.species.unbreakable()
                && !shot.struck.contains(&enemy.id)
                && enemy.shape().within(shot.position, HIT_SLACK)
        })
    }

    /// The first thing a shot can hurt or freeze where it is. The original meets
    /// animals before what stands in the world and that before walls, and passes
    /// through what grows.
    fn object_near(&self, shot: &Shot) -> Option<usize> {
        self.map
            .objects()
            .iter()
            .enumerate()
            .filter(|(_, object)| {
                !shot.struck.contains(&object.id)
                    && object.name != RAINBOW
                    && object.kind != Kind::Plant
                    // Ice breaks such a wall before the bolt could stop at it.
                    && !(shot.kind == ShotKind::IceBolt && object.name == crate::dungeon::WALL)
                    && (object.solid || gather::breakable(object) || victims::is_animal(object))
                    && object.shape().contains(shot.position)
            })
            .min_by_key(|(_, object)| {
                if victims::is_animal(object) {
                    0
                } else if gather::breakable(object) || object.structure.is_some() {
                    1
                } else {
                    2
                }
            })
            .map(|(index, _)| index)
    }

    /// Hurts what an object is when a shot strikes it. Says whether the object
    /// stops shots.
    fn strike_object(&mut self, index: usize, force: f32) -> bool {
        let object = &self.map.objects()[index];
        let id = object.id;

        if victims::is_animal(object) {
            self.hurt_animal(id, force);
        } else if object.structure.is_none() && gather::breakable(object) {
            let force = self.blow_force(index, force);

            self.damage_object(index, force, true);
        } else if let Some(hit) = crate::sound::hit_of(object) {
            // What takes no harm is still heard.
            self.sound(hit);
        }

        true
    }

    fn arrow_hits(&mut self, shot: &mut Shot) -> bool {
        let Some(by) = shot.blow.by else {
            return false;
        };
        let damage = self.damage_of(by);
        let pierces = shot.tier >= tier_of(PIERCING_BOW);
        let mut hit = None;

        if let Some(index) = self.enemy_near(shot) {
            let target = &self.arena.scene.enemies[index];

            if target.health >= target.max_health && target.health <= damage {
                self.feat_done(feat::SHARPSHOOTER);
            }

            let enemy = &mut self.arena.scene.enemies[index];

            if shot.tier >= tier_of(CRYSTAL_BOW) {
                self.sounds.push(Sfx::Freeze);
                enemy.frozen = ICE_FREEZE;
            }

            if shot.tier >= tier_of(DEMON_BOW) {
                enemy.burning = ARROW_BURN;
                enemy.mind.hurt_by = Some(by);
            }

            hit = Some(enemy.id);
            self.strike_foe(index, damage, shot.blow);
        } else if let Some(index) = self.object_near(shot) {
            let id = self.map.objects()[index].id;
            let target = &self.map.objects()[index];

            if victims::is_animal(target) || gather::breakable(target) {
                if shot.tier >= tier_of(DEMON_BOW) {
                    self.ignite_object(id, ARROW_BURN);
                }

                hit = Some(id);
                self.strike_object(index, damage);
            } else {
                return true;
            }
        }

        let Some(hit) = hit else {
            return false;
        };

        shot.struck.push(hit);

        if shot.tier >= tier_of(NUCLEAR_BOW) {
            let chance = SLUDGE
                + if self.has_buff(buff::LUCKY) {
                    LUCKY_SLUDGE
                } else {
                    0
                };

            if self.rng.per_mille(chance) {
                self.drop_item(TOXIC_SLUDGE.to_owned(), 1, shot.position);
            }
        }

        if shot.tier >= tier_of(COSMIC_BOW) {
            let blast = ARROW_BLAST_BONUS + 2.0 * damage;

            self.explode(
                shot.position,
                PERK_RADIUS,
                blast,
                Owner::Player(by),
                Blow::of(by),
            );
        }

        !pierces
    }

    /// A golden arrow leaves coins wherever it ends.
    fn arrow_spent(&mut self, shot: &Shot) {
        if shot.tier >= tier_of(GOLDEN_BOW)
            && let Some(coins) = self.rng.pick(&ARROW_COINS)
        {
            let at = shot.position.clamp(Vec2::ZERO, self.map.size());

            self.drop_item(gather::COIN.to_owned(), coins, at);
        }
    }

    /// A skeleton's arrow goes through walls, and through a player who cannot be
    /// hurt.
    fn bone_arrow_hits(&mut self, shot: &Shot) -> bool {
        if let Some(id) = self.player_near(shot.position) {
            return self.hurt_player(id, shot.hearts);
        }

        let Some((id, built)) = self
            .map
            .objects()
            .iter()
            .find(|object| {
                (victims::is_animal(object) || victims::is_demolishable(object))
                    && object.shape().contains(shot.position)
            })
            .map(|object| (object.id, victims::is_demolishable(object)))
        else {
            return false;
        };

        if built {
            self.hurt_structure(id, f32::from(shot.hearts));
        } else {
            self.hurt_animal(id, f32::from(shot.hearts));
        }

        true
    }

    /// Ice holds what it hits, of friend or foe.
    fn bolt_hits(&mut self, shot: &Shot) -> bool {
        if shot.hostile {
            if let Some(id) = self.player_near(shot.position) {
                if self.hurt_player(id, shot.hearts) {
                    self.chill_player(id, CHILL_TICKS);
                }

                return true;
            }
        } else if let Some(index) = self.enemy_near(shot) {
            let enemy = &mut self.arena.scene.enemies[index];

            self.sounds.push(Sfx::Freeze);
            enemy.frozen = ICE_FREEZE;

            if let Some(by) = shot.blow.by {
                let damage = self.damage_of(by);

                self.strike_foe(index, damage, shot.blow);
            }

            return true;
        }

        let Some(index) = self.object_near(shot) else {
            return false;
        };
        let object = &self.map.objects()[index];
        let id = object.id;

        if object.structure.is_none() {
            let holder = shot.blow.by.or_else(|| self.players.keys().next().copied());
            let force = holder.map_or(0.0, |id| self.damage_of(id));

            self.sound(Sfx::Freeze);
            self.freeze_object(id, ICE_FREEZE);
            self.strike_object(index, force);
        }

        true
    }

    fn fire_hits(&mut self, shot: &Shot) -> bool {
        let at = shot.position;
        let struck = if shot.hostile {
            self.player_near(at).is_some()
        } else {
            self.enemy_near(shot).is_some()
        };

        if !struck && self.object_near(shot).is_none() {
            return false;
        }

        self.burst_fireball(shot);

        true
    }

    fn burst_fireball(&mut self, shot: &Shot) {
        let radius = if shot.straight.is_some() {
            ROD_FIRE_RADIUS
        } else {
            FIRE_RADIUS
        };
        let (owner, damage) = match shot.blow.by {
            Some(by) => {
                let bonus = if shot.straight.is_some() {
                    0.0
                } else {
                    FIRE_BONUS
                };

                (Owner::Player(by), bonus + self.damage_of(by))
            }
            None if shot.thrower == 0 && shot.hearts == SKULL_HEARTS => {
                (Owner::Enemy, self.blast_damage())
            }
            None => (Owner::Nobody, self.blast_damage()),
        };

        self.explode(shot.position, radius, damage, owner, shot.blow);
    }

    /// A venomous bolt goes through everything, poisoning what it passes that
    /// is not poisoned yet.
    fn venom_hits(&mut self, shot: &Shot) {
        let by = shot.blow.by;

        for enemy in &mut self.arena.scene.enemies {
            if enemy.poisoned == 0
                && enemy.alive()
                && !enemy.species.unbreakable()
                && enemy.species != Species::Spikes
                && enemy.shape().within(shot.position, HIT_SLACK)
            {
                enemy.poisoned = VENOM_POISON;
                enemy.mind.hurt_by = by;
                self.sounds.push(Sfx::PoisonHit);
            }
        }

        let met: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| Self::venom_takes(object) && object.shape().contains(shot.position))
            .map(|object| object.id)
            .collect();

        for id in met {
            self.envenom(id);
        }
    }

    /// The skeleton king's bone flies out ever faster, then comes back to him.
    fn fly_bone(&mut self, shot: &mut Shot) -> bool {
        let Some(king) = self
            .arena
            .scene
            .enemies
            .iter()
            .position(|enemy| enemy.id == shot.thrower && enemy.alive())
        else {
            return false;
        };
        let home = self.arena.scene.enemies[king].position;
        let from = shot.position;
        let speed = shot.velocity.length();
        let outside = from.cmplt(Vec2::ZERO).any() || from.cmpgt(self.map.size()).any();
        let mut returning = shot.age > BONE_OUT_TICKS;

        if !returning && outside {
            shot.age = BONE_OUT_TICKS + 1;
            returning = true;
        }

        if returning {
            if shot.age == BONE_OUT_TICKS + 1 {
                shot.struck.clear();
            }

            shot.velocity = (home - from).normalize_or_zero() * speed;
        } else {
            shot.velocity = shot.velocity.normalize_or_zero() * (speed + BONE_ACCELERATION);
        }

        shot.position += shot.velocity;

        let hit: Vec<PlayerId> = self
            .players
            .iter()
            .filter(|(_, player)| player.fighter.dead == 0)
            .filter(|(_, player)| ai::crosses(self.body.at(player.position), from, shot.position))
            .map(|(&id, _)| id)
            .collect();

        for id in hit {
            // Players are told apart from objects by what is past any object id.
            let mark = u32::MAX - id.number();

            if !shot.struck.contains(&mark) && self.hurt_player(id, shot.hearts) {
                shot.struck.push(mark);
            }
        }

        let caught = returning && from.distance(home) <= speed.max(HIT_SLACK);

        if caught {
            self.sounds.push(Sfx::BoneCatch);

            let rest = self.rng.range(BONE_REST.0, BONE_REST.1);
            let mind = &mut self.arena.scene.enemies[king].mind;

            mind.struck = true;
            mind.rest = rest;
        }

        !caught
    }
}

/// The tier of a bow, as the bows are counted.
fn tier_of(item: u16) -> u8 {
    crate::registry::item_number(item).map_or(u8::MAX, |item| crate::gear::tier(item.key))
}
