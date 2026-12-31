//! Draws a running session and reads its input. The animation speed is our own guess:
//! the original is compiled into `Forager.exe`, not stored in the data file.

use std::collections::BTreeMap;

use anyhow::Result;
use forager_assets::Assets;
use forager_sim::{Command, Drop, Object, TILE};
use macroquad::prelude::*;

use crate::clipboard::Clipboard;
use crate::hud::Icons;
use crate::scenery::Scenery;
use crate::session::{Session, Shown};
use crate::sprite::Animation;

const SCALE: f32 = 4.0;
const FRAMES_PER_SECOND: f32 = 10.0;
const IDLE_SPRITE: &str = "sprPlayerIdle";
const WALK_SPRITE: &str = "sprPlayerWalk";
const GRASS: Color = Color::from_rgba(72, 140, 80, 255);
const SHARED_HELP: &str = "Player 1: WASD + Space    Player 2: arrows + Enter    Esc: menu";
const SINGLE_HELP: &str = "Move: WASD or arrows    Swing: Space or mouse    Esc: menu";
const HELP_POSITION: Vec2 = vec2(12.0, 24.0);
const HELP_FONT_SIZE: f32 = 24.0;
/// How long a struck object trembles, in seconds.
const SHAKE_SECONDS: f64 = 0.15;
/// How fast it trembles, in radians per second.
const SHAKE_SPEED: f64 = 80.0;
/// World pixels to either side.
const SHAKE_DISTANCE: f32 = 1.5;
/// By player number, so that everybody sees the same colours.
const TINTS: [Color; 4] = [WHITE, PINK, SKYBLUE, GOLD];

/// Up, left, down, right.
type Keys = [KeyCode; 4];

const LETTERS: Keys = [KeyCode::W, KeyCode::A, KeyCode::S, KeyCode::D];
const ARROWS: Keys = [KeyCode::Up, KeyCode::Left, KeyCode::Down, KeyCode::Right];

