//! Two players on one screen, drawn with the sprites from `data.win`.
//! The animation speed is our own guess: the original is compiled into
//! `Forager.exe`, not stored in the data file.

use anyhow::{Result, ensure};
use macroquad::prelude::*;

use forager_assets::Assets;
use forager_server::Server;
use forager_sim::{Player, PlayerId};

const SCALE: f32 = 4.0;
const FRAMES_PER_SECOND: f32 = 10.0;
const IDLE_SPRITE: &str = "sprPlayerIdle";
const WALK_SPRITE: &str = "sprPlayerWalk";
/// How far left and right of the middle the two players start, in world pixels.
const SPAWN_OFFSET: Vec2 = vec2(20.0, 0.0);
const GRASS: Color = Color::from_rgba(72, 140, 80, 255);
const HELP_TEXT: &str = "Player 1: WASD    Player 2: arrows    Esc: quit";
const HELP_POSITION: Vec2 = vec2(12.0, 24.0);
const HELP_FONT_SIZE: f32 = 24.0;

struct Animation {
    frames: Vec<Texture2D>,
    origin: Vec2,
}

impl Animation {
    fn load(assets: &mut Assets, name: &str) -> Result<Self> {
        let (images, (x, y)) = assets.frames(name)?;

        ensure!(!images.is_empty(), "sprite {name} has no frames");

        let frames = images
            .iter()
            .map(|image| {
                let texture =
                    Texture2D::from_rgba8(image.width() as u16, image.height() as u16, image);

                texture.set_filter(FilterMode::Nearest);

                texture
            })
            .collect();

        Ok(Self {
            frames,
            origin: vec2(x as f32, y as f32),
        })
    }
}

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

    fn draw(&self, player: &Player, idle: &Animation, walk: &Animation, time: f32) {
        let animation = if player.walking { walk } else { idle };
        let frame = &animation.frames[(time * FRAMES_PER_SECOND) as usize % animation.frames.len()];
        let size = frame.size();
        // Mirror around the origin, not around the middle of the image.
        let origin_x = if player.facing_left {
            size.x - animation.origin.x
        } else {
            animation.origin.x
        };
        let corner = (player.position - vec2(origin_x, animation.origin.y)).round() * SCALE;

        draw_texture_ex(
            frame,
            corner.x,
            corner.y,
            self.tint,
            DrawTextureParams {
                dest_size: Some(size * SCALE),
                flip_x: player.facing_left,
                ..Default::default()
            },
        );
    }
}

pub async fn run(mut assets: Assets) -> Result<()> {
    let idle = Animation::load(&mut assets, IDLE_SPRITE)?;
    let walk = Animation::load(&mut assets, WALK_SPRITE)?;
    let world_size = vec2(screen_width(), screen_height()) / SCALE;
    let center = world_size * 0.5;
    // One window's worth of world until islands are loaded from the game.
    let mut server = Server::new(world_size);
    let seats = [
        Seat::new(
            &mut server,
            center - SPAWN_OFFSET,
            [KeyCode::W, KeyCode::A, KeyCode::S, KeyCode::D],
            WHITE,
        ),
        Seat::new(
            &mut server,
            center + SPAWN_OFFSET,
            [KeyCode::Up, KeyCode::Left, KeyCode::Down, KeyCode::Right],
            PINK,
        ),
    ];

    while !is_key_pressed(KeyCode::Escape) {
        for seat in &seats {
            server.set_input(seat.id, seat.input());
        }

        server.advance(get_frame_time());

        clear_background(GRASS);

        let mut shown: Vec<(&Seat, &Player)> = seats
            .iter()
            .filter_map(|seat| Some((seat, server.world().player(seat.id)?)))
            .collect();

        // Lower on screen is nearer the camera, so draw it last.
        shown.sort_by(|a, b| a.1.position.y.total_cmp(&b.1.position.y));

        for (seat, player) in shown {
            seat.draw(player, &idle, &walk, get_time() as f32);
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
