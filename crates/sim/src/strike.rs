//! Blows with a tool, and what breaking something brings.

use crate::map::{Kind, Object};
use crate::{
    Change, PlayerId, SWING_ENERGY, Vec2, World, buff, gather, loot, natural, sound, stats, story,
};

/// Experience of a plant's level obelisk and of the mining and lumberjacking ones.
const OBELISK_EXPERIENCE: f32 = 1.5;
const PLANT_SKILL_EXPERIENCE: f32 = 1.25;

/// Ticks after its last blow before a giant beet grows back.
const LET_ALONE: u16 = 600;
/// The share of a giant beet's health that grows back every tick then.
const REGROWTH: f32 = 1.0 / 1000.0;

pub(crate) fn is_giant_beet(name: &str) -> bool {
    name.starts_with("objGiantBeet")
}

impl World {
    /// Giant beets left alone grow back what was taken from them.
    pub(crate) fn regrow_beets(&mut self) {
        for wait in self.wounded_beets.values_mut() {
            *wait = wait.saturating_sub(1);
        }

        self.wounded_beets.retain(|_, wait| *wait > 0);

        let growing: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                is_giant_beet(&object.name)
                    && object.health < object.max_health as f32
                    && !self.wounded_beets.contains_key(&object.id)
            })
            .map(|object| object.id)
            .collect();

        for id in growing {
            if let Some(object) = self.map.object_by_id(id) {
                let full = object.max_health as f32;

                object.health = (object.health + full * REGROWTH).min(full);
            }
        }
    }

    pub(crate) fn strike(&mut self, id: PlayerId, from: Vec2, aim: Vec2) {
        let force = self.damage_of(id);
        let centre = from + self.middle;

        self.spit_venom(id, from, (aim - from).normalize_or_zero());

        if self.strike_enemy_with_pickaxe(id, centre, aim) {
            self.tire_of(id, SWING_ENERGY);

            return;
        }

        if self.obliterate_props(|area| gather::pointed(area, centre, aim)) {
            self.tire_of(id, SWING_ENERGY);

            return;
        }

        if self.strike_animal(centre, aim, force) {
            self.tire_of(id, SWING_ENERGY);

            return;
        }

        let Some(index) = gather::target(self.map.objects(), centre, aim)
            .filter(|&index| gather::breakable(&self.map.objects()[index]))
        else {
            if self.puzzle_target(centre, aim).is_some() {
                self.tire_of(id, SWING_ENERGY);
                self.report_pickaxe(centre, aim);
            } else if self.pry(centre, aim) == Some(true) {
                self.tire_of(id, SWING_ENERGY);
            }

            return;
        };

        self.tire_of(id, SWING_ENERGY);

        let object = &self.map.objects()[index];
        let (position, struck) = (object.position, object.id);
        let herb = object.kind == Kind::Plant;

        // What still grows cannot be hurt.
        if self.grows(struck) && object.frame < natural::GROWN {
            return;
        }

        if object.name == crate::VOID_PORTAL {
            self.take_portal_up(struck, position);

            return;
        }

        if object.structure.is_some() {
            self.harm_structure(struck, force);

            return;
        }

        self.toss_greedy_coin(position);
        self.scorch(id, struck);

        let force = self.blow_force(index, force);

        if self.damage_object(index, force, true) {
            self.proc_pickaxe(id, position, herb);
        }
    }

    /// What a tool's or a shot's blow takes from an object. A giant beet loses one
    /// health to any of them, however hard, unless the obliterator is owned.
    pub(crate) fn blow_force(&self, index: usize, force: f32) -> f32 {
        if is_giant_beet(&self.map.objects()[index].name) && !self.owns_obliterator() {
            force.min(1.0)
        } else {
            force
        }
    }

    /// Takes health from an object, breaking it once none is left. `by_player` says
    /// whether a player's tool did it. Says whether it broke.
    pub(crate) fn damage_object(&mut self, index: usize, force: f32, by_player: bool) -> bool {
        // Blows of nobody's, such as a falling star's, are not heard.
        if force > 0.0
            && force.is_finite()
            && let Some(hit) = sound::hit_of(&self.map.objects()[index])
        {
            self.sound(hit);
        }

        let object = self.map.object_mut(index);

        object.health -= force;

        if object.health > 0.0 {
            let (id, left, full) = (object.id, object.health, object.max_health);
            let crystal = object.name == story::GIANT_CRYSTAL;

            if crystal && full > 0 {
                let mined = 100.0 - f64::from(left) / f64::from(full) * 100.0;

                self.feat_set(story::feat::MINER, mined);
            }

            self.changes.push(Change::Struck(id));

            if is_giant_beet(&self.map.objects()[index].name) {
                self.wounded_beets.insert(id, LET_ALONE);
            }

            return false;
        }

        self.feat_broken(index);

        let multiplier = self.drop_multiplier(self.map.objects()[index].position);
        let lucky = self.has_buff(buff::LUCKY);
        let object = &self.map.objects()[index];
        let (id, position) = (object.id, object.position);
        let experience = self.experience_of(object, by_player);
        let loot = loot::resource(
            &object.name,
            object.frame,
            &self.character,
            loot::Luck { multiplier, lucky },
            &mut self.rng,
        );
        // What nobody's tool broke comes by itself only with automation.
        let collect = !by_player && self.character.has(stats::skill::AUTOMATION);

        self.sound_fall(id, &loot);

        for (item, count) in loot {
            self.scatter(item, count, position, None, collect);
        }

        self.sprouts.remove(&id);
        self.remove_object(id);

        if experience > 0.0 {
            self.gain_experience(experience);
        }

        self.hurry_spawns();

        true
    }

    /// Destroys an object as a blow of nobody's would.
    pub(crate) fn destroy(&mut self, id: u32) {
        let Some(index) = self.map.objects().iter().position(|object| object.id == id) else {
            return;
        };

        if self.map.objects()[index].structure.is_some() {
            self.harm_structure(id, f32::INFINITY);
        } else {
            self.damage_object(index, f32::INFINITY, false);
        }
    }

    /// What breaking an object teaches, before what raises all experience.
    fn experience_of(&self, object: &Object, by_player: bool) -> f32 {
        let mut experience = object.xp as f32;

        if object.kind == Kind::Plant && self.character.has(stats::skill::HARVEST) {
            experience = (experience * PLANT_SKILL_EXPERIENCE).ceil();
        }

        if !by_player {
            return (experience * 0.5).ceil();
        }

        let obelisk = loot::obelisk_of(&object.name);

        if obelisk.is_some_and(|id| self.has_buff(id)) {
            experience *= OBELISK_EXPERIENCE;
        }

        experience
    }
}
