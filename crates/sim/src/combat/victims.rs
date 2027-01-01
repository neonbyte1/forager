//! What can be hurt besides enemies and players: animals, and the structures
//! skeletons and the slime king tear down. Amounts are those of Forager 4.1.9.

use crate::story::feat;
use glam::Vec2;

use crate::gather::{Change, pointed};
use crate::registry::{self, id};
use crate::{Object, Sfx, World, loot};

/// In the order the game's walkers look for them.
pub(super) const ANIMALS: [&str; 4] = ["objCow", "objChicken", "objSheep", "objMagicDeer"];
const MEAT: &str = "Forager.meat";
const COOKED_MEAT: &str = "Forager.cookedmeat";
/// The item cows and sheep give besides meat, by number.
const HIDE: u16 = 21;
/// How many finds a deer leaves, and what each can be: gems and, twice as likely,
/// coins.
const DEER_LOOT: (u32, u32) = (4, 8);
const DEER_FINDS: [u16; 6] = [
    id::TOPAZ,
    id::RUBY,
    id::EMERALD,
    id::AMETHYST,
    id::COIN,
    id::COIN,
];

pub(super) fn is_animal(object: &Object) -> bool {
    ANIMALS.contains(&object.name.as_str())
}

/// Whether a walker can tear it down.
pub(super) fn is_demolishable(object: &Object) -> bool {
    object.structure.is_some()
}

impl World {
    /// Hurts an animal, which leaves its meat when it dies. One burning leaves it
    /// cooked.
    pub(super) fn hurt_animal(&mut self, id: u32, amount: f32) {
        if self.leniency.animals {
            return;
        }

        let burning = self.arena.burning.contains_key(&id);
        let Some(object) = self.map.object_by_id(id).filter(|object| is_animal(object)) else {
            return;
        };

        object.health -= amount;

        let dead = object.health <= 0.0;

        self.sound(Sfx::EnemyHit);

        if !dead {
            self.changes.push(Change::Struck(id));

            return;
        }

        let Some(object) = self.map.object_by_id(id) else {
            return;
        };
        let (name, at, experience) = (object.name.clone(), object.position, object.xp);

        if name == "objMagicDeer" {
            self.feat_done(feat::GREEDY);
            self.sound(Sfx::DeerDiesSheep);
        }

        self.sound(match name.as_str() {
            "objCow" => Sfx::CowDies,
            "objChicken" => Sfx::ChickenDies,
            "objSheep" => Sfx::SheepDies,
            _ => Sfx::DeerDies,
        });

        self.remove_object(id);
        self.animal_drops(&name, at, burning);
        self.gain_experience(experience as f32);
    }

    /// A pickaxe blow at the animal pointed at. Says whether there was one.
    pub(crate) fn strike_animal(&mut self, centre: Vec2, aim: Vec2, force: f32) -> bool {
        let Some(id) = self
            .map
            .objects()
            .iter()
            .find(|object| is_animal(object) && pointed(object.area(), centre, aim))
            .map(|object| object.id)
        else {
            return false;
        };

        self.hurt_animal(id, force);

        true
    }

    /// Meat and hide, or a deer's riches; cooked if it burned.
    fn animal_drops(&mut self, name: &str, at: Vec2, burning: bool) {
        if name == "objMagicDeer" {
            let amount = self.rng.range(DEER_LOOT.0, DEER_LOOT.1);

            // Lighthouses add nothing to a deer.
            for _ in 0..loot::drop_count(amount, self.unlit_multiplier()) {
                if let Some(item) = self.rng.pick(&DEER_FINDS) {
                    self.drop_item(registry::key(item).to_owned(), 1, at);
                }
            }

            return;
        }

        let lit = self.drop_multiplier(at);
        let meat = if burning { COOKED_MEAT } else { MEAT };
        let portions = if name == "objSheep" {
            self.rng.range(1, 2)
        } else {
            1
        };

        self.drop_item(meat.to_owned(), loot::drop_count(portions, lit), at);

        if name == "objChicken" {
            return;
        }

        let amount = self.rng.range(1, 3);
        let hide = loot::drop_count(amount, self.unlit_multiplier());

        self.drop_item(registry::key(HIDE).to_owned(), hide, at);
    }

    /// Takes health from a structure, which gives back what it was built of once
    /// none is left.
    pub(super) fn hurt_structure(&mut self, id: u32, amount: f32) {
        if self
            .map
            .object_by_id(id)
            .is_none_or(|object| !is_demolishable(object))
        {
            return;
        }

        self.harm_structure(id, amount);
    }
}
