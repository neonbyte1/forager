//! Draws a running session and reads its input. The animation speed is our own guess:
//! the original is compiled into `Forager.exe`, not stored in the data file.

use anyhow::Result;
use forager_assets::Assets;
use forager_sim::{Command, Drop, Map, Object, Station, TILE, offered, usable};
use macroquad::prelude::*;

use crate::clipboard::Clipboard;
use crate::craft_panel::Panel;
use crate::effects::Effects;
use crate::font::Font;
use crate::held::Held;
use crate::hud::Icons;
use crate::scenery::Scenery;
use crate::session::{Session, Shown};
use crate::sprite::Animation;

const SCALE: f32 = 4.0;
const FRAMES_PER_SECOND: f32 = 10.0;
const IDLE_SPRITE: &str = "sprPlayerIdle";
const WALK_SPRITE: &str = "sprPlayerWalk";
const GRASS: Color = Color::from_rgba(72, 140, 80, 255);
const SHARED_HELP: &str =
    "Player 1: WASD + Space    Player 2: arrows + Enter    E: use    Esc: menu";
const SINGLE_HELP: &str = "Move: WASD or arrows    Swing: Space or mouse    E: use    Esc: menu";
const HELP_POSITION: Vec2 = vec2(12.0, 24.0);
const HELP_FONT_SIZE: f32 = 24.0;
/// How big what a station is making is shown above it.
const JOB_ICON_SCALE: f32 = 2.0;
/// Frames per second of a working station.
const WORKING_FRAMES_PER_SECOND: f64 = 8.0;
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
    let mut effects = Effects::new(session.world().map().objects());
    let held = Held::load(assets, session.world().tool())?;
    // What each local player would swing at without the mouse.
    let mut aims = [Vec2::ZERO; 2];
    let font = Font::load(assets)?;
    // The furnace or forge whose recipes are open, for the first player.
    let mut panel: Option<Panel> = None;
    let mut view = Rect::default();
    let mut mouse_aims = false;

    if let Some(code) = session.code() {
        // The terminal shows it too, if this fails.
        clipboard.set(code);
    }

    let left = loop {
        if is_quit_requested() {
            break Left::Quit;
        }

        if is_key_pressed(KeyCode::Escape) {
            // Closes the recipes first.
            if panel.take().is_none() {
                break Left::ToMenu;
            }
        }

        if (is_key_pressed(KeyCode::E) || is_mouse_button_pressed(MouseButton::Right))
            && panel.take().is_none()
            && let Some(object) = session.aimed_at(0, aims[0])
        {
            let id = object.id;

            if let Some(job) = &object.job {
                panel = Station::of(&object.name).map(|kind| Panel::open(id, kind, &job.last));
            } else if usable(object) {
                session.use_object(0, id);
            }
        }

        let shared = session.local_players() > 1;

        // The mouse aims once it is moved or pressed; until then keys aim ahead.
        if mouse_delta_position() != Vec2::ZERO || is_mouse_button_down(MouseButton::Left) {
            mouse_aims = true;
        }

        if input(&[LETTERS, ARROWS]) != Vec2::ZERO && !is_mouse_button_down(MouseButton::Left) {
            mouse_aims = false;
        }

        let mouse = mouse_aims.then(|| Vec2::from(mouse_position()) / SCALE + view.point());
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

                let ahead = shown
                    .iter()
                    .filter(|player| player.local)
                    .nth(index)
                    .map(|player| player.position + *heading * TILE);

                if let Some(ahead) = ahead {
                    aims[index] = ahead;
                }

                // The mouse belongs to the first player.
                if let Some(mouse) = mouse.filter(|_| index == 0) {
                    aims[index] = mouse;
                }

                let held =
                    is_key_down(button) || (index == 0 && is_mouse_button_down(MouseButton::Left));

                Command {
                    direction,
                    swing: held.then_some(aims[index]),
                }
            })
            .collect();

        // While the recipes are open the first player stands still.
        let mut commands = commands;

        if let Some(open) = &mut panel {
            if let Some(order) = open.input() {
                session.order(0, order.station, order.item, order.amount);
            }

            if let Some(first) = commands.first_mut() {
                *first = Command::default();
            }
        }

        session.update(get_frame_time(), &commands);

        let now = get_time();

        for hit in session.take_hits() {
            effects.hit(hit, &scenery, now);
        }

        effects.update(session.world().drops().iter().map(|drop| drop.id), now);

        let world = session.world();
        let map = world.map();
        let players = session.players();

        view = camera(&players, map);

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
                    let shift = effects.shake(object.id, now);

                    let working = object.job.as_ref().filter(|job| job.remaining > 0);

                    match working {
                        Some(_) => {
                            let mut lit = object.clone();

                            lit.frame = (now * WORKING_FRAMES_PER_SECOND) as u8;
                            scenery.draw_object(&lit, shift, view, SCALE);
                        }
                        None => scenery.draw_object(object, shift, view, SCALE),
                    }
                }
                Standing::Drop(drop) => {
                    let lifted = drop.position - vec2(0.0, effects.hop(drop.id, now));

                    icons.draw(assets, &drop.item, lifted - view.point(), SCALE);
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
                    held.draw_swing(
                        player.position,
                        (player.swing_left, session.world().swing_seconds()),
                        player.swing_angle,
                        view,
                        SCALE,
                    );
                }
            }
        }

        effects.draw(&scenery, view, SCALE, now);

        for (index, &aim) in aims.iter().enumerate().take(session.local_players()) {
            if let Some(object) = session.aimed_at(index, aim) {
                held.draw_cursor(object, view, SCALE);
            }
        }

        // What lies in the sockets of the graveyard tower.
        for object in map.objects() {
            if let Some(item) = offered(object) {
                let on_top = vec2(object.position.x, object.position.y - TILE);

                icons.draw(assets, item, on_top - view.point(), SCALE);
            }
        }

        // What each station is making, and how many are left.
        for object in map.objects() {
            let Some(job) = object.job.as_ref().filter(|job| job.remaining > 0) else {
                continue;
            };
            let area = object.area();
            let above = vec2((area.min.x + area.max.x) * 0.5, area.min.y - TILE * 0.5);
            let at = (above - view.point()) * SCALE;

            icons.draw(assets, &job.item, at / JOB_ICON_SCALE, JOB_ICON_SCALE);
            font.draw(
                &job.remaining.to_string(),
                at + vec2(TILE, TILE),
                2.0,
                WHITE,
            );
        }

        icons.draw_inventory(assets, world.inventory());

        if let Some(open) = &panel {
            open.draw(world, &font, &mut icons, assets);
        }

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