/// Something drawn over the ground. Lower on screen is nearer the camera.
enum Standing<'a> {
    Object(&'a Object),
    Drop(&'a Drop),
    Player(&'a Shown),
}

/// How a game was left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    ToMenu,
    /// The window is being closed.
    Quit,
}

/// Runs until the player leaves, then saves.
pub async fn run(
    assets: &mut Assets,
    clipboard: &mut Clipboard,
    mut session: Session,
) -> Result<Left> {
    let idle = Animation::load(assets, IDLE_SPRITE)?;
    let walk = Animation::load(assets, WALK_SPRITE)?;
    let scenery = Scenery::load(assets, session.world().map())?;
    let mut icons = Icons::default();
    // Which way each local player last walked, which is where keys swing.
    let mut headings = [Vec2::X; 2];
    // Until when each struck object trembles.
    let mut shaking: BTreeMap<u32, f64> = BTreeMap::new();
    let mut view = Rect::default();

    if let Some(code) = session.code() {
        // The terminal shows it too, if this fails.
        clipboard.set(code);
    }

    let left = loop {
        if is_quit_requested() {
            break Left::Quit;
        }

        if is_key_pressed(KeyCode::Escape) {
            break Left::ToMenu;
        }

        if is_key_pressed(KeyCode::C)
            && let Some(code) = session.code()
        {
            clipboard.set(code);
        }

        let shared = session.local_players() > 1;
        let mouse = is_mouse_button_down(MouseButton::Left)
            .then(|| Vec2::from(mouse_position()) / SCALE + view.point());
        let controls: &[(&[Keys], KeyCode)] = if shared {
            &[(&[LETTERS], KeyCode::Space), (&[ARROWS], KeyCode::Enter)]
        } else {
            &[(&[LETTERS, ARROWS], KeyCode::Space)]
        };
        let shown = session.players();
        let commands: Vec<Command> = controls
            .iter()
            .zip(&mut headings)
            .enumerate()
            .map(|(index, (&(keys, button), heading))| {
                let direction = input(keys);

                if direction != Vec2::ZERO {
                    *heading = direction.normalize();
                }

                let mut locals = shown.iter().filter(|player| player.local);
                let ahead = locals
                    .nth(index)
                    .filter(|_| is_key_down(button))
                    .map(|player| player.position + *heading * TILE);

                Command {
                    direction,
                    // The mouse belongs to the first player.
                    swing: ahead.or_else(|| mouse.filter(|_| index == 0)),
                }
            })
            .collect();

        session.update(get_frame_time(), &commands);

        for id in session.take_struck() {
            shaking.insert(id, get_time() + SHAKE_SECONDS);
        }

        shaking.retain(|_, until| *until > get_time());

        let world = session.world();
        let map = world.map();
        let players = session.players();

        view = camera(&players, map.size());

        clear_background(GRASS);
        scenery.draw_ground(map, view, SCALE);

        let mut standing: Vec<(f32, Standing<'_>)> = map
            .objects()
            .iter()
            .filter(|object| scenery.visible(object, view))
            .map(|object| (object.position.y, Standing::Object(object)))
            .chain(
                world
                    .drops()
                    .iter()
                    .map(|drop| (drop.position.y, Standing::Drop(drop))),
            )
            .chain(
                players
                    .iter()
                    .map(|player| (player.position.y, Standing::Player(player))),
            )
            .collect();

        standing.sort_by(|a, b| a.0.total_cmp(&b.0));

        for (_, thing) in standing {
            match thing {
                Standing::Object(object) => {
                    let shift = if shaking.contains_key(&object.id) {
                        let swing = (get_time() * SHAKE_SPEED).sin() as f32;

                        vec2(swing * SHAKE_DISTANCE, 0.0)
                    } else {
                        Vec2::ZERO
                    };

                    scenery.draw_object(object, shift, view, SCALE);
                }
                Standing::Drop(drop) => {
                    icons.draw(assets, &drop.item, drop.position - view.point(), SCALE);
                }
                Standing::Player(player) => {
                    let animation = if player.walking { &walk } else { &idle };

                    animation.draw(
                        (get_time() as f32 * FRAMES_PER_SECOND) as usize,
                        player.position - view.point(),
                        SCALE,
                        player.facing_left,
                        TINTS[player.number as usize % TINTS.len()],
                    );
                }
            }
        }

        icons.draw_inventory(assets, world.inventory());

        let help = if shared { SHARED_HELP } else { SINGLE_HELP };
        let line = match session.status() {
            Some(status) => format!("{help}    {status}"),
            None => help.to_owned(),
        };

        draw_text(
            &line,
            HELP_POSITION.x,
            HELP_POSITION.y,
            HELP_FONT_SIZE,
            WHITE,
        );

        next_frame().await;
    };

    session.save()?;
    // So that the key that left the game is not seen by the menu as well.
    next_frame().await;

    Ok(left)
}

/// The direction held on any of `keysets`.
fn input(keysets: &[Keys]) -> Vec2 {
    let held = |direction: usize| {
        let down = keysets.iter().any(|keys| is_key_down(keys[direction]));

        f32::from(u8::from(down))
    };
    let [up, left, down, right] = std::array::from_fn(held);

    vec2(right - left, down - up)
}

/// The part of the world on screen: centred between this machine's players, inside
/// the map.
fn camera(players: &[Shown], map: Vec2) -> Rect {
    let size = vec2(screen_width(), screen_height()) / SCALE;
    let local: Vec<Vec2> = players
        .iter()
        .filter(|player| player.local)
        .map(|player| player.position)
        .collect();
    let middle = local.iter().sum::<Vec2>() / local.len().max(1) as f32;
    let corner = (middle - size * 0.5).clamp(Vec2::ZERO, (map - size).max(Vec2::ZERO));
    // Whole screen pixels, so that tiles never drift apart.
    let corner = (corner * SCALE).round() / SCALE;

    Rect::new(corner.x, corner.y, size.x, size.y)
}
