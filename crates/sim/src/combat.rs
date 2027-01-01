//! Fighting: who is in it, what flies between them and what a blow does. The rules are
//! those of Forager 4.1.9.

use crate::Sfx;
use crate::mask::{Outline, Shape};
use std::collections::{BTreeMap, BTreeSet};

use glam::Vec2;

pub(crate) use self::ai::crosses;
pub use self::bestiary::Species;
pub use self::life::{FighterState, GAME_OVER_LEAD, GAME_OVER_TICKS};
pub(crate) use self::life::{ROLL_SPEED, ROLL_TILT};
pub use self::shots::{Beam, BeamKind, Blast, Bomb, Shot, ShotKind};
pub(crate) use self::weapons::{BOMB, EMP};
pub use self::weapons::{Fighter, RodKind};

use crate::map::Area;
use crate::stats::skill;
use crate::vitals::buff;
use crate::{Command, PlayerId, World, gather, vec2};

mod ai;
mod bestiary;

pub(crate) use self::path::route;

mod casters;
mod elements;
mod life;
mod overlords;
pub(crate) mod path;
mod reap;
mod shots;
mod victims;
mod walkers;
mod weapons;

/// How long what was struck shows it.
const FLASH_TICKS: u16 = 8;
/// The sword's and the pickaxe's greedy coin, in percent of blows.
const GREEDY_PERCENT: u32 = 75;
const HARD_HEALTH: f32 = 1.25;
/// The share of a blow that bosses take on top, with their skill and with a skull
/// weapon.
const BOSS_SKILL_BONUS: f32 = 0.25;
const SKULL_WEAPON_BONUS: f32 = 0.125;
const SKULL_WEAPONS: [u16; 3] = [117, 123, 128];

/// What an enemy is doing, for the eyes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pose {
    #[default]
    Idle,
    Walk,
    /// About to strike.
    Windup,
    Attack,
}

/// Something that fights back.
#[derive(Clone, Debug, PartialEq)]
pub struct Enemy {
    /// Shares the numbers of the world's objects.
    pub id: u32,
    pub species: Species,
    pub position: Vec2,
    pub health: f32,
    pub max_health: f32,
    pub facing_left: bool,
    pub pose: Pose,
    /// Ticks it cannot move or attack.
    pub frozen: u16,
    /// Ticks it shows flames.
    pub burning: u16,
    /// Ticks the venom still works.
    pub poisoned: u16,
    /// Ticks left of the mark a blow leaves.
    pub flash: u16,
    /// A big skeleton.
    pub big: bool,
    /// One of those the last of which leaves a chest.
    pub drops_chest: bool,
    /// How high above the ground it jumps.
    pub lift: f32,
    /// How far a watcher's gaze has gathered, from 0 to 1.
    pub charge: f32,
    /// Relative to the position.
    pub extent: Area,
    /// Set where only some of that space collides.
    silhouette: Outline,
    /// Its number in the room of `data.win`, which doors list.
    pub instance: Option<u32>,
    /// Experience it gives.
    pub xp: u32,
    /// Where players have to be for it to act; anywhere near, outdoors.
    zone: Option<Area>,
    mind: ai::Mind,
}

impl Enemy {
    /// Whether a skeleton stays when day breaks, which its record keeps.
    pub const fn survives_day(&self) -> bool {
        self.mind.survives_day
    }

    pub(crate) const fn set_survives_day(&mut self, stays: bool) {
        self.mind.survives_day = stays;
    }

    pub fn new(species: Species, id: u32, position: Vec2) -> Self {
        let health = species.stats().health;
        let half = species.fallback_half();

        Self {
            id,
            species,
            position,
            health,
            max_health: health,
            facing_left: false,
            pose: Pose::Idle,
            frozen: 0,
            burning: 0,
            poisoned: 0,
            flash: 0,
            big: false,
            drops_chest: false,
            lift: 0.0,
            charge: 0.0,
            extent: Area {
                min: vec2(-half, -half * 1.5),
                max: vec2(half, half * 0.5),
            },
            silhouette: None,
            instance: None,
            xp: (health * species.stats().experience.0) as u32,
            zone: None,
            mind: ai::Mind::new(position),
        }
    }

    pub fn area(&self) -> Area {
        self.extent.at(self.position)
    }

