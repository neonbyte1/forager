//! What a death brings: loot, experience and the perks of whoever did it. Amounts
//! are those of Forager 4.1.9.

use crate::CHEST;
use crate::story::feat;
use glam::Vec2;

use super::bestiary::Species;
use super::shots::{self, Owner};
use super::{Blow, Enemy};
use crate::gather::COIN;
use crate::stats::skill;
use crate::vitals::buff;
use crate::{CHEST_SMALL, Sfx, World, loot, registry, vec2};

const GOLDEN_SWORD: u16 = 122;
const NUCLEAR_SWORD: u16 = 304;
/// The pickaxe from which demons leave one more horn.
const HORN_PICKAXE: u16 = 116;
const SLUDGE_ITEMS: [u16; 2] = [311, 312];
const LEGENDARY_GEM: u16 = 213;
const GEMS: [u16; 4] = [31, 32, 33, 34];
const STAR_FRAGMENT: u16 = 211;
const TOXIC_SLUDGE: u16 = 312;
/// What the boss of the thunder spirits and of the wizrobs pick their piles from.
const THUNDER_PICKS: [u16; 6] = [89, 28, 28, 39, 24, 28];
const WIZROB_PICKS: [u16; 5] = [27, 34, 31, 33, 32];
const THUNDER_PILE: u32 = 8;
const WIZROB_PILE: u32 = 12;
const COINS: (u32, u32) = (1, 3);
const NUCLEAR_PERCENT: u32 = 50;
const VAMPIRE_WINGS: &str = "Forager.VampireWings";
const VAMPIRE_PERCENT: u32 = 30;
/// Share of all energy a kill gives back with its skill.
const KILL_ENERGY: f32 = 0.1;
const OBELISK_EXPERIENCE: f32 = 1.5;
/// How far apart the stacks of a pile fall.
const SCATTER: u32 = 12;
const SKULL_SPRITE: &str = "sprTreasureChestSkull";
const OVERLORD_CHESTS: [Vec2; 4] = [
    vec2(-16.0, -16.0),
    vec2(-16.0, 16.0),
    vec2(16.0, -16.0),
    vec2(16.0, 16.0),
];
/// Bosses of sigils keep their loot this far from the world's edge.
const OVERLORD_EDGE: f32 = 48.0;

/// The seal the chest of a dungeon's boss holds.
const fn seal_of(species: Species) -> Option<u16> {
    match species {
        Species::ThunderBoss => Some(160),
        Species::WizrobBoss => Some(162),
        Species::DemonBoss => Some(163),
        _ => None,
    }
}

impl World {
    /// Makes an enemy one of those whose last leaves a chest.
    pub fn set_chest_bearer(&mut self, id: u32) {
        if let Some(enemy) = self
            .arena
            .scene
            .enemies
            .iter_mut()
            .find(|enemy| enemy.id == id)
        {
            enemy.drops_chest = true;
        }
    }

    /// Settles everyone who died in this step.
    pub(super) fn reap(&mut self) {
        while let Some((id, blow)) = self.arena.fallen.pop() {
            let Some(index) = self
                .arena
                .scene
                .enemies
                .iter()
                .position(|enemy| enemy.id == id)
            else {
                continue;
            };
            let enemy = self.arena.scene.enemies.remove(index);

            self.bury(&enemy, blow);
        }
    }

    fn bury(&mut self, enemy: &Enemy, blow: Blow) {
        self.feat_slain(enemy);
        self.sound_death(enemy.species);
        self.arena.slain.extend(enemy.instance);
        self.scatter_loot(enemy, blow);
        self.reward_killer(blow);

        let mut experience = enemy.xp as f32;

        if self.has_buff(buff::COMBAT) {
            experience *= OBELISK_EXPERIENCE;
        }

        if experience > 0.0 {
            self.gain_experience(experience);
        }

        if self.has_buff(buff::ENRAGED) {
            let holder = blow.by.or_else(|| self.players.keys().next().copied());
            let damage = 12.0 + 2.0 * holder.map_or(0.0, |id| self.damage_of(id));
            // Whoever stands next to what they killed is not caught.
            let owner = holder.map_or(Owner::Nobody, Owner::Player);

            self.explode(
                enemy.position,
                shots::PERK_RADIUS,
                damage,
                owner,
                Blow::NOBODY,
            );
        }

        if enemy.species.is_boss() && enemy.instance.is_some() {
            let middle = enemy
                .zone
                .map_or(enemy.position, |zone| (zone.min + zone.max) * 0.5);

            self.disband(enemy);

            if let Some(seal) = seal_of(enemy.species) {
                self.reward_chest(middle, registry::key(seal));
            }
        }

        // In the Void bosses leave their drops but no chests.
        if enemy.species.is_overlord() && !self.in_void() {
            self.overlord_chests(enemy.position);
        }
    }

