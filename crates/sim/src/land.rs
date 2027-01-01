//! Lands: what they cost, what they are laid out as and how their ground is drawn.
//! Rules are those of Forager 4.1.9; the layouts come from the game's `data.txt`.

use crate::story::feat;
use glam::{IVec2, Vec2};

use crate::Sfx;
use crate::gather::Change;
use crate::map::{Biome, LAND_TILES, LANDS, MAP_TILES, TILE, Tile};
use crate::progress::Progress;
use crate::stats::skill;
use crate::vitals::buff;
use crate::{Area, PlayerId, World, vec2};

/// Blocks `data.txt` holds: the starting land, ten for each biome and, last, the
/// single island.
const LAND_WORTH: f64 = 2.05;
const BLOCKS: usize = 54;
const BLOCK_END: &str = "#";
const STARTING_BLOCK: usize = 0;
/// The grass layout every game gets early.
const FIXED_BLOCK: u8 = 1;
const SINGLE_BLOCK: usize = 53;
/// The column and row of the land a game starts on.
const START: (usize, usize) = (3, 3);
/// Base price of each land, by row, then column.
#[rustfmt::skip]
const PRICES: [[u16; LANDS]; LANDS] = [
    [342, 204, 138,  96, 134, 186, 273],
    [153,  74,  42,  24,  38,  60,  90],
    [ 95,  39,  32,   6,  27,  30,  57],
    [ 56,  16,   5,   0,   3,  14,  27],
    [ 96,  41,  35,   8,  28,  32,  59],
    [171,  90,  57,  38,  56,  80, 123],
    [483, 327, 245, 188, 243, 315, 423],
];
const PRICE_SCALE: f64 = 10.0;
/// Percent a hard game adds, and what the merchant buff and colonization take off.
const HARD_MARKUP: f64 = 25.0;
const MERCHANT_DISCOUNT: f64 = 50.0;
const COLONY_DISCOUNT: f64 = 30.0;
/// Percent of the `-` places that are ground.
const COAST_PERCENT: u32 = 60;
/// Percent of the `*` places that something stands on, more on the second land.
const SCATTER_PERCENT: u32 = 15;
const SECOND_LAND_BONUS: u32 = 10;
/// Percent of the new ground that is decorated, and the pictures drawn among.
const DETAIL_PERCENT: u32 = 12;
const DETAILS: u32 = 24;
/// The mark of ground that is still to be shaped.
const UNSHAPED: u8 = 43;
const SKELETON: &str = "objSkeleton";
const FAIRY: &str = "objFairy";
const RUNE_HINT: &str = "objRunicHint";
const SIGNPOST: &str = "objSignpost";
const DIG_SPOT_MARK: char = 'd';
/// The message of the one signpost whose words are not translated.
const SCRIBBLE: &str = "¨_-¨--_-¨-_";

/// The layouts of `data.txt` and the two translated signpost messages.
#[derive(Clone, Debug, Default)]
pub struct Layouts {
    blocks: Vec<Vec<String>>,
    messages: [String; 2],
}

impl Layouts {
    /// Reads `data.txt`. `None` if a block is missing. `messages` are the
    /// localized `signpost0` and `signpost1`, with `*` for a new line.
    pub fn parse(text: &str, messages: [&str; 2]) -> Option<Self> {
        let mut blocks = vec![Vec::new()];

        for line in text.lines().map(str::trim_end) {
            if line == BLOCK_END {
                blocks.push(Vec::new());
            } else if !line.is_empty()
                && let Some(block) = blocks.last_mut()
            {
                block.push(line.to_owned());
            }
        }

        (blocks.len() >= BLOCKS && blocks[..BLOCKS].iter().all(|block| !block.is_empty())).then(
            || Self {
                blocks,
                messages: messages.map(|message| message.replace('*', "\n")),
            },
        )
    }
}

/// A land that can be bought.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LandOffer {
    pub column: usize,
    pub row: usize,
    pub biome: Biome,
    pub price: u32,
    pub affordable: bool,
}

/// What a character of a layout stands for.
#[derive(Clone, Copy)]
struct Placed {
    object: &'static str,
    /// Tiles along its side.
    size: i32,
}

const fn placed(object: &'static str, size: i32) -> Option<Placed> {
    Some(Placed { object, size })
}

