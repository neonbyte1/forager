//! What a death brings: loot, experience and the perks of whoever did it.

use glam::Vec2;

use super::{Blow, Enemy, Weapon, shots};
use crate::gather::COIN;
use crate::stats::skill;
use crate::vitals::buff;
use crate::{World, loot, vec2};

const GOLDEN_SWORD: u8 = 2;
const NUCLEAR_SWORD: u8 = 8;
const VOID_PICKAXE: u8 = 6;
const COINS: (u32, u32) = (1, 3);
const NUCLEAR_PERCENT: u32 = 50;
const NUCLEAR_FINDS: [&str; 2] = ["Forager.uranium", "Forager.toxicsludge"];
const VAMPIRE_WINGS: &str = "Forager.VampireWings";
const VAMPIRE_PERCENT: u32 = 30;
/// Share of all energy a kill gives back with its skill.
const KILL_ENERGY: f32 = 0.1;
const OBELISK_EXPERIENCE: f32 = 1.5;
/// How far apart the stacks of a pile fall.
const SCATTER: u32 = 12;

impl World {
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
        let at = enemy.position;

        self.arena.slain.extend(enemy.instance);

        // What was struck by a player's own tool counts in full.
        let by_tool = matches!(
            blow.weapon,
            Weapon::Pickaxe(_)
                | Weapon::Sword(_)
                | Weapon::Bow(_)
                | Weapon::Rod(_)
                | Weapon::Obliterator
        ) && blow.by.is_some();

        self.scatter_loot(enemy, blow, by_tool);
        self.reward_killer(blow);

        let mut experience = enemy.xp as f32;

        if !by_tool {
            experience = (experience * 0.5).ceil();
        } else if self.has_buff(buff::COMBAT) {
            experience *= OBELISK_EXPERIENCE;
        }

        if experience > 0.0 {
            self.gain_experience(experience);
        }

        let explodes = (by_tool && self.has_buff(buff::ENRAGED))
            || matches!(blow.weapon, Weapon::Pickaxe(tier) if tier >= VOID_PICKAXE);

        if explodes {
            let damage = self.power(1.0);

            // Whoever stands next to what they killed is not caught.
            self.explode(
                at,
                shots::PERK_BLAST_RADIUS,
                damage,
                false,
                Blow {
                    weapon: Weapon::Other,
                    by: blow.by,
                },
            );
        }

        if enemy.species.is_boss() {
            self.disband(enemy);

            if enemy.instance.is_some() {
                self.boss_chest(enemy.position);
            }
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

    fn scatter_loot(&mut self, enemy: &Enemy, blow: Blow, by_tool: bool) {
        let multiplier = self.drop_multiplier(enemy.position);
        let collect = !by_tool && self.character.has(skill::AUTOMATION);
        let mut stacks: Vec<(&str, u32)> = enemy
            .species
            .loot(enemy.big, &mut self.rng)
            .into_iter()
            .map(|(item, count)| (item, loot::drop_count(count, multiplier)))
            .collect();

        let golden = matches!(blow.weapon, Weapon::Sword(tier) if tier >= GOLDEN_SWORD);

        for earned in [golden, self.character.has(skill::HUNTING)] {
            if earned {
                stacks.push((COIN, self.rng.range(COINS.0, COINS.1)));
            }
        }

        if matches!(blow.weapon, Weapon::Sword(tier) if tier >= NUCLEAR_SWORD)
            && self.rng.percent(NUCLEAR_PERCENT)
            && let Some(item) = self.rng.pick(&NUCLEAR_FINDS)
        {
            stacks.push((item, 1));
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

            self.lay(item.to_owned(), count, enemy.position + offset, collect);
        }
    }

    fn reward_killer(&mut self, blow: Blow) {
        if self.character.has(skill::BLOODLUST) {
            let max = self.vitals.max_energy;
            let vitals = &mut self.vitals;

            if vitals.energy < max {
                vitals.energy = (vitals.energy + max * KILL_ENERGY).min(max);
            }
        }

        if let Some(id) = blow.by
            && self.worn(VAMPIRE_WINGS).is_some()
            && self.rng.percent(VAMPIRE_PERCENT)
        {
            self.heal(id, 1);
        }
    }
}
