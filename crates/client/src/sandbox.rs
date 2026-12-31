//! Two players on one screen, on open ground or in the world of a save.
//! The animation speed is our own guess: the original is compiled into
//! `Forager.exe`, not stored in the data file.

use anyhow::Result;
use forager_assets::Assets;
use forager_server::{Server, Slot};
use forager_sim::{Map, Player, PlayerId};
use macroquad::prelude::*;

use crate::scenery::Scenery;
use crate::sprite::Animation;

const SCALE: f32 = 4.0;
const FRAMES_PER_SECOND: f32 = 10.0;
const IDLE_SPRITE: &str = "sprPlayerIdle";
const WALK_SPRITE: &str = "sprPlayerWalk";
/// How far left and right of the starting point the two players appear.
const SPAWN_OFFSET: Vec2 = vec2(6.0, 0.0);
const GRASS: Color = Color::from_rgba(72, 140, 80, 255);
const HELP_TEXT: &str = "Player 1: WASD    Player 2: arrows    Esc: quit";
const HELP_POSITION: Vec2 = vec2(12.0, 24.0);
const HELP_FONT_SIZE: f32 = 24.0;

/// Up, left, down, right.
type Keys = [KeyCode; 4];

/// A player as controlled and shown on this machine.
struct Seat {
    id: PlayerId,
    keys: Keys,
    tint: Color,
}

impl Seat {
    fn new(server: &mut Server, position: Vec2, keys: Keys, tint: Color) -> Self {
        Self {
            id: server.join(position),
            keys,
            tint,
        }
    }

    fn input(&self) -> Vec2 {
        let [up, left, down, right] = self.keys.map(|key| f32::from(u8::from(is_key_down(key))));

        vec2(right - left, down - up)
    }
}

/// Something drawn over the ground. Lower on screen is nearer the camera.
enum Standing<'a> {
    Object(usize),
    Player(&'a Seat, &'a Player, Vec2),
}

pub async fn run(mut assets: Assets, slot: Option<Slot>) -> Result<()> {
    let idle = Animation::load(&mut assets, IDLE_SPRITE)?;
    let walk = Animation::load(&mut assets, WALK_SPRITE)?;
    let window = vec2(screen_width(), screen_height()) / SCALE;
    let (map, start) = match slot {
        Some(slot) => (slot.map, slot.player),
        None => (Map::open(window), window * 0.5),
    };
    let scenery = Scenery::load(&mut assets, &map)?;
    let mut server = Server::new(map);
    let seats = [
        Seat::new(
            &mut server,
            start - SPAWN_OFFSET,
            [KeyCode::W, KeyCode::A, KeyCode::S, KeyCode::D],
            WHITE,
        ),
        Seat::new(
            &mut server,
            start + SPAWN_OFFSET,
            [KeyCode::Up, KeyCode::Left, KeyCode::Down, KeyCode::Right],
            PINK,
        ),
    ];

    while !is_key_pressed(KeyCode::Escape) {
        for seat in &seats {
            server.set_input(seat.id, seat.input());
        }

        server.advance(get_frame_time());

        let world = server.world();
        let map = world.map();
        let players: Vec<(&Seat, &Player, Vec2)> = seats
            .iter()
            .filter_map(|seat| {
                Some((
                    seat,
                    world.player(seat.id)?,
                    server.shown_position(seat.id)?,
                ))
            })
            .collect();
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
                    .map(|&(seat, player, at)| (at.y, Standing::Player(seat, player, at))),
            )
            .collect();

        standing.sort_by(|a, b| a.0.total_cmp(&b.0));

        for (_, thing) in standing {
            match thing {
                Standing::Object(index) => {
                    scenery.draw_object(index, &map.objects()[index], view, SCALE);
                }
                Standing::Player(seat, player, at) => {
                    let animation = if player.walking { &walk } else { &idle };

                    animation.draw(
                        (get_time() as f32 * FRAMES_PER_SECOND) as usize,
                        at - view.point(),
                        SCALE,
                        player.facing_left,
                        seat.tint,
                    );
                }
            }
        }

        draw_text(
            HELP_TEXT,
            HELP_POSITION.x,
            HELP_POSITION.y,
            HELP_FONT_SIZE,
            WHITE,
        );

        next_frame().await;
    }

    Ok(())
}

/// The part of the world on screen: centred between the players, inside the map.
fn camera(players: &[(&Seat, &Player, Vec2)], map: Vec2) -> Rect {
    let size = vec2(screen_width(), screen_height()) / SCALE;
    let middle = players.iter().map(|&(_, _, at)| at).sum::<Vec2>() / players.len().max(1) as f32;
    let corner = (middle - size * 0.5).clamp(Vec2::ZERO, (map - size).max(Vec2::ZERO));
    // Whole screen pixels, so that tiles never drift apart.
    let corner = (corner * SCALE).round() / SCALE;

    Rect::new(corner.x, corner.y, size.x, size.y)
}
