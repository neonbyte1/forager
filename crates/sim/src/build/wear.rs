//! What becomes of structures that stand: blows, the hammer and repair kits,
//! mending and what is left of one that is gone.

use super::*;

const SIGNPOST: &str = "objSignpost";

impl World {
    /// A blow of the repair hammer on the structure pointed at.
    pub(crate) fn hammer(&mut self, player: PlayerId, from: Vec2, aim: Vec2) {
        let centre = from + self.middle;
        let Some(id) = self
            .map
            .objects()
            .iter()
            .find(|object| {
                (object.structure.is_some() || [LOCOMOTIVE, SPIKES].contains(&&*object.name))
                    && pointed(object.area(), centre, aim)
            })
            .map(|object| object.id)
        else {
            return;
        };

        self.tire_of(player, PLACE_ENERGY);
        self.sound(Sfx::Hammer);
        self.mend(id, HAMMER_SHARE);
    }

    /// Gives a structure back a share of its health.
    fn mend(&mut self, id: u32, share: f32) {
        let Some(full) = self.buildings.get(&id).map(|building| building.max_health) else {
            return;
        };

        // Nobody has to be told: mirrors do not go by health.
        if let Some(object) = self.map.object_by_id(id)
            && object.health < full
        {
            object.health = (object.health + full * share).min(full);
        }
    }

    /// Uses up a repair kit, which makes every structure near the player whole.
    pub fn repair(&mut self, id: PlayerId) -> bool {
        let Some(from) = self.players.get(&id).map(|player| player.position) else {
            return false;
        };
        let near: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| {
                object.structure.is_some() && object.area().gap(self.body.at(from)) <= REPAIR_RADIUS
            })
            .map(|object| object.id)
            .collect();

        if !self.use_up(REPAIR_KIT) {
            return false;
        }

        self.report_inventory();
        self.sound(Sfx::RepairKit);

        for structure in near {
            self.mend(structure, 1.0);
        }

        true
    }

    /// One tick of structures and bridges mending.
    pub(crate) fn tend_structures(&mut self) {
        self.bridge_harm.retain(|_, (health, harmed)| {
            if *harmed > 0 {
                *harmed -= 1;
            } else {
                *health += BRIDGE_MEND;
            }

            *health < BRIDGE_HEALTH
        });

        let autorepair = self.character.has(skill::AUTOREPAIR);
        let mut mending = Vec::new();

        for (&id, building) in &mut self.buildings {
            if building.harmed > 0 {
                building.harmed -= 1;
            } else if autorepair {
                mending.push(id);
            }
        }

        for id in mending {
            self.mend(id, AUTOREPAIR_SHARE);
        }
    }

    /// Takes health from a structure; one with none left is gone.
    pub(crate) fn harm_structure(&mut self, id: u32, amount: f32) {
        let Some(object) = self.map.object_by_id(id) else {
            return;
        };

        if let Some(hit) = crate::sound::hit_of(object) {
            self.sounds.push(hit);
        }

        // The signposts the islands came with cannot be hurt.
        if object.name == SIGNPOST
            && self
                .buildings
                .get(&id)
                .is_none_or(|building| !building.placed)
        {
            self.changes.push(Change::Struck(id));

            return;
        }

        // A dummy takes any blow.
        if object.name == DUMMY {
            self.changes.push(Change::Harmed(id, amount));
        } else {
            object.health -= amount;
        }

        if object.health > 0.0 {
            self.changes.push(Change::Struck(id));
            self.harm(id);

            return;
        }

        let object = object.clone();

        // The train comes apart like a rock.
        if object.name == LOCOMOTIVE {
            self.sound(Sfx::RockShatter);
        }

        self.remove_object(id);
        self.salvage(&object);
        self.hurry_spawns();
    }

    /// Notes a blow on a structure, which holds off its mending.
    fn harm(&mut self, id: u32) {
        if let Some(building) = self.buildings.get_mut(&id) {
            building.harmed = LET_ALONE;
        }
    }

    /// Drops what a structure that is gone leaves, and makes the next of its kind
    /// cheaper again.
    fn salvage(&mut self, object: &Object) {
        /// Quarries and shrines stay as dear as they were.
        const KEEPS_SCALING: [u8; 2] = [18, 28];
        const FUEL_CELL: u16 = 314;

        let Some(structure) = object.structure.and_then(registry::structure_number) else {
            return;
        };
        let number = structure.number;
        let at = object.position;
        let building = self.buildings.remove(&object.id).unwrap_or_default();

        if !KEEPS_SCALING.contains(&number) {
            self.rescale(number, |scaling| (scaling / SCALING).max(1.0));
        }

        let mut left: Vec<(String, u32)> = Vec::new();
        let named = |item: u16, count: u32| (registry::key(item).to_owned(), count);

        if structure.flag16 == 0 {
            let cost = if building.paid.is_empty() {
                self.structure_cost(number)
            } else {
                building.paid
            };

            left.extend(cost.into_iter().map(|(item, count)| named(item, count)));
        }

        // What was put down from an item is that item again; signposts the
        // islands came with are not.
        if structure.flag16 != 0
            && structure.object == object.name
            && let Some(item) = registry::items()
                .iter()
                .find(|item| item.structure == Some(number))
        {
            left.push(named(item.number, 1));
        }

        if object.upkeep.fuel_cells > 0 {
            left.push(named(FUEL_CELL, u32::from(object.upkeep.fuel_cells)));
        }

        if object.upkeep.nuclear {
            left.push(named(id::NUCLEAR_MACHINERY, 1));
        }

        if let Some(job) = &object.job
            && job.remaining > 0
            && let Some(item) = registry::item_of(&job.last)
        {
            left.extend(
                self.cost(item)
                    .map(|(part, each)| (part.to_owned(), each.saturating_mul(job.remaining))),
            );
        }

        if object.name == BANK {
            left.push((COIN.to_owned(), object.upkeep.stored));
        }

        left.extend(object.storage.iter().flatten().cloned());
        left.extend(object.riddle.socket.clone().map(|item| (item, 1)));

        for (item, count) in left {
            if count > 0 {
                self.drop_item(item, count, at);
            }
        }

        self.join_fences(at);
    }
}
