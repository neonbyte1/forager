//! Draws the fight: enemies, what flies and burns, and how the players are doing.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use forager_assets::Assets;
use forager_sim::{Beam, BeamKind, Enemy, Pose, Scene, ShotKind, Species, TILE};
use macroquad::prelude::*;

use crate::effects::Effects;
use crate::scenery::rainbow;
use crate::sprite::Animation;

const FRAMES_PER_SECOND: f64 = 10.0;
const BIG_SKELETON: [&str; 2] = ["sprSkeletonBigIdle", "sprSkeletonBigWalk"];
const ARROW_SPRITE: &str = "sprSkeletonArrow";
/// A ballista's arrows, plain and nuclear.
const SIEGE_SPRITES: [&str; 2] = ["sprBallistaArrow", "sprNuclearBallistaArrow"];
const ICE_SPRITE: &str = "sprIceBolt";
const FIRE_SPRITE: &str = "sprFireball";
const BOMB_SPRITE: &str = "sprBomb";
const BLAST_SPRITE: &str = "sprExplosion";
const BEET_SPRITE: &str = "sprDarkBeetProjectile";
const TOXIN_SPRITE: &str = "sprToxicShard";
const BONE_SPRITE: &str = "sprSkeletonKingBone";
/// Radians the skeleton king's bone turns each second.
const BONE_SPIN: f64 = 12.0;
/// Ticks an explosion is seen, over which its frames run.
const BLAST_TICKS: f32 = 30.0;
const VENOM_SIZE: f32 = 2.0;
const WINDUP_TINT: Color = Color::new(1.0, 0.45, 0.45, 1.0);
const HIT_TINT: Color = Color::new(1.0, 0.25, 0.25, 1.0);
const FROZEN_TINT: Color = Color::new(0.5, 0.75, 1.0, 1.0);
const BURNING_TINT: Color = Color::new(1.0, 0.65, 0.3, 1.0);
const POISONED_TINT: Color = Color::new(0.55, 1.0, 0.45, 1.0);
const VENOM_COLOR: Color = Color::new(0.5, 0.9, 0.3, 1.0);
const HEALTH_BACK: Color = Color::new(0.0, 0.0, 0.0, 0.7);
const HEALTH_FILL: Color = Color::new(0.9, 0.2, 0.2, 1.0);
const DRAW_FILL: Color = Color::new(1.0, 0.9, 0.5, 1.0);
const HEALTH_BAR: Vec2 = vec2(14.0, 2.0);
const THUNDER: Color = Color::new(1.0, 0.95, 0.4, 0.9);
const WATCHER: Color = Color::new(1.0, 0.25, 0.25, 0.9);
const LIGHTNING: Color = Color::new(0.65, 0.85, 1.0, 0.9);
const LASER: Color = Color::new(1.0, 0.2, 0.35, 0.8);
const TOXIC: Color = Color::new(0.6, 1.0, 0.2, 0.9);
const BEAM_WIDTH: f32 = 2.0;
/// A bow drawn this long is ready.
const DRAW_TICKS: f32 = 30.0;

struct Look {
    idle: Animation,
    walk: Option<Animation>,
    attack: Option<Animation>,
}

pub struct Combat {
    looks: BTreeMap<Species, Look>,
    big: Look,
    arrow: Animation,
    siege: Animation,
    nuclear_siege: Animation,
    ice: Animation,
    fire: Animation,
    bomb: Animation,
    blast: Animation,
    beet: Animation,
    toxin: Animation,
    bone: Animation,
    /// Where each enemy was last seen, to show where one died.
    seen: BTreeMap<u32, Vec2>,
}

fn load(assets: &mut Assets, name: &str) -> Result<Animation> {
    Animation::load(assets, name).with_context(|| format!("loading sprite {name}"))
}