    fn feat_slain(&mut self, enemy: &Enemy) {
        self.feat_add(feat::KILLS, 1.0);

        match enemy.species {
            Species::DemonBoss | Species::ThunderBoss | Species::WizrobBoss if self.unscarred() => {
                self.feat_done(feat::UNSCARRED);
            }
            Species::SlimeKing => self.feat_done(feat::SLIME_KING),
            Species::SkeletonKing => self.feat_done(feat::SKELETON_KING),
            Species::DarkBeet => self.feat_done(feat::DARK_BEET),
            Species::ToxicGuardian => self.feat_done(feat::GUARDIAN),
            _ => {}
        }

        let last = !self
            .arena
            .scene
            .enemies
            .iter()
            .any(|other| other.drops_chest);

        if enemy.drops_chest && last && self.outdoors(enemy.position) {
            self.spawn(CHEST, enemy.position, 0);
            self.sound(Sfx::Secret);
            self.feat_done(feat::CHALLENGE);
        }
    }

    /// A boss takes the others in its room with it.
    fn disband(&mut self, boss: &Enemy) {
        let Some(zone) = boss.zone else {
            return;
        };
        let arena = &mut self.arena;

        arena.scene.enemies.retain(|enemy| {
            let inside = zone.contains(enemy.position);

            if inside {
                arena.slain.extend(enemy.instance);
            }

            !inside
        });
    }

    fn overlord_chests(&mut self, at: Vec2) {
        let size = self.map.overworld_size();
        let at = at.clamp(Vec2::splat(OVERLORD_EDGE), size - OVERLORD_EDGE);

        for offset in OVERLORD_CHESTS {
            self.spawn_marked(CHEST_SMALL, at + offset, SKULL_SPRITE);
        }
    }

    /// A stack as the amulet, lighthouses and luck make it.
    fn yields(&mut self, count: u32, at: Vec2, lit: bool) -> u32 {
        let multiplier = if lit {
            self.drop_multiplier(at)
        } else {
            self.unlit_multiplier()
        };

        loot::drop_count(count, multiplier)
    }

    fn scatter_loot(&mut self, enemy: &Enemy, blow: Blow) {
        let at = enemy.position;
        let burning = enemy.burning > 0;
        let mut stacks: Vec<(&str, u32)> = Vec::new();

        for roll in enemy.species.loot(enemy.big, burning) {
            let count = self.rng.range(roll.count.0, roll.count.1);
            let count = self.yields(count, at, roll.lit);

            stacks.push((roll.item, count));
        }

        self.special_loot(enemy, &mut stacks);

        if enemy.species != Species::Spikes {
            let golden = blow.by.is_some_and(|id| self.has_gear(id, GOLDEN_SWORD));
            let hunting = self.character.has(skill::HUNTING);
            let mut coins = 0;

            for earned in [golden || hunting, golden && hunting] {
                if earned {
                    coins += self.rng.range(COINS.0, COINS.1);
                }
            }

            if coins > 0 {
                let coins = self.yields(coins, at, true);

                stacks.push((COIN, coins));
            }
        }

        if blow.by.is_some_and(|id| self.has_gear(id, NUCLEAR_SWORD))
            && self.rng.percent(NUCLEAR_PERCENT)
            && let Some(item) = self.rng.pick(&SLUDGE_ITEMS)
        {
            stacks.push((registry::key(item), 1));
        }

        for (number, (item, count)) in stacks.into_iter().enumerate() {
            let offset = if number == 0 {
                Vec2::ZERO
            } else {
                vec2(
                    self.rng.range(0, 2 * SCATTER) as f32,
                    self.rng.range(0, 2 * SCATTER) as f32,
                ) - Vec2::splat(SCATTER as f32)
            };

            if count > 0 {
                self.lay(item.to_owned(), count, at + offset, false);
            }
        }
    }

