//! Fighting: who is in it, what flies between them and what a blow does. The rules are
//! those of Forager 4.1.9; what the game's code does not tell is marked as guessed
//! where it is set.

use std::collections::{BTreeMap, BTreeSet};

use glam::Vec2;

pub(crate) use self::ai::crosses;
pub use self::bestiary::Species;
pub use self::life::{FighterState, GAME_OVER_LEAD, GAME_OVER_TICKS};
pub(crate) use self::life::{ROLL_SPEED, ROLL_TILT};
pub use self::shots::{Beam, BeamKind, Blast, Bomb, Shot, ShotKind};
pub(crate) use self::weapons::BOMB;
pub use self::weapons::{Ally, Fighter, RodKind};

use crate::map::Area;
use crate::{Command, PlayerId, World, vec2};

mod ai;
mod bestiary;
mod life;
mod path;
mod reap;
mod shots;
mod weapons;
mod wild;

/// How long what was struck shows it.
const FLASH_TICKS: u16 = 8;
/// The box of an enemy whose sprite was not looked up.
const FALLBACK_EXTENT: Area = Area {
    min: vec2(-6.0, -10.0),
    max: vec2(6.0, 2.0),
};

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
    /// Relative to the position.
    pub extent: Area,
    /// Its number in the room of `data.win`, which doors list.
    pub instance: Option<u32>,
    /// Experience it gives.
    pub xp: u32,
    /// Where players have to be for it to act; anywhere near, outdoors.
    zone: Option<Area>,
    mind: ai::Mind,
}

impl Enemy {
    pub fn new(species: Species, id: u32, position: Vec2) -> Self {
        let health = species.stats().health;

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
            extent: FALLBACK_EXTENT,
            instance: None,
            xp: species.experience(health),
            zone: None,
            mind: ai::Mind::new(species, position),
        }
    }

    pub fn area(&self) -> Area {
        self.extent.at(self.position)
    }

    pub fn centre(&self) -> Vec2 {
        let area = self.area();

        (area.min + area.max) * 0.5
    }

    fn alive(&self) -> bool {
        self.health > 0.0
    }
}

/// What dealt a blow, which decides what it brings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weapon {
    Pickaxe(u8),
    Sword(u8),
    Bow(u8),
    Rod(RodKind),
    Obliterator,
    Bomb,
    /// Lightning, venom, droids, allies and the like.
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blow {
    pub weapon: Weapon,
    pub by: Option<PlayerId>,
}

/// Something that hit the world in the last step, which doors, switches and walls
/// react to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Impact {
    Sword { area: Area, from: Vec2 },
    Pickaxe { at: Vec2, from: Vec2 },
    Arrow { at: Vec2, direction: Vec2 },
    Beam { from: Vec2, to: Vec2 },
    Fire { at: Vec2 },
    Ice { at: Vec2, direction: Vec2 },
    Explosion { at: Vec2, radius: f32 },
}

/// What is in the fight and changes all the time. Guests are sent all of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub enemies: Vec<Enemy>,
    pub shots: Vec<Shot>,
    pub beams: Vec<Beam>,
    pub blasts: Vec<Blast>,
    pub bombs: Vec<Bomb>,
    pub allies: Vec<Ally>,
}

#[derive(Default)]
pub(crate) struct Arena {
    scene: Scene,
    /// The enemies of the rooms as they are on entering.
    nest: Vec<Enemy>,
    /// Who died in this step and of what.
    fallen: Vec<(u32, Blow)>,
    impacts: Vec<Impact>,
    /// Instance ids of dungeon enemies that died in this step.
    slain: Vec<u32>,
    /// Instance ids of enemies that are kept from acting.
    stilled: BTreeSet<u32>,
    /// Ticks each burning object still burns.
    burning: BTreeMap<u32, u16>,
    /// Ticks until something may turn up outdoors.
    wild_wait: u32,
    /// Where the first player of the world appeared.
    pub(crate) home: Option<Vec2>,
    /// Who spent energy last, and so pays when there is none.
    pub(crate) tired: Option<PlayerId>,
    deaths: u32,
}

impl World {
    /// Moves the enemies among the objects into the fight. To be called once
    /// everything is on the map.
    pub fn muster(&mut self) {
        let found: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| Species::of(&object.name).is_some())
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

                if room.large.contains(&id) {
                    enemy.big = true;
                    enemy.max_health *= bestiary::BIG_HEALTH;
                    enemy.health = enemy.max_health;
                    enemy.xp = species.experience(enemy.max_health);
                }

                enemy
                    .mind
                    .follow_path(species, object.position - room.area.min, room.area.min);
                self.arena.nest.push(enemy.clone());
            } else {
                enemy.health = object.health;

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

    /// Keeps a dungeon enemy from acting, as powered receptors do to watchers.
    pub fn set_stilled(&mut self, instance: u32, stilled: bool) {
        if stilled {
            self.arena.stilled.insert(instance);
        } else {
            self.arena.stilled.remove(&instance);
        }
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

    /// Takes health from an enemy. What that brings follows at the end of the step.
    pub(crate) fn damage_enemy(&mut self, index: usize, amount: f32, blow: Blow) {
        let enemy = &mut self.arena.scene.enemies[index];

        if !enemy.alive() {
            return;
        }

        enemy.health = if blow.weapon == Weapon::Obliterator {
            0.0
        } else {
            enemy.health - amount
        };
        enemy.flash = FLASH_TICKS;

        if !enemy.alive() {
            self.arena.fallen.push((enemy.id, blow));
        }
    }

    /// One step of everything that fights, in the world that owns the game.
    pub(crate) fn fight(&mut self, commands: &BTreeMap<PlayerId, Command>) {
        self.tend_players();
        self.wield(commands);
        self.run_allies();
        self.run_bombs();
        self.run_shots();
        self.think();
        self.burn_objects();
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
        arena.scene.enemies.extend(
            arena
                .nest
                .iter()
                .filter(|enemy| {
                    enemy
                        .zone
                        .is_some_and(|zone| area.contains((zone.min + zone.max) * 0.5))
                })
                .cloned(),
        );
        arena
            .scene
            .shots
            .retain(|shot| !area.contains(shot.position));
        self.restore_room(area);
    }

    /// A shot at the players from something that is not an enemy.
    pub(crate) fn hurl(&mut self, kind: ShotKind, from: Vec2, velocity: Vec2, hearts: u8) {
        self.arena
            .scene
            .shots
            .push(Shot::hostile(kind, from, velocity, hearts));
    }

    pub(crate) fn arena_beam(&mut self, beam: Beam) {
        self.arena.scene.beams.push(beam);
    }
}