/// The walking and attacking pictures of a kind, where it has them.
const fn moves(species: Species) -> (Option<&'static str>, Option<&'static str>) {
    match species {
        Species::Boar => (Some("sprBoarWalk"), Some("sprBoarCharge")),
        Species::UndeadBoar => (Some("sprUndeadBoarWalk"), Some("sprUndeadBoarCharge")),
        Species::Skeleton => (Some("sprSkeletonWalk"), None),
        Species::Archer => (Some("sprSkeletonArcherWalk"), None),
        Species::Demon => (None, Some("sprDemonAttack")),
        Species::DemonBoss => (None, Some("sprDemonBossYell")),
        _ => (None, None),
    }
}

const fn beam_color(kind: BeamKind) -> Color {
    match kind {
        BeamKind::Thunder => THUNDER,
        BeamKind::Watcher => WATCHER,
        BeamKind::Lightning => LIGHTNING,
        BeamKind::Laser => LASER,
        BeamKind::Toxic => TOXIC,
    }
}

fn tint(enemy: &Enemy) -> Color {
    if enemy.flash > 0 {
        HIT_TINT
    } else if enemy.frozen > 0 {
        FROZEN_TINT
    } else if enemy.pose == Pose::Windup {
        WINDUP_TINT
    } else if enemy.burning > 0 {
        BURNING_TINT
    } else if enemy.poisoned > 0 {
        POISONED_TINT
    } else {
        WHITE
    }
}

impl Combat {
    pub fn load(assets: &mut Assets) -> Result<Self> {
        let mut looks = BTreeMap::new();

        for species in Species::ALL {
            let (walk, attack) = moves(species);
            let look = Look {
                idle: load(assets, species.sprite())?,
                walk: walk.map(|name| load(assets, name)).transpose()?,
                attack: attack.map(|name| load(assets, name)).transpose()?,
            };

            looks.insert(species, look);
        }

        let [idle, walk] = BIG_SKELETON;

        Ok(Self {
            looks,
            big: Look {
                idle: load(assets, idle)?,
                walk: Some(load(assets, walk)?),
                attack: None,
            },
            arrow: load(assets, ARROW_SPRITE)?,
            siege: load(assets, SIEGE_SPRITES[0])?,
            nuclear_siege: load(assets, SIEGE_SPRITES[1])?,
            ice: load(assets, ICE_SPRITE)?,
            fire: load(assets, FIRE_SPRITE)?,
            bomb: load(assets, BOMB_SPRITE)?,
            blast: load(assets, BLAST_SPRITE)?,
            beet: load(assets, BEET_SPRITE)?,
            toxin: load(assets, TOXIN_SPRITE)?,
            bone: load(assets, BONE_SPRITE)?,
            seen: BTreeMap::new(),
        })
    }

    /// Lets what is left of the dead fly apart.
    pub fn mourn(&mut self, enemies: &[Enemy], effects: &mut Effects, now: f64) {
        for (&id, &at) in &self.seen {
            if !enemies.iter().any(|enemy| enemy.id == id) {
                effects.burst(at, WHITE, now);
            }
        }

        self.seen.clear();
        self.seen
            .extend(enemies.iter().map(|enemy| (enemy.id, enemy.centre())));
    }

    /// `rainbows` is the secret that keeps everything alive shimmering.
    pub fn draw_enemy(&self, enemy: &Enemy, view: Rect, scale: f32, rainbows: bool) {
        let look = if enemy.big {
            &self.big
        } else {
            match self.looks.get(&enemy.species) {
                Some(look) => look,
                None => return,
            }
        };
        let animation = match enemy.pose {
            Pose::Walk => look.walk.as_ref(),
            Pose::Attack => look.attack.as_ref(),
            Pose::Idle | Pose::Windup => None,
        }
        .unwrap_or(&look.idle);
        // A frozen one holds still.
        let frame = if enemy.frozen > 0 {
            0
        } else {
            (get_time() * FRAMES_PER_SECOND) as usize
        };

        // What jumps is drawn above where it is.
        let at = enemy.position - vec2(0.0, enemy.lift) - view.point();
        let size = enemy.species.scale();

        animation.draw(
            frame,
            at / size,
            scale * size,
            enemy.facing_left,
            if rainbows && enemy.flash == 0 {
                rainbow()
            } else {
                tint(enemy)
            },
        );

        if enemy.health < enemy.max_health {
            let top = animation.bounds(enemy.position).y;
            let corner = vec2(enemy.position.x - HEALTH_BAR.x * 0.5, top - HEALTH_BAR.y);

            bar(
                corner - view.point(),
                enemy.health / enemy.max_health,
                HEALTH_FILL,
                scale,
            );
        }
    }

