//! The shovel: which tiles it turns over and what turns up. Reach, area and odds are
//! those of Forager 4.1.9.

use crate::story::feat;
use glam::{IVec2, Vec2};

use crate::Sfx;
use crate::gather::{Change, DIG_SPOT, pointed};
use crate::map::{Area, Biome, Dirt, Kind, LAND_TILES, MAP_TILES, TILE, cell};
use crate::registry::{self, id};
use crate::stats::skill;
use crate::vitals::buff;
use crate::{Object, PlayerId, World, loot};

/// What each thing dug up is worth to the feat for digging.
const DIG_WORTH: f64 = 2.0;
/// How far each shovel reaches, by tier.
const REACH: [f32; 5] = [40.0, 80.0, 100.0, 120.0, 140.0];
/// From this tier on dirt is watered.
const WATERING: u8 = 2;
/// From this tier on every dig also gives sand.
const SIFTING: u8 = 3;
/// From this tier on digging turns up ore.
const PROSPECTING: u8 = 4;
/// This tier also turns up rarer things.
const ROBOTIC: u8 = 5;
/// Energy a dig takes.
const SHOVEL_ENERGY: f32 = 0.35;
const SPIKES: &str = "objSpikes";
const ORES: [u16; 2] = [id::IRON_ORE, id::GOLD_ORE];
const RARE: [u16; 13] = [
    id::RUBY,
    id::AMETHYST,
    id::EMERALD,
    id::TOPAZ,
    id::LEATHER,
    id::BONE,
    id::ARROW,
    id::POOP,
    id::PAPER,
    id::PLASTIC,
    id::CRYSTAL,
    id::EGG,
    id::THREAD,
];
/// Percent chance of sand, and what a sifting shovel and the desert each add.
const SAND_PERCENT: u32 = 10;
const SAND_BONUS: u32 = 10;
const COAL_PERCENT: u32 = 15;
const FIND_PERCENT: u32 = 5;

/// Tiles along the side of what a shovel of this tier digs.
pub fn dig_size(tier: u8) -> u8 {
    tier.clamp(1, ROBOTIC)
}

/// How far from the player a shovel of this tier reaches.
pub fn dig_reach(tier: u8) -> f32 {
    REACH[usize::from(dig_size(tier)) - 1]
}

fn biome(position: Vec2) -> Biome {
    let land = (position / (LAND_TILES as f32 * TILE)).as_uvec2();

    Biome::of_land(land.x as usize, land.y as usize)
}

fn centre(at: IVec2) -> Vec2 {
    (at.as_vec2() + 0.5) * TILE
}

impl World {
    /// Whether nothing keeps the tile from being turned over.
    fn diggable(&self, at: IVec2) -> bool {
        let within = |index: i32| (0..MAP_TILES as i32).contains(&index);
        let ground = within(at.x)
            && within(at.y)
            && self
                .map
                .tile(at.x as usize, at.y as usize)
                .is_some_and(|tile| tile.ground != 0);
        let middle = centre(at);

        ground
            && !self.map.floored(at)
            && self.map.dirt_at(at).is_none()
            && !self.map.objects().iter().any(|object| {
                (object.solid || object.kind == Kind::Plant || object.name == SPIKES)
                    && object.shape().contains(middle)
            })
    }

    /// Whether pointing at `aim` means the ground: a bare tile with nothing on it.
    /// A mouse cannot point at a tile somebody stands on.
    fn points_at_ground(&self, centre: Vec2, aim: Vec2, mouse: bool) -> bool {
        let at = cell(aim);
        let corner = at.as_vec2() * TILE;
        let tile = Area {
            min: corner,
            max: corner + Vec2::splat(TILE),
        };
        let occupied = mouse
            && self
                .players
                .values()
                .any(|player| self.body.at(player.position).overlaps(tile));

        let selected = |object: &Object| {
            object.name != DIG_SPOT
                && (object.solid || object.kind != Kind::Other || object.structure.is_some())
                && pointed(object.area(), centre, aim)
        };

        !occupied
            && !self.map.floored(at)
            && !self.map.objects().iter().any(selected)
            && !self
                .enemies()
                .iter()
                .any(|enemy| pointed(enemy.area(), centre, aim))
    }

