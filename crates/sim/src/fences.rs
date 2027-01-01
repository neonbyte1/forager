//! Fences and gates, which join their neighbours of the same material, as in
//! Forager 4.1.9.

use glam::{IVec2, Vec2};

use crate::World;
use crate::map::{Object, cell};
use crate::registry;

pub const FENCE: &str = "objFence";
pub const GATE: &str = "objGate";
/// The picture bits of the connections: east, north, west and south.
const SIDES: [(IVec2, u8); 4] = [
    (IVec2::X, 2),
    (IVec2::NEG_Y, 4),
    (IVec2::NEG_X, 1),
    (IVec2::Y, 8),
];
/// A gate's picture standing up and down, by which way it faces.
const FACING_EAST: u8 = 4;
const FACING_WEST: u8 = 8;
/// What the sprites of each material are named with, by its number.
const MATERIALS: [&str; 12] = [
    "",
    "Stone",
    "Steel",
    "Slime",
    "Royal",
    "Plastic",
    "Iron",
    "Glass",
    "Electronic",
    "Cosmic",
    "Brick",
    "Void",
];

pub(crate) fn is_fence(name: &str) -> bool {
    name == FENCE || name == GATE
}

/// The material of a fence or gate.
fn material(object: &Object) -> Option<u8> {
    registry::structure_number(object.structure?).map(|structure| structure.material)
}

/// The sprite of a fence or gate of this structure.
fn sprite(name: &str, structure: u8) -> Option<String> {
    let material = registry::structure_number(structure)?.material;
    let kind = if name == GATE { "Gate" } else { "Fence" };

    Some(format!(
        "spr{}{kind}",
        MATERIALS.get(usize::from(material))?
    ))
}

impl World {
    /// Gives a fence or gate just put up its sprite and joins it to its
    /// neighbours.
    pub(crate) fn raise_fence(&mut self, id: u32) {
        let Some((name, structure, at)) = self
            .map
            .objects()
            .iter()
            .find(|object| object.id == id && is_fence(&object.name))
            .and_then(|object| Some((object.name.clone(), object.structure?, object.position)))
        else {
            return;
        };

        if let Some(sprite) = sprite(&name, structure) {
            self.dress(id, sprite);
        }

        self.join_fences(at);
    }

    /// Redraws the fences on and around the tile a position is in.
    pub(crate) fn join_fences(&mut self, at: Vec2) {
        let middle = cell(at);
        let around: Vec<u32> = std::iter::once(IVec2::ZERO)
            .chain(SIDES.iter().map(|&(side, _)| side))
            .filter_map(|side| self.fence_on(middle + side).map(|fence| fence.id))
            .collect();

        for id in around {
            self.join_fence(id);
        }
    }

    fn fence_on(&self, at: IVec2) -> Option<&Object> {
        self.map
            .objects()
            .iter()
            .find(|object| is_fence(&object.name) && cell(object.position) == at)
    }

    fn join_fence(&mut self, id: u32) {
        let Some(object) = self.map.objects().iter().find(|object| object.id == id) else {
            return;
        };
        let kind = material(object);
        let here = cell(object.position);
        let gate = object.name == GATE;
        let open = object.frame & 1;
        let face_west = self
            .buildings
            .get(&id)
            .is_some_and(|building| building.face < 0);
        let joined = SIDES
            .iter()
            .filter(|&&(side, _)| {
                self.fence_on(here + side)
                    .is_some_and(|other| material(other) == kind)
            })
            .fold(0, |mask, &(_, bit)| mask | bit);
        let frame = if gate {
            let upright = joined & (4 | 8) != 0;
            let facing = if face_west { FACING_WEST } else { FACING_EAST };

            if upright { facing + open } else { open }
        } else {
            joined
        };

        self.switch(id, frame);
    }

    /// Opens or shuts a gate.
    pub(crate) fn toggle_gate(&mut self, id: u32) -> bool {
        let Some(object) = self
            .map
            .object_by_id(id)
            .filter(|object| object.name == GATE)
        else {
            return false;
        };
        let frame = object.frame ^ 1;

        object.solid = frame & 1 == 0;
        self.switch(id, frame);

        true
    }
}