    /// What of the area collides.
    pub fn shape(&self) -> Shape<'_> {
        Shape::of(self.silhouette.as_deref(), self.area(), 0)
    }

    pub fn centre(&self) -> Vec2 {
        let area = self.area();

        (area.min + area.max) * 0.5
    }

    fn alive(&self) -> bool {
        self.health > 0.0
    }

    /// The hearts a blow of it takes.
    pub(crate) fn damage(&self) -> u8 {
        if self.big {
            bestiary::BIG_DAMAGE
        } else {
            self.species.stats().damage
        }
    }
}

/// What dealt a blow, which decides what it brings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weapon {
    Pickaxe,
    Sword,
    Bow,
    Rod(RodKind),
    Obliterator,
    Bomb,
    /// Lightning, venom, droids, turrets and the like.
    Other,
}

impl Weapon {
    /// Whether a player strikes with it themselves.
    const fn is_own(self) -> bool {
        matches!(
            self,
            Self::Pickaxe | Self::Sword | Self::Bow | Self::Rod(_) | Self::Obliterator
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blow {
    pub weapon: Weapon,
    pub by: Option<PlayerId>,
}

impl Blow {
    /// Of nobody in particular.
    pub const NOBODY: Self = Self {
        weapon: Weapon::Other,
        by: None,
    };

    /// Of something a player set off.
    pub(crate) const fn of(by: PlayerId) -> Self {
        Self {
            weapon: Weapon::Other,
            by: Some(by),
        }
    }
}

/// Something that hit the world in the last step, which doors, switches and walls
/// react to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Impact {
    /// `cuts` says whether it takes down what grows, as the best swords do.
    Sword {
        area: Area,
        from: Vec2,
        cuts: bool,
    },
    Pickaxe {
        at: Vec2,
        from: Vec2,
    },
    Arrow {
        at: Vec2,
        direction: Vec2,
    },
    /// A thunder rod's.
    Beam {
        from: Vec2,
        to: Vec2,
    },
    /// A watcher's.
    Gaze {
        from: Vec2,
        to: Vec2,
    },
    Fire {
        at: Vec2,
    },
    Ice {
        at: Vec2,
        direction: Vec2,
    },
    Explosion {
        at: Vec2,
        radius: f32,
    },
}

/// What is in the fight and changes all the time. Guests are sent all of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    /// The run in the Void, while one is on.
    pub void: Option<crate::VoidView>,
    pub enemies: Vec<Enemy>,
    pub shots: Vec<Shot>,
    pub beams: Vec<Beam>,
    pub blasts: Vec<Blast>,
    pub bombs: Vec<Bomb>,
    /// Fishing lines that are out.
    pub bobbers: Vec<crate::fishing::Bobber>,
    /// Games at slot machines.
    pub slot_games: Vec<crate::economy::SlotGame>,
    /// An atomic bomb on its way down, and for how many ticks it has been.
    pub atomic: Option<(Vec2, u16)>,
    /// Where stars are coming down, and the ticks left.
    pub falling: Vec<(Vec2, u16)>,
    /// Strength and rate of each kind of weather that is on.
    pub weather: [Option<(f32, f32)>; crate::WEATHERS],
    pub bolts: Vec<crate::Bolt>,
    /// The objects and animals the venom is eating.
    pub envenomed: Vec<u32>,
}

#[derive(Default)]
pub(crate) struct Arena {
    pub(crate) scene: Scene,
    /// The enemies of the rooms as they are on entering.
    nest: Vec<Enemy>,
    /// Who died in this step and of what.
    fallen: Vec<(u32, Blow)>,
    impacts: Vec<Impact>,
    /// Instance ids of dungeon enemies that died in this step.
    slain: Vec<u32>,
    /// Instance ids of enemies that are kept from acting.
    pub(crate) stilled: BTreeSet<u32>,
    /// Ticks each burning object still burns.
    burning: BTreeMap<u32, u16>,
    /// Ticks the venom aura still works on each object it reached.
    envenomed: BTreeMap<u32, u16>,
    /// Lightning on its way to something.
    zaps: Vec<elements::Zap>,
    /// Objects under ice.
    chilled: BTreeSet<u32>,
    /// Where the first player of the world appeared.
    pub(crate) home: Option<Vec2>,
    /// Who spent energy last, and so pays when there is none.
    pub(crate) tired: Option<PlayerId>,
    pub(crate) deaths: u32,
}

impl World {
    /// Moves the enemies among the objects into the fight. To be called once
    /// everything is on the map.
    pub fn muster(&mut self) {
        let found: Vec<u32> = self
            .map
            .objects()
            .iter()
            // A spike trap somebody built is a structure, not an enemy.
            .filter(|object| object.structure.is_none() && Species::of(&object.name).is_some())
            .map(|object| object.id)
            .collect();

        for id in found {
            let Some(object) = self.map.object_by_id(id) else {
                continue;
            };
            let Some(species) = Species::of(&object.name) else {
                continue;
            };
            let object = object.clone();
            let mut enemy = Enemy::new(species, id, object.position);

            if object.extent != Area::default() {
                enemy.extent = object.extent;
            }

            self.reshape(&mut enemy);

            let room = self
                .map
                .rooms()
                .iter()
                .find(|room| room.area.contains(object.position));

            if let Some(room) = room {
                enemy.instance = room.instances.get(&id).copied();
                enemy.zone = Some(
                    room.zones
                        .iter()
                        .copied()
                        .find(|zone| zone.contains(object.position))
                        .unwrap_or(room.area),
                );
                enemy.big = room.large.contains(&id);
                enemy
                    .mind
                    .settle(species, object.position - room.area.min, room.area.min);
                self.arena.nest.push(enemy.clone());
                self.spawned_anew(&mut enemy);
            } else {
                enemy.health = object.health;
                enemy.mind.survives_day = species != Species::Skeleton;

                if object.max_health > 0 {
                    enemy.max_health = object.max_health as f32;
                }

                if object.xp > 0 {
                    enemy.xp = object.xp;
                }
            }

            self.map.remove(id);
            self.arena.scene.enemies.push(enemy);
        }

        self.survey_dungeons();
    }