    /// Bombs, which lie on the ground, then what flies and shines.
    pub fn draw_scene(&self, scene: &Scene, view: Rect, scale: f32) {
        for bomb in &scene.bombs {
            // Blinks faster towards the end.
            let lit = (bomb.fuse / 10) % 2 == 0;

            self.bomb.draw(
                0,
                bomb.position - view.point(),
                scale,
                false,
                if lit { WHITE } else { HIT_TINT },
            );
        }

        for shot in &scene.shots {
            let at = shot.position - view.point();
            let angle = shot.velocity.y.atan2(shot.velocity.x);
            let sprite = match shot.kind {
                ShotKind::Arrow | ShotKind::BoneArrow => &self.arrow,
                ShotKind::Siege => &self.siege,
                ShotKind::NuclearSiege => &self.nuclear_siege,
                ShotKind::IceBolt => &self.ice,
                ShotKind::Fireball => &self.fire,
                ShotKind::Beet => &self.beet,
                ShotKind::Toxin => &self.toxin,
                ShotKind::Boomerang => {
                    let spin = (get_time() * BONE_SPIN) as f32;

                    self.bone.draw_turned(0, at, scale, spin, false);

                    continue;
                }
                ShotKind::Venom => {
                    let centre = at * scale;

                    draw_circle(centre.x, centre.y, VENOM_SIZE * scale, VENOM_COLOR);

                    continue;
                }
            };

            sprite.draw_turned(0, at, scale, angle, false);
        }

        for &Beam { kind, from, to, .. } in &scene.beams {
            let (from, to) = ((from - view.point()) * scale, (to - view.point()) * scale);

            draw_line(
                from.x,
                from.y,
                to.x,
                to.y,
                BEAM_WIDTH * scale,
                beam_color(kind),
            );
        }

        for blast in &scene.blasts {
            let share = 1.0 - (f32::from(blast.ticks) / BLAST_TICKS).min(1.0);
            let corner = (blast.position - Vec2::splat(blast.radius) - view.point()) * scale;
            let size = Vec2::splat(blast.radius * 2.0 * scale);

            self.blast.draw_stretched(
                // The picture has fifteen frames.
                (share * 14.0) as usize,
                Rect::new(corner.x, corner.y, size.x, size.y),
                WHITE,
            );
        }
    }

    /// Hearts left above a hurt companion, and how far a bow is drawn.
    pub fn draw_over_player(
        position: Vec2,
        (hp, max_hp): (u8, u8),
        drawn: u16,
        view: Rect,
        scale: f32,
    ) {
        let above = position - vec2(HEALTH_BAR.x * 0.5, TILE + HEALTH_BAR.y) - view.point();

        if hp < max_hp {
            let share = f32::from(hp) / f32::from(max_hp.max(1));

            bar(above, share, HEALTH_FILL, scale);
        }

        if drawn > 0 {
            let share = f32::from(drawn) / DRAW_TICKS;
            let below = above + vec2(0.0, HEALTH_BAR.y + 1.0);

            bar(below, share, DRAW_FILL, scale);
        }
    }
}

fn bar(corner: Vec2, share: f32, color: Color, scale: f32) {
    let corner = corner * scale;
    let size = HEALTH_BAR * scale;

    draw_rectangle(corner.x, corner.y, size.x, size.y, HEALTH_BACK);
    draw_rectangle(
        corner.x,
        corner.y,
        size.x * share.clamp(0.0, 1.0),
        size.y,
        color,
    );
}
