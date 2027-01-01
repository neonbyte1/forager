//! `LightControl` of Forager 4.1.9: the overworld is multiplied by a map of the
//! time of day's colour, brightened around everything that glows.

use anyhow::{Context, Result};
use forager_assets::Assets;
use forager_sim::{Object, ShotKind, Species, World};
use macroquad::material::{Material, MaterialParams};
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation, PipelineParams};
use macroquad::prelude::*;

use crate::session::Shown;
use crate::sprite::Animation;

const GLOW_SPRITE: &str = "sprGlow";
/// Side of the glow picture in world pixels.
const GLOW_SIDE: f32 = 256.0;
/// The colours each part of the day starts at; it ends at the next one's.
const DAY_COLORS: [Color; 4] = [
    Color::from_rgba(34, 27, 46, 255),
    Color::from_rgba(171, 69, 49, 255),
    WHITE,
    Color::from_rgba(186, 61, 117, 255),
];
const VOID_COLOR: Color = Color::from_rgba(246, 71, 224, 255);
/// The tint of the glows in the Void, and of the finished picture anywhere.
const VOID_GLOW: Color = Color::from_rgba(128, 0, 128, 255);
const COMPOSITE: Color = Color::from_rgba(240, 255, 255, 255);
const DAY: u8 = 1;
const DUSK: u8 = 2;
/// How far from the player a falling or fallen star darkens the sky.
const STAR_REACH: f32 = 128.0;
const STAR_PULSE_SECONDS: f64 = 0.75;
/// Ticks a called star takes to come down.
const STAR_FALL: f32 = 168.0;
const FLICKER: f32 = 0.95;
/// Glows of what is not a living thing are half as strong.
const FAINT: f32 = 0.5;
const LIVING: &str = "parEntity";
const PLAYER_GLOW: f32 = 0.75;
const OPTICS: u16 = 19;
const OPTICS_GLOW: f32 = 0.5;
const ORDINARY_GLOW: f32 = 0.1;
const LANTERN: &str = "Forager.Lantern";
const HALO: &str = "Forager.Halo";

const VERTEX: &str = "#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying lowp vec2 uv;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    color = color0 / 255.0;
    uv = texcoord;
}";
const FRAGMENT: &str = "#version 100
varying lowp vec2 uv;
varying lowp vec4 color;
uniform sampler2D Texture;
void main() {
    gl_FragColor = color * texture2D(Texture, uv);
}";

pub struct Lighting {
    glow: Animation,
    add: Material,
    multiply: Material,
    map: Option<RenderTarget>,
}