    /// A fresh enemy, numbered like any other new thing and as large as the game's
    /// data says.
    pub(crate) fn enemy_at(&mut self, species: Species, position: Vec2) -> Enemy {
        let mut enemy = Enemy::new(species, self.next_object, position);

        self.next_object += 1;
        enemy.mind.deaths_at = self.arena.deaths;

        if let Some(prototype) = self.prototypes.get(species.object_name()) {
            enemy.extent = prototype.extent;
        }

        enemy.extent.min *= species.scale();
        enemy.extent.max *= species.scale();
        self.reshape(&mut enemy);

        enemy
    }

    /// Gives an enemy the box and mask of the picture it shows.
    pub(crate) fn reshape(&self, enemy: &mut Enemy) {
        let Some(silhouette) = self.silhouettes.get(enemy.species.pose_sprite(enemy.pose)) else {
            return;
        };
        let scale = enemy.species.scale();

        enemy.extent = silhouette.extent;
        enemy.extent.min *= scale;
        enemy.extent.max *= scale;
        enemy.silhouette = (!silhouette.masks.is_empty()).then(|| silhouette.clone());
    }

    /// Calls up a boss where the player who used its sigil stands, which only
    /// works outdoors.
    pub(crate) fn summon_overlord(&mut self, species: Species, at: Vec2) -> bool {
        if !self.outdoors(at) || self.map.tiles().is_empty() {
            return false;
        }

        let mut enemy = self.enemy_at(species, at);

        self.spawned_anew(&mut enemy);
        self.arena.scene.enemies.push(enemy);

        true
    }

    /// What the game rolls when an enemy is created.
    pub(crate) fn spawned_anew(&mut self, enemy: &mut Enemy) {
        let stats = enemy.species.stats();

        if enemy.big {
            enemy.max_health = bestiary::BIG_HEALTH;
        }

        let mut health = enemy.max_health;
        let experience = if enemy.big {
            bestiary::BIG_EXPERIENCE
        } else {
            (
                (health * stats.experience.0) as u32,
                (health * stats.experience.1) as u32,
            )
        };

        enemy.xp = self.rng.range(experience.0, experience.1);

        if self.character.is_hard() {
            health *= HARD_HEALTH;
        }

        enemy.max_health = health;
        enemy.health = health;
    }

    pub fn enemies(&self) -> &[Enemy] {
        &self.arena.scene.enemies
    }

    pub const fn scene(&self) -> &Scene {
        &self.arena.scene
    }

    /// Takes over what a mirror is told.
    pub fn set_scene(&mut self, scene: Scene) {
        self.arena.scene = scene;
    }

    /// What struck in the last step.
    pub fn impacts(&self) -> &[Impact] {
        &self.arena.impacts
    }