/// The part of the world on screen: centred between this machine's players while they
/// are in the same place, else on the first, and inside that place.
fn camera(players: &[Shown], map: &Map) -> Rect {
    let size = vec2(screen_width(), screen_height()) / SCALE;
    let mut local = players.iter().filter(|player| player.local);
    let first = local.next().map_or(Vec2::ZERO, |player| player.position);
    let region = map.region(first);
    let together: Vec<Vec2> = std::iter::once(first)
        .chain(local.map(|player| player.position))
        .filter(|&position| region.contains(position))
        .collect();
    let middle = together.iter().sum::<Vec2>() / together.len() as f32;
    // A place smaller than the window is centred.
    let room = region.max - region.min - size;
    let corner = vec2(
        if room.x > 0.0 {
            (middle.x - size.x * 0.5).clamp(region.min.x, region.min.x + room.x)
        } else {
            region.min.x + room.x * 0.5
        },
        if room.y > 0.0 {
            (middle.y - size.y * 0.5).clamp(region.min.y, region.min.y + room.y)
        } else {
            region.min.y + room.y * 0.5
        },
    );
    // Whole screen pixels, so that tiles never drift apart.
    let corner = (corner * SCALE).round() / SCALE;

    Rect::new(corner.x, corner.y, size.x, size.y)
}