fn legend(mark: char, biome: Biome) -> Option<Placed> {
    match mark {
        '?' => placed("objTreasureChest", 2),
        '!' => placed("objTreasureChestSmall", 1),
        '|' => placed("objWizardTower", 4),
        '0' => placed("objSkullBrazier", 1),
        '1' => placed("objPushDownPillar", 1),
        '2' => placed("objEyeStatue", 2),
        '3' => placed("objObelisk", 2),
        '4' => placed("objFrozenChest", 2),
        '5' => placed("objSleepingStatue", 2),
        '6' => placed("objDruidTree", 6),
        '7' => placed("objWatcher", 1),
        '8' => placed("objReceptorBig", 2),
        '9' => placed("objBonePile", 2),
        '/' => placed("objGemSocketPillar", 1),
        '\'' | 'a' | 's' => placed(SIGNPOST, 1),
        'A' => placed("objGiantBeet", 2),
        'B' => placed("objBloodAltar", 2),
        'b' => placed("objBell", 2),
        'C' => placed("objFairyPond", 4),
        'c' => placed("objGiantBeetSmaller", 2),
        'D' => match biome {
            Biome::Desert => placed("objAncientTombEntrance", 4),
            Biome::Graveyard => placed("objSkullMazeEntrance", 4),
            Biome::Snow => placed("objCrystalCaveEntrance", 4),
            Biome::Volcano => placed("objFireTempleEntrance", 4),
            Biome::Grass => None,
        },
        'd' => placed("objDigSpot", 1),
        'E' | 'e' => placed(SKELETON, 1),
        'F' => placed("objFoxmage", 1),
        'f' => placed("objFlower", 1),
        'G' => placed("objGoblin", 1),
        'g' => placed("objGhost", 1),
        'H' => placed("objHopFrog", 1),
        'h' => placed("objRunicPillar", 1),
        'I' => placed("objFactory", 4),
        'i' => placed("objShrine", 2),
        'J' => placed("objGiantCrystal", 3),
        'j' => placed("objDontSaveHere", 1),
        'K' => placed("objSpaceTower", 6),
        'k' => placed("objOldMan", 1),
        'L' => placed("objMuseum", 4),
        'l' => placed("objPrincess", 1),
        'M' => placed("objMushroom", 1),
        'm' => placed("objMagicDeer", 1),
        'P' => placed("objPictographMonolith", 2),
        'p' => placed("objVolcanoPushDownPillar", 1),
        'R' => placed("objRainbow", 2),
        'r' => placed("objWizrobChallenge", 1),
        'S' => placed("objSpikes", 1),
        _ => None,
    }
}

/// The shape of ground from which of its neighbours are ground too: up, right,
/// down and left, and the corners between two of those.
pub(crate) fn shape(set: impl Fn(i32, i32) -> bool) -> u8 {
    let (up, right, down, left) = (set(0, -1), set(1, 0), set(0, 1), set(-1, 0));
    let (up_right, down_right) = (set(1, -1), set(1, 1));
    let (down_left, up_left) = (set(-1, 1), set(-1, -1));
    // Which of the corners of a shape are filled picks among its variants.
    let pick = |corners: &[bool], shapes: &[u8]| {
        let filled = corners
            .iter()
            .rev()
            .fold(0, |filled, &corner| filled * 2 + usize::from(corner));

        shapes[filled]
    };

    match (up, right, down, left) {
        (false, false, false, false) => 44,
        (false, false, false, true) => 3,
        (false, false, true, false) => 2,
        (false, false, true, true) => pick(&[down_left], &[6, 10]),
        (false, true, false, false) => 1,
        (false, true, false, true) => 46,
        (false, true, true, false) => pick(&[down_right], &[5, 9]),
        (false, true, true, true) => pick(&[down_right, down_left], &[13, 19, 20, 21]),
        (true, false, false, false) => 47,
        (true, false, false, true) => pick(&[up_left], &[7, 11]),
        (true, false, true, false) => 45,
        (true, false, true, true) => pick(&[down_left, up_left], &[14, 22, 23, 24]),
        (true, true, false, false) => pick(&[up_right], &[4, 8]),
        (true, true, false, true) => pick(&[up_right, up_left], &[15, 25, 26, 27]),
        (true, true, true, false) => pick(&[up_right, down_right], &[12, 16, 17, 18]),
        (true, true, true, true) => pick(
            &[up_right, down_right, down_left, up_left],
            &[
                28, 29, 30, 33, 31, 37, 34, 39, 32, 36, 38, 40, 35, 41, 42, 43,
            ],
        ),
    }
}