    /// Instance ids of the dungeon enemies that died in the last step.
    pub fn slain(&self) -> &[u32] {
        &self.arena.slain
    }

    pub fn enemy_alive(&self, instance: u32) -> bool {
        self.enemies()
            .iter()
            .any(|enemy| enemy.instance == Some(instance) && enemy.alive())
    }

    /// Keeps a dungeon enemy from acting, as a watcher without power is.
    pub fn set_stilled(&mut self, instance: u32, stilled: bool) {
        if stilled {
            self.arena.stilled.insert(instance);
        } else {
            self.arena.stilled.remove(&instance);
        }
    }

    /// The bosses of sigils, with the deaths each still puts up with.
    pub fn boss_lives(&self) -> impl Iterator<Item = (Species, u32)> {
        let deaths = self.arena.deaths;

        self.enemies()
            .iter()
            .filter(|enemy| enemy.species.is_overlord())
            .map(move |enemy| {
                let left = ai::DEATHS_ENDURED.saturating_sub(enemy.mind.seen(deaths));

                (enemy.species, left)
            })
    }

    /// Tells a boss of a save how many deaths it has seen; one that saw too many
    /// is gone.
    pub fn set_boss_deaths(&mut self, id: u32, endured: u32) {
        self.arena
            .scene
            .enemies
            .retain(|enemy| enemy.id != id || endured < ai::DEATHS_ENDURED);

        if let Some(enemy) = self
            .arena
            .scene
            .enemies
            .iter_mut()
            .find(|enemy| enemy.id == id)
        {
            enemy.mind.endured = endured;
        }
    }

    /// What `DeathCount` was when a boss came, for a save that held `loaded`.
    pub fn deaths_before(enemy: &Enemy, loaded: u32) -> u32 {
        (loaded + enemy.mind.deaths_at).saturating_sub(enemy.mind.endured)
    }

    /// How often the players died since the world was loaded.
    pub const fn deaths(&self) -> u32 {
        self.arena.deaths
    }

    /// Takes the enemies of these kinds near a point out of the world, without a
    /// fight, and says where they were.
    pub(crate) fn banish(&mut self, around: Vec2, radius: f32, kinds: &[Species]) -> Vec<Vec2> {
        let mut places = Vec::new();

        self.arena.scene.enemies.retain(|enemy| {
            let gone = enemy.instance.is_none()
                && kinds.contains(&enemy.species)
                && enemy.position.distance(around) <= radius;

            if gone {
                places.push(enemy.position);
            }

            !gone
        });

        places
    }

    /// Adds an enemy that turned up.
    pub(crate) fn push_enemy(&mut self, enemy: Enemy) {
        self.arena.scene.enemies.push(enemy);
    }

    /// A skeleton of a layout stays when day breaks; one of them is the big kind.
    pub(crate) fn harden_skeleton(&mut self, id: u32, big: bool) {
        if let Some(enemy) = self
            .arena
            .scene
            .enemies
            .iter_mut()
            .find(|enemy| enemy.id == id)
        {
            enemy.mind.survives_day = true;
            enemy.big |= big;
        }
    }

    /// Takes away every enemy of the overworld within `radius`.
    pub(crate) fn vaporize(&mut self, around: Vec2, radius: f32) {
        self.arena
            .scene
            .enemies
            .retain(|enemy| enemy.instance.is_some() || enemy.position.distance(around) > radius);
    }

    /// Takes health from an enemy. What that brings follows at the end of the step.
    pub(crate) fn damage_enemy(&mut self, index: usize, amount: f32, blow: Blow) {
        let enemy = &mut self.arena.scene.enemies[index];

        if !enemy.alive() {
            return;
        }

        self.sounds.push(match enemy.species {
            Species::ThunderSpirit
            | Species::ThunderBoss
            | Species::Watcher
            | Species::ToxicCrystal
            | Species::ToxicGuardian => Sfx::RockClang,
            _ => Sfx::EnemyHit,
        });
        enemy.health = if blow.weapon == Weapon::Obliterator && !enemy.species.unbreakable() {
            0.0
        } else {
            enemy.health - amount
        };
        enemy.flash = FLASH_TICKS;

        if !enemy.alive() {
            self.arena.fallen.push((enemy.id, blow));
        }
    }