    /// Digs the square that starts at the pointed tile, whose corner has to be in
    /// reach of `centre`. Dug from indoors, nothing happens.
    pub(crate) fn dig(&mut self, id: PlayerId, centre: Vec2, aim: Vec2, tier: u8, mouse: bool) {
        let corner = cell(aim);

        if !self.outdoors(centre)
            || (corner.as_vec2() * TILE).distance(centre) > dig_reach(tier)
            || !self.points_at_ground(centre, aim, mouse)
        {
            return;
        }

        let size = i32::from(dig_size(tier));
        let mut dug = 0_u16;

        for column in 0..size {
            for row in 0..size {
                let at = corner + IVec2::new(column, row);

                if self.diggable(at) {
                    self.turn_over(at, tier);
                    dug += 1;
                }
            }
        }

        if dug == 0 {
            return;
        }

        self.sound(Sfx::Shovel);
        self.tire_of(id, SHOVEL_ENERGY * f32::from(dug));

        let position = self::centre(corner);

        if tier >= SIFTING {
            self.drop_item(registry::key(id::SAND).to_owned(), 1, position);
            self.feat_add(feat::DIGGING, DIG_WORTH);
        }

        if tier >= PROSPECTING
            && let Some(ore) = self.rng.pick(&ORES)
        {
            self.drop_item(registry::key(ore).to_owned(), 1, position);
            self.feat_add(feat::DIGGING, DIG_WORTH);
        }

        if tier >= ROBOTIC {
            self.unearth(position);
        }
    }

    fn turn_over(&mut self, at: IVec2, tier: u8) {
        let position = centre(at);
        let dirt = Dirt {
            irrigated: tier >= WATERING,
            frame: 0,
        };

        self.map.set_dirt(at, dirt);
        self.changes.push(Change::Dug(at, dirt));

        let sifted = if tier >= SIFTING { SAND_BONUS } else { 0 };
        let desert = if biome(position) == Biome::Desert {
            SAND_BONUS
        } else {
            0
        };
        let mut finds = Vec::new();

        if self.rng.percent(SAND_PERCENT + sifted + desert) {
            finds.push(id::SAND);
        }

        if self.character.has(skill::DIG_COAL) && self.rng.percent(COAL_PERCENT) {
            finds.push(id::COAL);
        }

        if tier >= PROSPECTING && self.rng.percent(FIND_PERCENT) {
            finds.extend(self.rng.pick(&ORES));
        }

        if tier >= ROBOTIC && self.rng.percent(FIND_PERCENT) {
            finds.extend(self.rng.pick(&RARE));
        }

        for item in finds {
            self.drop_item(registry::key(item).to_owned(), 1, position);
            self.feat_add(feat::DIGGING, DIG_WORTH);
        }

        self.open_spots(at);
    }

    /// What a dig spot holds.
    fn unearth(&mut self, position: Vec2) {
        let luck = loot::Luck {
            multiplier: self.drop_multiplier(position),
            lucky: self.has_buff(buff::LUCKY),
        };
        let loot = loot::dig(
            biome(position),
            self.in_void(),
            &self.character,
            luck,
            &mut self.rng,
        );

        self.feat_add(feat::DIGGING, DIG_WORTH);

        for (item, count) in loot {
            let artifact = registry::item_of(item)
                .is_some_and(|item| id::DUG_ARTIFACTS.contains(&item.number));

            if artifact {
                self.feat_done(feat::ARCHAEOLOGY);
            }

            self.drop_item(item.to_owned(), count, position);
        }
    }

    /// Takes the dig spots of a tile out of the world. Those of the puzzle give
    /// nothing.
    fn open_spots(&mut self, at: IVec2) {
        let spots: Vec<(u32, Vec2, bool)> = self
            .map
            .objects()
            .iter()
            .filter(|object| object.name == DIG_SPOT && cell(object.position) == at)
            .map(|object| (object.id, object.position, object.hidden))
            .collect();

        for (id, position, hidden) in spots {
            if !hidden {
                self.unearth(position);
            }

            self.map.remove(id);
            self.changes.push(Change::Removed(id));
            self.sound(Sfx::Secret);

            if hidden {
                self.clear_hidden(position);
            }
        }
    }
}
