//! Things on the ground: how they fall, land and are gathered, and where what is
//! gathered goes. Distances, times and order are those of Forager 4.1.9.

use std::collections::BTreeMap;

use crate::gather::{COIN, Change, Drop};
use crate::registry;
use crate::sound::STAR_FRAGMENT;
use crate::{Area, Command, Object, PlayerId, Sfx, Vec2, World, buff, vec2};

/// Ticks before something dropped can be gathered.
const COLLECT_DELAY: u16 = 60;
/// A drop this close to a player is gathered; over water from a little farther.
const PICKUP_GAP: f32 = 8.0;
const WATER_GAP: f32 = 4.0;
/// Half the side of the square around a drop in which the pointer gathers it.
const HOVER: f32 = 8.0;
/// Drops of one item this close become one once they have landed.
const MERGE_DISTANCE: f32 = 32.0;
/// A smaller stack falls as single items, unless this many already lie about.
const SCATTERED_STACK: u32 = 8;
const MOST_LOOSE: usize = 49;
/// How far from their source drops land, in pixels.
const SCATTER: (u32, u32) = (8, 16);

impl World {
    /// Drops items from `source` as the game does: a few fall one by one around
    /// it, many as one stack.
    pub fn drop_item(&mut self, item: String, count: u32, source: Vec2) {
        self.scatter(&item, count, source, None, false);
    }

    /// As [`World::drop_item`]; a stack too large to scatter lands at `stack_at`.
    pub(crate) fn scatter(
        &mut self,
        item: &str,
        count: u32,
        source: Vec2,
        stack_at: Option<Vec2>,
        collect: bool,
    ) {
        if item == registry::key(STAR_FRAGMENT) {
            self.sound(Sfx::StarDrop);
        }

        if count < SCATTERED_STACK && self.drops.len() <= MOST_LOOSE {
            for _ in 0..count {
                let landing = self.landing(source);

                self.lay(item.to_owned(), 1, landing, collect);
            }

            return;
        }

        let landing = stack_at.unwrap_or_else(|| self.landing(source));

        self.lay(item.to_owned(), count, landing, collect);
    }

    /// A place a little below or beside `source`.
    fn landing(&mut self, source: Vec2) -> Vec2 {
        let mut throw = |degrees: u32| {
            let far = self.rng.range(SCATTER.0, SCATTER.1) as f32;
            let way = (self.rng.range(0, degrees) as f32).to_radians();

            Vec2::from_angle(way) * far
        };
        let (across, down) = (throw(360).x, throw(180).y);

        source + vec2(across, down)
    }

    /// Lays a stack exactly at a position; with `collect` it comes to the players
    /// by itself once it has landed.
    pub fn lay(&mut self, item: String, count: u32, position: Vec2, collect: bool) {
        let id = self.restore(item, count, position, collect);

        self.settling.insert(id, COLLECT_DELAY);
    }

    /// Puts back a drop that has long landed, as one of a save.
    pub fn restore(&mut self, item: String, count: u32, position: Vec2, collect: bool) -> u32 {
        let collect = collect || self.has_buff(buff::HOARDER);
        let drop = Drop {
            id: self.next_drop,
            item,
            count,
            position,
            collect,
        };
        let id = drop.id;

        self.next_drop += 1;
        self.changes.push(Change::Dropped(drop.clone()));
        self.drops.push(drop);

        id
    }

    /// Whether a drop has landed and can be gathered.
    pub(crate) fn settled(&self, id: u32) -> bool {
        !self.settling.contains_key(&id)
    }

    /// How much of an item the players have, in the inventory and in vaults. Coins
    /// are their own count, droids those that were built.
    pub fn stock(&self, item: &str) -> u32 {
        if item == COIN {
            return self.inventory.coins.max(0.0) as u32;
        }

        if item == registry::key(registry::id::DROID) {
            return self.owned_droids();
        }

        let held = |slots: &[Option<(String, u32)>]| {
            slots
                .iter()
                .flatten()
                .filter(|(held, _)| held == item)
                .map(|&(_, count)| count)
                .sum::<u32>()
        };

        self.map
            .objects()
            .iter()
            .map(|object| held(&object.storage))
            .sum::<u32>()
            .saturating_add(held(&self.inventory.slots))
    }

    /// Whether [`World::stow`] would take the item.
    pub(crate) fn has_room(&self, item: &str) -> bool {
        item == COIN
            || item == registry::key(registry::id::DROID)
            || self
                .map
                .objects()
                .iter()
                .any(|object| vault_slot(object, item).is_some())
            || self
                .inventory
                .slots
                .iter()
                .any(|slot| slot.as_ref().is_none_or(|(held, _)| held == item))
    }