    /// A blow a player struck themselves: bosses take more from some, and the
    /// greedy shake coins loose. Natural spikes cannot be harmed.
    pub(crate) fn strike_foe(&mut self, index: usize, amount: f32, blow: Blow) {
        let enemy = &self.arena.scene.enemies[index];
        // A crystal still in the air is out of reach.
        let flying = enemy.species == Species::ToxicCrystal && enemy.mind.stage == ai::Stage::Jump;

        if enemy.species.unbreakable() || flying || !enemy.alive() {
            return;
        }

        let (species, at) = (enemy.species, enemy.position);
        let mut amount = amount;

        if species.is_boss()
            && blow.weapon.is_own()
            && let Some(id) = blow.by
        {
            let mut share = 1.0;

            if self.character.has(skill::BOSS_SLAYER) {
                share += BOSS_SKILL_BONUS;
            }

            if SKULL_WEAPONS.iter().any(|&item| self.has_gear(id, item)) {
                share += SKULL_WEAPON_BONUS;
            }

            amount *= share;
        }

        self.provoke(index);
        self.damage_enemy(index, amount, blow);

        if self.has_buff(buff::GREEDY) && self.rng.percent(GREEDY_PERCENT) {
            self.sound(Sfx::CoinSpawn);
            self.drop_item(gather::COIN.to_owned(), 1, at);
        }
    }

    /// One step of everything that fights, in the world that owns the game.
    pub(crate) fn fight(&mut self, commands: &BTreeMap<PlayerId, Command>) {
        self.tend_players();
        self.wield(commands);
        self.run_bombs();
        self.run_shots();
        self.run_zaps();
        self.thaw_objects();
        self.think();
        self.spring_traps();
        self.burn_objects();
        self.spread_venom();
        self.reap();
        self.populate();
    }

    /// Notes a pickaxe swing that no enemy and nothing breakable took.
    pub(crate) fn report_pickaxe(&mut self, from: Vec2, at: Vec2) {
        self.arena.impacts.push(Impact::Pickaxe { at, from });
    }

    /// Starts over what a step reports.
    pub(crate) fn forget_impacts(&mut self) {
        self.arena.impacts.clear();
        self.arena.slain.clear();
    }

    /// Brings the enemies of a dungeon back, unless somebody is still in it.
    pub(crate) fn reset_room(&mut self, area: Area) {
        if self
            .players
            .values()
            .any(|player| area.contains(player.position))
        {
            return;
        }

        let arena = &mut self.arena;

        arena
            .scene
            .enemies
            .retain(|enemy| !area.contains(enemy.position));
        arena
            .scene
            .shots
            .retain(|shot| !area.contains(shot.position));

        let mut back: Vec<Enemy> = arena
            .nest
            .iter()
            .filter(|enemy| {
                enemy
                    .zone
                    .is_some_and(|zone| area.contains((zone.min + zone.max) * 0.5))
            })
            .cloned()
            .collect();

        for enemy in &mut back {
            self.spawned_anew(enemy);
        }

        self.arena.scene.enemies.append(&mut back);
        self.unheard(|world| world.restore_room(area));
    }

    /// A shot at the players from something that is not an enemy.
    pub(crate) fn hurl(&mut self, kind: ShotKind, from: Vec2, velocity: Vec2, hearts: u8) {
        self.arena
            .scene
            .shots
            .push(Shot::hostile(kind, from, velocity, hearts));
    }

    pub(crate) fn arena_shot(&mut self, shot: Shot) {
        self.arena.scene.shots.push(shot);
    }

    pub(crate) fn arena_atomic(&mut self) -> &mut Option<(Vec2, u16)> {
        &mut self.arena.scene.atomic
    }

    /// Hurts and sets on fire every enemy within `radius`.
    pub(crate) fn blight(&mut self, at: Vec2, radius: f32, harm: f32, burn: u16) {
        for index in 0..self.arena.scene.enemies.len() {
            let enemy = &mut self.arena.scene.enemies[index];

            if enemy.position.distance(at) <= radius && !enemy.species.unbreakable() {
                enemy.burning = burn;
                self.damage_enemy(index, harm, Blow::NOBODY);
            }
        }
    }

    pub(crate) fn arena_bobbers_mut(&mut self) -> &mut Vec<crate::fishing::Bobber> {
        &mut self.arena.scene.bobbers
    }

    pub(crate) fn arena_beam(&mut self, beam: Beam) {
        self.arena.scene.beams.push(beam);
    }
}