/// The biome of the land a tile is in.
fn biome_of_tile(at: IVec2) -> Biome {
    let land = at.as_uvec2() / LAND_TILES as u32;

    Biome::of_land(land.x as usize, land.y as usize)
}

fn within_map(at: IVec2) -> bool {
    at.cmpge(IVec2::ZERO).all() && at.cmplt(IVec2::splat(MAP_TILES as i32)).all()
}

fn centre_of(at: IVec2) -> Vec2 {
    (at.as_vec2() + 0.5) * TILE
}

impl World {
    pub fn set_layouts(&mut self, layouts: Layouts) {
        self.layouts = layouts;
    }

    /// What a land costs now, whoever owns it.
    pub fn land_price(&self, column: usize, row: usize) -> u32 {
        let multiplier = match Biome::of_land(column, row) {
            Biome::Grass => 1.0,
            Biome::Desert => 4.0,
            Biome::Graveyard => 6.0,
            Biome::Snow => 10.0,
            Biome::Volcano => 12.0,
        };
        let mut price = f64::from(PRICES[row][column]) * multiplier;

        if self.character.is_hard() {
            price += price * HARD_MARKUP / 100.0;
        }

        if self.has_buff(buff::COLONIST) {
            price -= price * MERCHANT_DISCOUNT / 100.0;
        }

        if self.character.has(skill::COLONIZATION) {
            price -= price * COLONY_DISCOUNT / 100.0;
        }

        (price * PRICE_SCALE).ceil() as u32
    }

    /// The lands that can be bought: those beside an owned one. None in a single
    /// island game.
    pub fn land_offers(&self) -> Vec<LandOffer> {
        if self.character.is_single_island() || self.in_void() {
            return Vec::new();
        }

        (0..LANDS)
            .flat_map(|column| (0..LANDS).map(move |row| (column, row)))
            .filter(|&(column, row)| {
                !self.progress.owns_land(column, row) && self.borders_owned(column, row)
            })
            .map(|(column, row)| {
                let price = self.land_price(column, row);

                LandOffer {
                    column,
                    row,
                    biome: Biome::of_land(column, row),
                    price,
                    affordable: self.inventory.coins >= f64::from(price),
                }
            })
            .collect()
    }

    fn borders_owned(&self, column: usize, row: usize) -> bool {
        let owns = |column: Option<usize>, row: Option<usize>| {
            column
                .zip(row)
                .is_some_and(|(column, row)| self.progress.owns_land(column, row))
        };

        owns(column.checked_sub(1), Some(row))
            || owns(column.checked_add(1), Some(row))
            || owns(Some(column), row.checked_sub(1))
            || owns(Some(column), row.checked_add(1))
    }

    /// Buys a land beside an owned one and lays it out. Nobody may stand on it.
    pub fn buy_land(&mut self, id: PlayerId, column: usize, row: usize) -> bool {
        if !self.players.contains_key(&id)
            || self.map.tiles().is_empty()
            || self.layouts.blocks.is_empty()
        {
            return false;
        }

        let Some(offer) = self
            .land_offers()
            .into_iter()
            .find(|offer| offer.column == column && offer.row == row && offer.affordable)
        else {
            return false;
        };
        let side = LAND_TILES as f32 * TILE;
        let corner = vec2(column as f32, row as f32) * side;
        let land = Area {
            min: corner,
            max: corner + side,
        };

        if self
            .players
            .values()
            .any(|player| land.overlaps(self.body.at(player.position)))
        {
            return false;
        }

        self.inventory.coins -= f64::from(offer.price);
        self.report_inventory();
        self.sound(Sfx::BuyLand);
        self.unheard(|world| world.spawn_land(column, row, offer.biome));
        self.feat_set(
            feat::EXPLORER,
            f64::from(self.progress.lands.count_ones()) * LAND_WORTH,
        );
        self.feat_waterproof();
        self.request_save();

        true
    }

    /// Lays out the first land of a new game. `false` without the layouts.
    pub fn start_game(&mut self) -> bool {
        if self.layouts.blocks.is_empty() {
            return false;
        }

        let (column, row) = START;

        self.unheard(|world| world.spawn_land(column, row, Biome::of_land(column, row)));

        true
    }

