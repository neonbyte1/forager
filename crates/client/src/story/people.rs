//! What hangs over people (`parNPC_Draw_0`), how some of them and some buildings
//! fade, and where the boxes of the talk go.

use std::collections::BTreeMap;

use forager_sim::{FAIRY_POND, GHOST_SIGHT, HOP_FROG, Object, World, registry};
use macroquad::prelude::*;

use crate::gui::{Align, Face, Gui, faded};
use crate::hud::wave;
use crate::placement::Lens;
use crate::session::Shown;
use crate::strings::Strings;

const TICKS_PER_SECOND: f32 = 60.0;
const GHOST: &str = "objGhost";
const FAIRY_QUEEN: &str = "objFairyQueen";
const MINER: &str = "objMiner";
const TOWER: &str = "objWizardTower";
const DRUID_TREE: &str = "objDruidTree";
const PICKAXE_SPRITE: &str = "sprPickaxe";
const GLOW_SPRITE: &str = "sprGlow";
const GIVING: &str = "Give";
const COIN: u16 = 111;
const FADED: f32 = 0.5;
/// Where the middle of an object without a sprite's size would be.
const DEFAULT_HEIGHT: f32 = 16.0;

/// What the eyes remember of people between frames.
#[derive(Default)]
pub struct Looks {
    /// By object id.
    fades: BTreeMap<u32, f32>,
    /// Who turned to the left.
    turned: BTreeMap<u32, bool>,
}

fn sprite_of(object: &Object) -> String {
    object
        .sprite
        .clone()
        .unwrap_or_else(|| format!("spr{}", object.name.trim_start_matches("obj")))
}

fn approach(value: f32, to: f32, step: f32) -> f32 {
    if value < to {
        (value + step).min(to)
    } else {
        (value - step).max(to)
    }
}

impl Looks {
    pub fn face(&mut self, world: &World, speaker: u32, players: &[Shown], index: usize) {
        let object = world.map().objects().iter().find(|o| o.id == speaker);
        let player = players.iter().filter(|player| player.local).nth(index);

        if let (Some(object), Some(player)) = (object, player) {
            self.turned
                .insert(speaker, player.position.x < object.position.x);
        }
    }

    pub fn turned(&self, object: u32) -> bool {
        self.turned.get(&object).copied().unwrap_or_default()
    }

    /// The point a box hangs from: the top half of the speaker, or of the player.
    pub fn head_of(
        &self,
        gui: &mut Gui<'_>,
        world: &World,
        speaker: Option<u32>,
        own: Vec2,
    ) -> Vec2 {
        let found = speaker.and_then(|id| world.map().objects().iter().find(|o| o.id == id));

        // A boss speaks too, from the top of its body.
        if found.is_none()
            && let Some(enemy) = world
                .enemies()
                .iter()
                .find(|enemy| Some(enemy.id) == speaker)
        {
            return vec2(enemy.position.x, enemy.area().min.y);
        }

        let (at, sprite) = found.map_or_else(
            || (own, "sprPlayerIdle".to_owned()),
            |object| (object.position, sprite_of(object)),
        );
        let height = gui.measure(&sprite).0.y;
        let height = if height > 0.0 { height } else { DEFAULT_HEIGHT };

        at - vec2(0.0, height * 0.5)
    }

    /// How opaque an object is drawn, 1 for nearly all.
    pub fn alpha(
        &mut self,
        object: &Object,
        world: &World,
        players: &[Shown],
        see_through: bool,
        elapsed: f32,
    ) -> f32 {
        let ticks = elapsed * TICKS_PER_SECOND;
        let at = object.position;
        let within = |left: f32, right: f32, top: f32, bottom: f32| {
            players.iter().filter(|player| player.local).any(|player| {
                let off = player.position - at;

                (left..=right).contains(&off.x) && (top..=bottom).contains(&off.y)
            })
        };
        let (start, target, step) = match object.name.as_str() {
            GHOST => {
                let spoken = world.person(object).is_some_and(|person| person.spoken);
                let near = players
                    .iter()
                    .any(|player| object.area().distance(player.position) <= GHOST_SIGHT);
                let step = if spoken { 0.1 } else { 0.025 };

                (0.0, f32::from(u8::from(spoken || near)), step)
            }
            FAIRY_QUEEN => {
                let night = world.clock().is_night();

                (0.0, f32::from(u8::from(night)), 0.01)
            }
            FAIRY_POND => {
                let hidden = within(-29.0, 27.0, -75.0, -31.0);

                (1.0, if hidden { FADED } else { 1.0 }, 0.08)
            }
            TOWER | DRUID_TREE => {
                let hidden = if object.name == TOWER {
                    within(-42.0, 42.0, -140.0, -40.0)
                } else {
                    within(-97.0, 97.0, -153.0, -8.0)
                };

                (1.0, if hidden || see_through { FADED } else { 1.0 }, 0.08)
            }
            _ if see_through && object.structure.is_some() => return FADED,
            _ => return 1.0,
        };
        let alpha = self.fades.entry(object.id).or_insert(start);

        *alpha = approach(*alpha, target, step * ticks);

        *alpha
    }

    /// The "!", what is wanted and how much of it there is, and the miner's
    /// pickaxe.
    pub fn overlays(
        &self,
        gui: &mut Gui<'_>,
        strings: &Strings,
        world: &World,
        lens: Lens,
        frozen: bool,
    ) {
        let zoom = lens.zoom();
        let bob = wave(0.0, 2.0, 1.5, get_time());

        for object in world.map().objects() {
            if object.name == MINER {
                let side = if self.turned(object.id) { -1.0 } else { 1.0 };
                let turn: f32 = if side < 0.0 { 0.0 } else { 90.0 };

                gui.sprite_ext(
                    PICKAXE_SPRITE,
                    0,
                    lens.on_screen(object.position + vec2(-side * 6.0, -2.0)),
                    Vec2::splat(zoom),
                    // The original turns counterclockwise.
                    -turn.to_radians(),
                    WHITE,
                );
            }

            if World::npc_of(object).is_none() || frozen {
                continue;
            }

            let Some(person) = world.person(object) else {
                continue;
            };
            let alpha = self.fades.get(&object.id).copied().unwrap_or(1.0);
            let asks = person.state.as_deref() == Some(GIVING)
                || object.name == HOP_FROG && person.round == 0;

            if asks {
                gui.text(
                    Face::Plain,
                    "!",
                    lens.on_screen(object.position + vec2(12.0, -10.0 - bob)),
                    zoom,
                    Align::Centre,
                    faded(WHITE, alpha),
                );
            }

            let Some((number, count)) = person.requirement else {
                continue;
            };
            let Some(item) = registry::item_number(number) else {
                continue;
            };
            let held = if number == COIN {
                world.inventory().coins.max(0.0) as u32
            } else {
                world.stock(item.key)
            };

            gui.sprite_ext(
                GLOW_SPRITE,
                0,
                lens.on_screen(object.position - vec2(0.0, 16.0)),
                vec2(0.25, 0.1) * zoom,
                0.0,
                faded(BLACK, 0.35 * alpha),
            );
            gui.item(
                item.key,
                lens.on_screen(object.position + vec2(-12.0, -16.0)),
                zoom,
                faded(WHITE, alpha),
            );
            gui.text(
                Face::Plain,
                &format!("{}/{count}", strings.number(held.into())),
                lens.on_screen(object.position + vec2(10.0, -13.0)),
                0.35 * zoom,
                Align::Centre,
                faded(if held < count { RED } else { GREEN }, alpha),
            );
        }
    }
}
