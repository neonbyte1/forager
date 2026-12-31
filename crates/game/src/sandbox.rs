//! Two players on one screen, drawn with the sprites from `data.win`.
//! Movement and animation speeds are our own guesses: the originals are compiled
//! into `Forager.exe`, not stored in the data file.

use anyhow::{Result, ensure};
use macroquad::prelude::*;

use forager_assets::Assets;

use crate::player::Player;

const SCALE: f32 = 4.0;
const FRAMES_PER_SECOND: f32 = 10.0;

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
    player: Player,
    keys: Keys,
    tint: Color,
}

impl Seat {
    fn new(position: Vec2, keys: Keys, tint: Color) -> Self {
        Self {
            player: Player::new(position),
            keys,
            tint,
        }
    }

    fn update(&mut self, dt: f32, bounds: Vec2) {
        let [up, left, down, right] = self.keys.map(|key| f32::from(u8::from(is_key_down(key))));

        self.player
            .update(vec2(right - left, down - up), dt, bounds);
    }

    fn draw(&self, idle: &Animation, walk: &Animation, time: f32) {
        let player = &self.player;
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
    let idle = Animation::load(&mut assets, "sprPlayerIdle")?;
    let walk = Animation::load(&mut assets, "sprPlayerWalk")?;
    let center = vec2(screen_width(), screen_height()) / SCALE / 2.0;
    let mut seats = [
        Seat::new(
            center - vec2(20.0, 0.0),
            [KeyCode::W, KeyCode::A, KeyCode::S, KeyCode::D],
            WHITE,
        ),
        Seat::new(
            center + vec2(20.0, 0.0),
            [KeyCode::Up, KeyCode::Left, KeyCode::Down, KeyCode::Right],
            PINK,
        ),
    ];

    while !is_key_pressed(KeyCode::Escape) {
        let bounds = vec2(screen_width(), screen_height()) / SCALE;

        for seat in &mut seats {
            seat.update(get_frame_time(), bounds);
        }

        clear_background(Color::from_rgba(72, 140, 80, 255));

        // Lower on screen is nearer the camera, so draw it last.
        let mut order = [0, 1];

        order.sort_by(|&a, &b| {
            seats[a]
                .player
                .position
                .y
                .total_cmp(&seats[b].player.position.y)
        });

        for index in order {
            seats[index].draw(&idle, &walk, get_time() as f32);
        }

        draw_text(
            "Player 1: WASD    Player 2: arrows    Esc: quit",
            12.0,
            24.0,
            24.0,
            WHITE,
        );
        next_frame().await;
    }

    Ok(())
}