pub fn material(source: BlendFactor, destination: BlendFactor) -> Result<Material> {
    load_material(
        ShaderSource::Glsl {
            vertex: VERTEX,
            fragment: FRAGMENT,
        },
        MaterialParams {
            pipeline_params: PipelineParams {
                color_blend: Some(BlendState::new(Equation::Add, source, destination)),
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .context("cannot make a blending shader")
}

/// The ambient colour and how much the glows count, which is nothing at full day.
fn ambient(world: &World) -> (Color, f32) {
    let clock = world.clock();
    let state = clock.state();
    let share = clock.share();
    let from = DAY_COLORS[usize::from(state) % DAY_COLORS.len()];
    let to = DAY_COLORS[(usize::from(state) + 1) % DAY_COLORS.len()];
    let strength = match state {
        DAY => 1.0 - share,
        DUSK => share,
        _ => 1.0,
    };

    (mix(from, to, share), strength)
}

fn mix(from: Color, to: Color, share: f32) -> Color {
    let blend = |from: f32, to: f32| from + (to - from) * share;

    Color::new(
        blend(from.r, to.r),
        blend(from.g, to.g),
        blend(from.b, to.b),
        1.0,
    )
}

/// The size of the glow an object gives off, if it gives any.
fn object_glow(object: &Object) -> Option<f32> {
    let lit = object.frame > 0;

    Some(match object.name.as_str() {
        "objTorch" => 0.5,
        "objBrazier" => 0.7,
        "objFireTurret" => 0.25,
        "objLighthouse" => 1.0,
        "objCinderbloom" => 0.2,
        "objFurnace" if working(object) => 0.4,
        "objCookpot" if working(object) => 0.5,
        "objFactory" if working(object) => 0.6,
        "objSkullBrazier" | "objFireTempleBrazier" if object.riddle.solved => 0.5,
        "objSleepingStatue" if object.riddle.solved => 0.25,
        "objVolcanoPushDownPillar" | "objRunicPillar" if !lit => 0.3,
        "objDungeonLantern" if lit => 0.5,
        "objPictographMonolith" => 0.5,
        "objFairy" | "objTorchBug" => 0.35,
        "objFairyQueen" => 0.75,
        _ => return None,
    })
}

fn working(object: &Object) -> bool {
    object.job.as_ref().is_some_and(|job| job.remaining > 0)
}

const fn enemy_glow(species: Species) -> f32 {
    match species {
        Species::FloatingSkull => 0.5,
        Species::SlimeKing | Species::SkeletonKing | Species::DemonBoss => 1.0,
        _ => ORDINARY_GLOW,
    }
}

impl Lighting {
    pub fn load(assets: &mut Assets) -> Result<Self> {
        Ok(Self {
            glow: Animation::load(assets, GLOW_SPRITE)?,
            add: material(
                BlendFactor::Value(BlendValue::SourceAlpha),
                BlendFactor::One,
            )?,
            multiply: material(
                BlendFactor::Value(BlendValue::DestinationColor),
                BlendFactor::Zero,
            )?,
            map: None,
        })
    }

    /// Lays the light of the time of day over what was drawn of the overworld.
    pub fn draw(
        &mut self,
        assets: &Assets,
        world: &World,
        players: &[Shown],
        view: Rect,
        scale: f32,
    ) {
        let own = players.iter().find(|player| player.local);
        let middle = own.map_or_else(|| view.center(), |own| own.position);

        if !world.in_void() && !world.map().region(middle).contains(middle) {
            return;
        }

        if !world.in_void() && middle.x > world.map().overworld_size().x {
            return;
        }

        let (mut color, mut strength) = ambient(world);

        if world.in_void() {
            color = VOID_COLOR;
            strength = 1.0;
        }

        if let Some(shade) = star_shade(world, middle) {
            color = mix(color, DAY_COLORS[0], shade);
            strength += (1.0 - strength) * shade;
        }

        if strength <= 0.0 {
            return;
        }

        let (width, height) = (screen_width(), screen_height());
        let target = match &self.map {
            Some(map) if map.texture.size() == vec2(width.floor(), height.floor()) => map.clone(),
            _ => {
                let map = render_target(width as u32, height as u32);

                self.map = Some(map.clone());

                map
            }
        };
        let camera = Camera2D {
            render_target: Some(target.clone()),
            ..Camera2D::from_display_rect(Rect::new(0.0, 0.0, width, height))
        };

        set_camera(&camera);
        clear_background(color);
        gl_use_material(&self.add);

        let tint = if world.in_void() { VOID_GLOW } else { WHITE };
        let glow = |at: Vec2, size: f32, alpha: f32| {
            let size = size * macroquad::rand::gen_range(FLICKER, 1.0);
            let side = GLOW_SIDE * size;
            let corner = (at + Vec2::ONE - view.point() - side * 0.5) * scale;
            let area = Rect::new(corner.x, corner.y, side * scale, side * scale);

            if area.overlaps(&Rect::new(0.0, 0.0, width, height)) {
                let color = Color::new(tint.r, tint.g, tint.b, alpha * strength);

                self.glow.draw_stretched(0, area, color);
            }
        };

        lights(assets, world, players, glow);
        gl_use_default_material();
        set_default_camera();
        gl_use_material(&self.multiply);
        draw_texture_ex(
            &target.texture,
            0.0,
            0.0,
            COMPOSITE,
            DrawTextureParams {
                dest_size: Some(vec2(width, height)),
                // A render target comes out upside down.
                flip_y: true,
                ..Default::default()
            },
        );
        gl_use_default_material();
    }
}

/// Hands every glow to `glow`, with its place, size and strength.
fn lights(assets: &Assets, world: &World, players: &[Shown], mut glow: impl FnMut(Vec2, f32, f32)) {
    let optics = if world.character().has(OPTICS) {
        OPTICS_GLOW
    } else {
        0.0
    };

    for player in players.iter().filter(|player| player.dead == 0) {
        glow(player.position, PLAYER_GLOW + optics, 1.0);

        if world.owns(LANTERN) {
            glow(player.position, 1.0, FAINT);
        }

        if world.owns(HALO) {
            glow(player.position, 0.25, FAINT);
        }
    }

    for enemy in world.enemies() {
        glow(enemy.position, enemy_glow(enemy.species), 1.0);
    }

    for object in world.map().objects() {
        let living = assets
            .object(&object.name)
            .is_some_and(|info| info.ancestors.contains(&LIVING));

        match object_glow(object) {
            Some(size) => glow(object.position, size, if living { 1.0 } else { FAINT }),
            None if living => glow(object.position, ORDINARY_GLOW, 1.0),
            None if object.name == "objStarfall" => {
                let pulse = (get_time() / STAR_PULSE_SECONDS).sin().abs() as f32;

                glow(object.position, 0.5 + 0.25 * pulse, 0.9 * pulse.max(0.5));
            }
            None => {}
        }
    }

    for shot in &world.scene().shots {
        if shot.kind == ShotKind::Fireball {
            glow(shot.position, 0.3, FAINT);
        }
    }

    for bomb in &world.scene().bombs {
        glow(bomb.position, 0.3, FAINT);
    }
}

/// How much a star that is falling or fell near the player darkens the sky.
fn star_shade(world: &World, from: Vec2) -> Option<f32> {
    let lying = world
        .map()
        .objects()
        .iter()
        .filter(|object| object.name == "objStarfall")
        .map(|object| (object.position, 1.0));
    let falling = world
        .scene()
        .falling
        .iter()
        .map(|&(at, left)| (at, 1.0 - f32::from(left) / STAR_FALL));

    lying
        .chain(falling)
        .min_by(|a, b| a.0.distance(from).total_cmp(&b.0.distance(from)))
        .map(|(at, share)| (1.0 - at.distance(from).min(STAR_REACH) / STAR_REACH) * share)
        .filter(|&shade| shade > 0.0)
}
