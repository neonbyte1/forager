//! Enemies that turn up outdoors. Which, where, how likely and how many are those of
//! Forager 4.1.9; how often it is tried is read from its code but not certain. It
//! has no night here, so nothing that only comes out then appears.

use glam::{IVec2, Vec2};

use super::{Enemy, Species};
use crate::map::{Biome, LAND_TILES, MAP_TILES, TILE};
use crate::{World, vec2};

/// Ticks between two tries.
const WAIT_TICKS: (u32, u32) = (5 * 60, 15 * 60);
/// Places tried before giving up for this time.
const TRIES: usize = 32;
/// Nothing turns up closer to a player.
const CLEARANCE: f32 = 48.0;
/// In tenths, the weight of everything that grows against one enemy in the draw.
const GROWTH_WEIGHT: u32 = 46;
const ENEMY_WEIGHT: u32 = 10;
/// Far above what the game gets to; keeps messages small.
const MOST_ENEMIES: usize = 256;

struct Breed {
    species: Species,
    biome: Biome,
    percent: u32,
    lands: u32,
}

const fn breed(species: Species, biome: Biome, percent: u32, lands: u32) -> Breed {
    Breed {
        species,
        biome,
        percent,
        lands,
    }
}

const BREEDS: [Breed; 5] = [
    breed(Species::Slime, Biome::Grass, 40, 2),
    breed(Species::Boar, Biome::Grass, 25, 4),
    breed(Species::Demon, Biome::Volcano, 50, 1),
    breed(Species::Watcher, Biome::Desert, 15, 6),
    breed(Species::Wizrob, Biome::Snow, 20, 6),
];

impl World {
    /// A fresh enemy, numbered like any other new thing and as large as the game's
    /// data says.
    pub(super) fn enemy_at(&mut self, species: Species, position: Vec2) -> Enemy {
        let mut enemy = Enemy::new(species, self.next_object, position);

        self.next_object += 1;

        if let Some(prototype) = self.prototypes.get(species.object_name()) {
            enemy.extent = prototype.extent;
        }

        enemy
    }

    /// Lets an enemy turn up now and then.
    pub(super) fn populate(&mut self) {
        if self.map.tiles().is_empty() {
            return;
        }

        if self.arena.wild_wait > 0 {
            self.arena.wild_wait -= 1;

            return;
        }

        self.arena.wild_wait = self.rng.range(WAIT_TICKS.0, WAIT_TICKS.1);

        if self.arena.scene.enemies.len() >= MOST_ENEMIES {
            return;
        }

        for _ in 0..TRIES {
            let tile = IVec2::new(
                self.rng.range(0, MAP_TILES as u32 - 1) as i32,
                self.rng.range(0, MAP_TILES as u32 - 1) as i32,
            );
            let position = (tile.as_vec2() + vec2(0.5, 0.5)) * TILE;

            if !self.free(tile)
                || self
                    .players
                    .values()
                    .any(|player| player.position.distance(position) < CLEARANCE)
            {
                continue;
            }

            let land = tile.as_uvec2() / LAND_TILES as u32;
            let biome = Biome::of_land(land.x as usize, land.y as usize);

            if let Some(species) = self.draw_breed(biome) {
                let enemy = self.enemy_at(species, position);

                self.arena.scene.enemies.push(enemy);
            }

            return;
        }
    }

    /// Which enemy comes up among what could grow in a biome, if one does.
    fn draw_breed(&mut self, biome: Biome) -> Option<Species> {
        let lands = self.character.lands;
        let mut eligible = Vec::new();

        for breed in &BREEDS {
            if breed.biome != biome || lands < breed.lands {
                continue;
            }

            // Demons alone are capped, at one and a half for each land.
            let crowded = breed.species == Species::Demon
                && self
                    .arena
                    .scene
                    .enemies
                    .iter()
                    .filter(|enemy| enemy.species == Species::Demon && enemy.instance.is_none())
                    .count()
                    >= (lands * 3).div_ceil(2) as usize;

            if !crowded && self.rng.percent(breed.percent) {
                eligible.push(breed.species);
            }
        }

        let enemies = eligible.len() as u32 * ENEMY_WEIGHT;
        let roll = self.rng.range(0, enemies + GROWTH_WEIGHT - 1);

        eligible.get((roll / ENEMY_WEIGHT) as usize).copied()
    }
}
