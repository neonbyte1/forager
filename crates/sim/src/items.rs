//! What the menus do with what the players carry. Rules are those of Forager 4.1.9.

use glam::{IVec2, Vec2};

use crate::build::VAULT;
use crate::gather::Change;
use crate::map::TILE;
use crate::registry::{self, ItemType, id};
use crate::{PlayerId, World};

const STORAGE_LINK: u16 = 22;
const FUEL_CELL: u16 = 314;

impl World {
    /// Whether items can be sent to a vault from the inventory.
    pub fn can_send_to_vault(&self) -> bool {
        self.character.has(STORAGE_LINK)
            && self.map.objects().iter().any(|object| object.name == VAULT)
    }

    fn carried(&self, item: &str) -> u32 {
        self.inventory
            .slots
            .iter()
            .flatten()
            .filter(|(held, _)| held == item)
            .map(|&(_, count)| count)
            .sum()
    }

    fn drop_all(&mut self, item: &str) -> u32 {
        let count = self.carried(item);
        let mut needed = count;

        crate::take_from(&mut self.inventory.slots, item, &mut needed);

        count
    }

    /// Throws away everything carried of an item.
    pub fn discard(&mut self, id: PlayerId, item: &str) {
        if self.player(id).is_some() && self.drop_all(item) > 0 {
            self.report_inventory();
        }
    }

    /// Lets an item take a place of the hotbar while carried, or not any more.
    pub fn flag_item(&mut self, item: &str, flagged: bool) {
        if self.toolbar_locked() {
            return;
        }

        let place = self.toolbar.items.iter().position(|held| held == item);

        match (place, flagged) {
            (None, true) if registry::item_of(item).is_some() => {
                self.toolbar.items.push(item.to_owned());
            }
            (Some(place), false) => {
                self.toolbar.items.remove(place);
            }
            _ => return,
        }

        self.changes.push(Change::Flagged(item.to_owned(), flagged));
    }

    /// Exchanges two places of the inventory.
    pub fn swap_slots(&mut self, from: u8, to: u8) {
        let (from, to) = (usize::from(from), usize::from(to));

        if from != to && from.max(to) < self.inventory.slots.len() {
            self.inventory.slots.swap(from, to);
            self.report_inventory();
        }
    }

    /// Orders the inventory by item, highest number first, free places last.
    pub fn sort_inventory(&mut self) {
        self.inventory.slots.sort_by_key(|slot| {
            std::cmp::Reverse(
                slot.as_ref()
                    .map(|(item, _)| registry::item_of(item).map_or(0, |item| item.number)),
            )
        });
        self.report_inventory();
    }

    /// Eats, drinks or reads one of a carried item, if that does anything now.
    pub fn use_item(&mut self, id: PlayerId, item: &str) {
        if self.carried(item) > 0 {
            self.consume(id, item);
        }
    }

    /// Builds the structure a carried item stands for, with its top left tile at
    /// `corner`.
    pub fn put_down(&mut self, id: PlayerId, item: &str, corner: IVec2) -> bool {
        let Some((key, number)) =
            registry::item_of(item).and_then(|item| Some((item.key, item.structure?)))
        else {
            return false;
        };

        if self.player(id).is_none() || self.carried(key) == 0 || !self.can_place(number, corner) {
            return false;
        }

        let Some(structure) = registry::structure_number(number) else {
            return false;
        };
        let at = corner.as_vec2() * TILE + Vec2::splat(f32::from(structure.size) * TILE * 0.5);

        if !self.erect_item(structure, at) {
            return false;
        }

        self.use_up(key);
        self.report_inventory();

        true
    }

    /// Puts fuel cells into a nuclear machine, or takes them out with a negative
    /// count.
    pub fn move_fuel(&mut self, id: PlayerId, station: u32, count: i16) {
        let Some(fuel) = registry::item_number(FUEL_CELL).map(|item| item.key) else {
            return;
        };
        let Some(held) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == station && object.upkeep.nuclear)
            .map(|object| object.upkeep.fuel_cells)
        else {
            return;
        };
        let amount = count.unsigned_abs();
        let allowed = if count > 0 {
            self.stock(fuel) >= u32::from(amount) && held.checked_add(amount).is_some()
        } else {
            held >= amount
        };

        if self.player(id).is_none() || amount == 0 || !allowed {
            return;
        }

        if count > 0 {
            self.take(fuel, u32::from(amount));
            self.maintain(station, |upkeep| upkeep.fuel_cells += amount);
            self.report_inventory();
        } else if self.stow(fuel, u32::from(amount)) {
            self.maintain(station, |upkeep| upkeep.fuel_cells -= amount);
        }
    }

    /// Whether the item in hand of an inventory is one that is used up.
    pub fn is_usable_item(&self, item: &str) -> bool {
        registry::item_of(item).is_some_and(|item| item.kind == ItemType::Consumable)
            && item != registry::key(id::LANDFILL)
    }
}

#[cfg(test)]
mod tests;