    /// Which layout the next land of a biome takes.
    fn draw_block(&mut self, biome: Biome) -> usize {
        if self.character.is_single_island() {
            return SINGLE_BLOCK;
        }

        let lands = self.progress.lands.count_ones();
        let pool = match biome {
            Biome::Grass => 0,
            Biome::Desert => 1,
            Biome::Graveyard => 2,
            Biome::Snow => 3,
            Biome::Volcano => 4,
        };
        let pool: &mut Vec<u8> = &mut self.progress.pool[pool];

        if lands > 2
            && biome == Biome::Grass
            && let Some(place) = pool.iter().position(|&block| block == FIXED_BLOCK)
        {
            return usize::from(pool.remove(place));
        }

        if lands <= 1 || pool.is_empty() {
            return STARTING_BLOCK;
        }

        let mut place = self.rng.range(0, pool.len() as u32 - 1) as usize;

        // The fixed layout is kept for the third land.
        if biome == Biome::Grass && pool[place] == FIXED_BLOCK {
            let Some(other) = (pool.len() > 1).then(|| (place + 1) % pool.len()) else {
                return STARTING_BLOCK;
            };

            place = other;
        }

        usize::from(pool.remove(place))
    }

    /// Lays out a land and marks it owned.
    fn spawn_land(&mut self, column: usize, row: usize, biome: Biome) {
        self.progress.lands |= Progress::land_bit(column, row);
        self.character.lands = self.progress.lands.count_ones();

        let block = self.draw_block(biome);
        let Some(lines) = self.layouts.blocks.get(block).cloned() else {
            return;
        };
        let origin = IVec2::new(column as i32, row as i32) * LAND_TILES as i32;
        let before = self.map.tiles().to_vec();

        for (down, line) in (0..).zip(&lines) {
            for (across, mark) in (0..).zip(line.chars()) {
                self.lay_mark(origin, origin + IVec2::new(across, down), mark, biome);
            }
        }

        self.shape_ground(Some(origin));
        self.report_tiles(&before);
        self.report_progress();
    }

    fn lay_mark(&mut self, origin: IVec2, at: IVec2, mark: char, biome: Biome) {
        let mut name = None;
        let bare = match mark {
            'w' => return,
            '.' => true,
            '-' => {
                if !self.rng.percent(COAST_PERCENT) {
                    return;
                }

                true
            }
            '*' => {
                let bonus = if self.progress.lands.count_ones() == 1 {
                    SECOND_LAND_BONUS
                } else {
                    0
                };

                if self.rng.percent(SCATTER_PERCENT + bonus) {
                    name = self.draw_spawn(biome);
                }

                name.is_none()
            }
            _ => false,
        };

        if bare {
            self.clear_cell(at, &["objDruidTree", "objFireTempleEntrance", "objMuseum"]);
            self.add_ground(at);

            return;
        }

        let found = match name {
            Some(object) => Some(Placed { object, size: 1 }),
            None => legend(mark, biome),
        };
        let Some(found) = found else {
            return;
        };

        self.clear_cell(at, &["objDruidTree", "objFireTempleEntrance"]);
        self.place_mark(origin, at, mark, found);
    }