    /// The rolls that depend on more than the kind of enemy.
    fn special_loot(&mut self, enemy: &Enemy, stacks: &mut Vec<(&'static str, u32)>) {
        let at = enemy.position;

        match enemy.species {
            Species::Demon => {
                let keen = self.worn(crate::PICKAXE).is_some_and(|worn| {
                    crate::gear::tier(worn) >= crate::gear::tier(registry::key(HORN_PICKAXE))
                });

                if keen && let Some(horns) = stacks.first_mut() {
                    horns.1 += 1;
                }
            }
            Species::Watcher => {
                // Iron in the dungeons, steel outdoors.
                let item = if enemy.instance.is_some() { 24 } else { 28 };
                let count = self.rng.range(1, 3);
                let count = self.yields(count, at, false);

                stacks.push((registry::key(item), count));
            }
            Species::DemonBoss => {
                let mut count = self.rng.range(5, 10);

                if self.character.has(skill::BOSS_LOOT) {
                    count = count * 3 / 2;
                }

                let count = self.yields(count, at, true);

                for item in ["Forager.demonhorn", "Forager.meat", "Forager.ruby"] {
                    stacks.push((item, count));
                }
            }
            Species::ThunderBoss => self.pile(THUNDER_PILE, &THUNDER_PICKS, stacks),
            Species::WizrobBoss => self.pile(WIZROB_PILE, &WIZROB_PICKS, stacks),
            Species::SlimeKing => {
                let count = self.overlord_count((3, 4), at);

                stacks.push(("Forager.jelly", count * 5));
                Self::gems(count, 1, stacks);
            }
            Species::SkeletonKing => {
                let count = self.overlord_count((1, 2), at);

                stacks.push(("Forager.greatskull", count * 3));
                Self::gems(count, 3, stacks);
            }
            Species::DarkBeet => {
                let count = self.overlord_count((4, 6), at);

                stacks.push((registry::key(STAR_FRAGMENT), count * 2));
                Self::gems(count, 5, stacks);
            }
            Species::ToxicGuardian => {
                let count = self.overlord_count((4, 6), at);
                let sludge = self.rng.range(3, 6) + 20;

                stacks.push((registry::key(TOXIC_SLUDGE), sludge));
                Self::gems(count, 0, stacks);
            }
            _ => {}
        }
    }

    fn overlord_count(&mut self, (low, high): (u32, u32), at: Vec2) -> u32 {
        let count = self.rng.range(low, high);

        self.yields(count, at, true)
    }

    fn gems(count: u32, legendary: u32, stacks: &mut Vec<(&'static str, u32)>) {
        for gem in GEMS {
            stacks.push((registry::key(gem), count));
        }

        if legendary > 0 {
            stacks.push((registry::key(LEGENDARY_GEM), legendary));
        }
    }

    /// Items one by one, each picked from a list.
    fn pile(&mut self, size: u32, picks: &[u16], stacks: &mut Vec<(&'static str, u32)>) {
        let mut multiplier = self.unlit_multiplier();

        if self.character.has(skill::BOSS_LOOT) {
            multiplier *= 1.5;
        }

        for _ in 0..loot::drop_count(size, multiplier) {
            if let Some(item) = self.rng.pick(picks) {
                stacks.push((registry::key(item), 1));
            }
        }
    }

    fn reward_killer(&mut self, blow: Blow) {
        if self.character.has(skill::BLOODLUST) {
            let max = self.vitals.max_energy;
            let vitals = &mut self.vitals;

            if vitals.energy < max {
                let from = if vitals.energy_gain > 0.0 {
                    vitals.energy_gain
                } else {
                    vitals.energy
                };

                vitals.energy_gain = (from + max * KILL_ENERGY).min(max);
            }
        }

        if let Some(id) = blow.by
            && self.worn(VAMPIRE_WINGS).is_some()
            && self.rng.percent(VAMPIRE_PERCENT)
        {
            self.heal(id, 1);
            self.sound(Sfx::Heal);
        }
    }

    fn sound_death(&mut self, species: Species) {
        let sfx = match species {
            Species::Slime => Sfx::SlimeDown,
            Species::SlimeKing => Sfx::KingSlimeDown,
            Species::Boar => Sfx::BoarDown,
            Species::UndeadBoar => Sfx::UndeadDown,
            Species::Skeleton => Sfx::SkeletonDown,
            Species::Archer => Sfx::ArcherDown,
            Species::FloatingSkull => Sfx::SkullDown,
            Species::Demon | Species::DemonBoss => Sfx::DemonDown,
            Species::Wizrob | Species::WizrobBoss => Sfx::WizrobDown,
            Species::ThunderSpirit
            | Species::ThunderBoss
            | Species::Watcher
            | Species::ElectricSpikes => Sfx::RockShatter,
            Species::SkeletonKing => Sfx::BoneKingDown,
            Species::DarkBeet | Species::ToxicGuardian => Sfx::BeetDown,
            Species::ToxicCrystal => Sfx::RockDown,
            Species::Spikes => return,
        };

        self.sound(sfx);
    }
}
