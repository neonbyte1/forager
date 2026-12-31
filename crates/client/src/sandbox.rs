//! Draws the session and reads the keyboard. The animation speed is our own guess:
//! the original is compiled into `Forager.exe`, not stored in the data file.

use anyhow::Result;
use forager_assets::Assets;
use macroquad::prelude::*;

use crate::scenery::Scenery;
use crate::session::{Session, Shown};
use crate::sprite::Animation;

const SCALE: f32 = 4.0;
const FRAMES_PER_SECOND: f32 = 10.0;
const IDLE_SPRITE: &str = "sprPlayerIdle";
const WALK_SPRITE: &str = "sprPlayerWalk";
const GRASS: Color = Color::from_rgba(72, 140, 80, 255);
const SHARED_HELP: &str = "Player 1: WASD    Player 2: arrows    Esc: quit";
const SINGLE_HELP: &str = "Move: WASD or arrows    Esc: quit";
const HELP_POSITION: Vec2 = vec2(12.0, 24.0);
const HELP_FONT_SIZE: f32 = 24.0;
/// By player number, so that everybody sees the same colours.
const TINTS: [Color; 4] = [WHITE, PINK, SKYBLUE, GOLD];

/// Up, left, down, right.
type Keys = [KeyCode; 4];

const LETTERS: Keys = [KeyCode::W, KeyCode::A, KeyCode::S, KeyCode::D];
const ARROWS: Keys = [KeyCode::Up, KeyCode::Left, KeyCode::Down, KeyCode::Right];

/// Something drawn over the ground. Lower on screen is nearer the camera.
enum Standing<'a> {
    Object(usize),
    Player(&'a Shown),
}

pub async fn run(mut assets: Assets, mut session: Session) -> Result<()> {
    let idle = Animation::load(&mut assets, IDLE_SPRITE)?;
    let walk = Animation::load(&mut assets, WALK_SPRITE)?;
    let scenery = Scenery::load(&mut assets, session.map())?;

    while !is_key_pressed(KeyCode::Escape) {
        let shared = session.local_players() > 1;
        let inputs = if shared {
            vec![input(&[LETTERS]), input(&[ARROWS])]
        } else {
            vec![input(&[LETTERS, ARROWS])]
        };

        session.update(get_frame_time(), &inputs);

        let map = session.map();
        let players = session.players();
        let view = camera(&players, map.size());

        clear_background(GRASS);
        scenery.draw_ground(map, view, SCALE);

        let mut standing: Vec<(f32, Standing<'_>)> = map
            .objects()
            .iter()
            .enumerate()
            .filter(|&(index, object)| scenery.visible(index, object, view))
            .map(|(index, object)| (object.position.y, Standing::Object(index)))
            .chain(
                players
                    .iter()
                    .map(|player| (player.position.y, Standing::Player(player))),
            )
            .collect();

        standing.sort_by(|a, b| a.0.total_cmp(&b.0));

        for (_, thing) in standing {
            match thing {
                Standing::Object(index) => {
                    scenery.draw_object(index, &map.objects()[index], view, SCALE);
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
    }

    Ok(())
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
