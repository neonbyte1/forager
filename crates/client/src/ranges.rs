//! The circles of what structures reach (`WorldControl`'s draw of `global.v62`).

use std::collections::BTreeMap;

use forager_sim::{BALLISTA, MINING_ROD, Map, POWER_PLANT, registry};
use macroquad::prelude::*;

use crate::gui::{Gui, faded};
use crate::placement::{Lens, Placement};

const CIRCLE_SPRITE: &str = "sprCircle";
/// The radius of the sprite.
const SPRITE_RADIUS: f32 = 256.0;
const PURPLE: Color = Color::from_rgba(128, 0, 128, 255);
const MOST: f32 = 1.0 / 8.0;
const FADE: f32 = 0.009;
const TICKS_PER_SECOND: f32 = 60.0;
const LIGHTHOUSE: &str = "objLighthouse";
const REACHES: [(&str, f32); 4] = [
    (BALLISTA, 256.0),
    (LIGHTHOUSE, 150.0),
    (MINING_ROD, 96.0),
    (POWER_PLANT, 144.0),
];
/// The key of the ghost's circle, which no object has.
const GHOST: u32 = u32::MAX;

fn reach(object: &str) -> Option<f32> {
    REACHES
        .iter()
        .find_map(|&(name, reach)| (name == object).then_some(reach))
}

/// How far each circle has faded in.
#[derive(Default)]
pub struct Ranges {
    alpha: BTreeMap<u32, f32>,
}

impl Ranges {
    /// `option` is `yes`, `build only` or `no`. Circles show for what is within
    /// their reach of a player of `players`.
    pub fn draw(
        &mut self,
        gui: &mut Gui<'_>,
        (map, players): (&Map, &[Vec2]),
        placing: Option<&Placement>,
        lens: Lens,
        option: &str,
        elapsed: f32,
    ) {
        if option != "yes" && (option != "build only" || placing.is_none()) {
            self.alpha.clear();

            return;
        }

        let step = FADE * elapsed * TICKS_PER_SECOND;
        let ghost = placing.and_then(|placement| {
            let structure = registry::structure_number(placement.structure)?;

            Some((GHOST, placement.centre(), reach(structure.object)?))
        });
        let standing = map
            .objects()
            .iter()
            .filter_map(|object| Some((object.id, object.position, reach(&object.name)?)));

        for (id, at, radius) in standing.chain(ghost) {
            let near = players.iter().any(|player| player.distance(at) <= radius);
            let alpha = self.alpha.entry(id).or_insert(0.0);
            let target = if near { MOST } else { 0.0 };

            *alpha += (target - *alpha).clamp(-step, step);

            if *alpha > 0.0 {
                gui.sprite(
                    CIRCLE_SPRITE,
                    0,
                    lens.on_screen(at),
                    radius / SPRITE_RADIUS * lens.zoom(),
                    faded(PURPLE, *alpha),
                );
            }
        }
    }
}