    /// Puts down the ground and what a character of a layout stands for.
    fn place_mark(&mut self, origin: IVec2, at: IVec2, mark: char, found: Placed) {
        let centre = centre_of(at);
        let corner = origin.as_vec2() * TILE;

        match found.object {
            "objRainbow" => {}
            "objDruidTree" => self.add_ground(at),
            "objSpaceTower" => {
                for across in -3..=3 {
                    for down in -3..=3 {
                        self.add_ground(at + IVec2::new(across, down));
                    }
                }
            }
            _ => {
                for across in 0..found.size {
                    for down in 0..found.size {
                        self.add_ground(at + IVec2::new(across, down));
                    }
                }
            }
        }

        let off = Vec2::splat(match found.size {
            2 => 8.0,
            4 => -4.0,
            _ => 0.0,
        });

        match found.object {
            "objWizardTower" => {
                self.add_ground(at - IVec2::X);
                self.add_ground(at + IVec2::new(-1, 1));
                self.create("objWizard", centre + Vec2::splat(32.0));
            }
            "objDruidTree" => {
                self.create("objDruid", centre + vec2(0.0, 72.0));
            }
            "objFairyPond" => {
                self.create("objFairyQueen", centre - Vec2::splat(4.0));

                for offset in [
                    vec2(32.0, 0.0),
                    vec2(0.0, 32.0),
                    vec2(-48.0, -48.0),
                    vec2(48.0, 48.0),
                ] {
                    self.create(FAIRY, centre + offset);
                }
            }
            _ => {}
        }

        let mut position = centre + off;

        match found.object {
            SIGNPOST => position.x += 8.0,
            "objDontSaveHere" => position += Vec2::splat(8.0),
            _ => {}
        }

        if found.object == "objStarfallSpawner" {
            self.call_down_star(position);

            return;
        }

        let Some(id) = self.create(found.object, position) else {
            return;
        };

        match mark {
            '\'' => self.write_sign(id, self.layouts.messages[0].clone()),
            's' => self.write_sign(id, self.layouts.messages[1].clone()),
            'a' => self.write_sign(id, SCRIBBLE.to_owned()),
            DIG_SPOT_MARK => {
                if let Some(spot) = self.map.object_by_id(id) {
                    spot.hidden = true;
                }
            }
            'e' | 'E' => self.harden_skeleton(id, mark == 'E'),
            '8' => {
                self.create(RUNE_HINT, position + Vec2::splat(48.0));
            }
            'F' => {
                self.create(RUNE_HINT, position + vec2(-32.0, 48.0));
            }
            'G' => {
                self.create(RUNE_HINT, position + vec2(48.0, 32.0));
            }
            'h' => {
                self.create(RUNE_HINT, corner + Vec2::splat(96.0));
            }
            'I' => {
                self.create("objEngineer", corner + Vec2::splat(116.0));
            }
            'i' => {
                self.create("objGrumpy", corner + Vec2::splat(116.0));
            }
            'J' => {
                self.create("objMiner", corner + vec2(132.0, 100.0));
            }
            'm' => {
                self.create(FAIRY, position + vec2(32.0, 0.0));
                self.create(FAIRY, position + vec2(0.0, 32.0));
            }
            _ => {}
        }
    }

    /// Destroys what is solid on a tile, but what is `kept`, and its bridge.
    fn clear_cell(&mut self, at: IVec2, kept: &[&str]) {
        let centre = centre_of(at);
        let solid = self
            .map
            .objects()
            .iter()
            .find(|object| object.solid && object.shape().contains(centre))
            .filter(|object| !kept.contains(&object.name.as_str()))
            .map(|object| object.id);

        if let Some(id) = solid {
            self.destroy(id);
        }

        if self.map.bridged(at) {
            self.break_bridge(at);
        }
    }

    fn add_ground(&mut self, at: IVec2) {
        if within_map(at) {
            self.map.set_tile(
                at,
                Tile {
                    ground: UNSHAPED,
                    detail: self.map.tile_at(at).detail,
                },
            );
        }
    }

    /// Redraws the edges of all ground; the new land from `origin` on is also
    /// decorated.
    pub(crate) fn shape_ground(&mut self, decorate: Option<IVec2>) {
        for column in 0..MAP_TILES as i32 {
            for row in 0..MAP_TILES as i32 {
                let at = IVec2::new(column, row);
                let tile = self.map.tile_at(at);

                if tile.ground == 0 || self.map.bridged(at) {
                    continue;
                }

                let biome = biome_of_tile(at);
                let ground = shape(|across, down| {
                    let other = at + IVec2::new(across, down);

                    within_map(other)
                        && biome_of_tile(other) == biome
                        && self.map.tile_at(other).ground != 0
                });
                let mut detail = tile.detail;

                // The first row and column past the land are decorated too.
                if let Some(origin) = decorate
                    && at.cmpge(origin).all()
                    && at.cmple(origin + LAND_TILES as i32).all()
                    && self.rng.percent(DETAIL_PERCENT)
                {
                    detail = self.rng.range(0, DETAILS) as u8;
                }

                self.map.set_tile(at, Tile { ground, detail });
            }
        }
    }

    /// Tells mirrors which tiles differ from `before`.
    pub(crate) fn report_tiles(&mut self, before: &[Tile]) {
        let changed: Vec<(u16, Tile)> = (0..)
            .zip(self.map.tiles().iter().zip(before))
            .filter(|(_, (now, before))| now != before)
            .map(|(index, (&now, _))| (index, now))
            .collect();

        if !changed.is_empty() {
            self.changes.push(Change::Tiles(changed));
        }
    }

    /// Whether the `size` tiles a side from `corner` on hold no solid object, plant
    /// or bridge.
    pub(crate) fn unoccupied(&self, corner: IVec2, size: i32) -> bool {
        (0..size).all(|across| {
            (0..size).all(|down| {
                let at = corner + IVec2::new(across, down);

                within_map(at) && !self.tile_taken(at)
            })
        })
    }
}