    /// Puts items where the game does: into the first vault that holds or is kept
    /// for them, else into the inventory, else into any vault with a slot left.
    /// `false` if there is no room.
    pub(crate) fn stow(&mut self, item: &str, count: u32) -> bool {
        self.feat_gained(item);

        if item == COIN {
            self.inventory.coins += f64::from(count) * self.coin_multiplier();
            self.changes.push(Change::Inventory(self.inventory.clone()));

            return true;
        }

        let claimed = |object: &Object| {
            object
                .storage
                .iter()
                .flatten()
                .any(|(held, _)| held == item)
                || object
                    .locks
                    .iter()
                    .any(|lock| lock.as_deref() == Some(item))
        };
        let claiming = self.map.objects().iter().find(|object| claimed(object));

        if let Some((vault, slot)) =
            claiming.and_then(|object| Some((object.id, vault_slot(object, item)?)))
        {
            self.deposit(vault, slot, item, count);

            return true;
        }

        if self.inventory.add(item, count) {
            self.changes.push(Change::Inventory(self.inventory.clone()));

            return true;
        }

        let spare = self
            .map
            .objects()
            .iter()
            .find_map(|object| Some((object.id, vault_slot(object, item)?)));

        if let Some((vault, slot)) = spare {
            self.deposit(vault, slot, item, count);
        }

        spare.is_some()
    }

    pub(crate) fn deposit(&mut self, vault: u32, slot: usize, item: &str, count: u32) {
        let Some(object) = self.map.object_by_id(vault) else {
            return;
        };
        let Some(place) = object.storage.get_mut(slot) else {
            return;
        };

        match place {
            Some((_, held)) => *held = held.saturating_add(count),
            None => *place = Some((item.to_owned(), count)),
        }

        let change = Change::Storage(vault, object.storage.clone());

        self.changes.push(change);
    }

    /// Moves new drops towards their rest; each takes in those of its item near it
    /// as it lands.
    pub(crate) fn land_drops(&mut self) {
        let mut landed = Vec::new();

        self.settling.retain(|&id, ticks| {
            *ticks = ticks.saturating_sub(1);

            if *ticks == 0 {
                landed.push(id);
            }

            *ticks > 0
        });

        for id in landed {
            let Some(drop) = self.drops.iter().find(|drop| drop.id == id) else {
                continue;
            };
            let (position, mut count) = (drop.position, drop.count);
            let alike: Vec<(u32, u32)> = self
                .drops
                .iter()
                .filter(|other| {
                    other.id != id
                        && other.item == drop.item
                        && other.position.distance(position) <= MERGE_DISTANCE
                })
                .map(|other| (other.id, other.count))
                .collect();

            if alike.is_empty() {
                continue;
            }

            for (other, held) in alike {
                count = count.saturating_add(held);
                self.remove_drop(other);
            }

            if let Some(drop) = self.drops.iter_mut().find(|drop| drop.id == id) {
                drop.count = count;
                self.changes.push(Change::Stacked(id, count));
            }
        }
    }

    pub(crate) fn pick_up(&mut self, commands: &BTreeMap<PlayerId, Command>) {
        let near: Vec<u32> = self
            .drops
            .iter()
            .filter(|drop| self.settled(drop.id))
            .filter(|drop| {
                let space = self.drop_box.at(drop.position);
                let reach = if self.map.walkable(drop.position) {
                    PICKUP_GAP
                } else {
                    PICKUP_GAP + WATER_GAP
                };
                let hover = Area {
                    min: drop.position - Vec2::splat(HOVER),
                    max: drop.position + Vec2::splat(HOVER),
                };

                drop.collect
                    || self.players.iter().any(|(id, player)| {
                        space.gap(self.body.at(player.position)) <= reach
                            || commands
                                .get(id)
                                .and_then(|command| command.pointer)
                                .is_some_and(|pointer| hover.contains(pointer))
                    })
            })
            .map(|drop| drop.id)
            .collect();

        for id in near {
            self.collect(id);
        }
    }

    /// Gathers a drop: gear is put on and droids start up, neither needs room; the
    /// rest stays where there is none.
    pub(crate) fn collect(&mut self, id: u32) {
        let Some(drop) = self.drops.iter().find(|drop| drop.id == id).cloned() else {
            return;
        };

        if drop.item == registry::key(registry::id::DROID) {
            self.sound(Sfx::DroidStarted);

            for _ in 0..drop.count {
                self.build_droid(drop.position);
            }
        } else if self.equip(&drop.item) {
            // The item-get screen brings its own jingle.
        } else if self.stow(&drop.item, drop.count) {
            self.sound_gain(&drop.item);
            self.feat_picked_up(&drop.item);
        } else {
            if !self.has_room(&drop.item) {
                self.bark_full(drop.position);
            }

            return;
        }

        self.remove_drop(id);
    }

    fn remove_drop(&mut self, id: u32) {
        self.drops.retain(|drop| drop.id != id);
        self.settling.remove(&id);
        self.changes.push(Change::Taken(id));
    }
}

/// The slot of a vault that would take an item.
fn vault_slot(object: &Object, item: &str) -> Option<usize> {
    let kept = |slot: usize| object.locks.get(slot).and_then(Option::as_deref);

    object
        .storage
        .iter()
        .enumerate()
        .position(|(slot, held)| {
            kept(slot) == Some(item) || held.as_ref().is_some_and(|(held, _)| held == item)
        })
        .or_else(|| {
            object
                .storage
                .iter()
                .enumerate()
                .position(|(slot, held)| held.is_none() && kept(slot).is_none())
        })
}
