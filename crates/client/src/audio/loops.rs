//! The sounds that last as long as something goes on. They are read off the world as
//! it is, which a guest has as the host does.

use std::collections::BTreeMap;

use forager_sim::{CART, LOCOMOTIVE, Pose, ShotKind, Species, VOID_PORTAL, World};
use macroquad::prelude::Vec2;

use super::{Audio, VoiceId, sound};

const STARFALL: &str = "objStarfall";
/// Seconds a called star takes to come down.
const STAR_FALL: f32 = 168.0 / 60.0;
const STAR_FALL_LOUDEST: f32 = 1.25;
/// How near a fallen star has to be to be heard, and how loud it is next to it.
const STAR_REACH: f32 = 256.0;
const STAR_LOUDEST: f32 = 0.75;
const STAR_PITCH: f32 = 1.5;
const WATCH_PITCH: f32 = 1.5;
const LOCOMOTIVE_LOUDNESS: f32 = 0.65;
const LOCOMOTIVE_RISE: f32 = 0.4;
const BONE_RISE: f32 = 0.1;
const BONE_FALL: f32 = 0.25;
/// How long a vehicle still counts as moving after it last changed its place: the
/// frames of a fast screen fall between the ticks that move it.
const STILL_ROLLING: f32 = 0.1;
/// The portal's loop goes back by these seconds once it is past the sum of both.
const PORTAL_LOOP_FROM: f64 = 1.0;
const PORTAL_LOOP: f64 = 4.0;
/// The portal is full loud within this of its middle and fades over the next.
const PORTAL_NEAR: f32 = 32.0;
const PORTAL_FADE: f32 = 128.0;
const PORTAL_FADE_SHARE: f32 = 0.75;
const PORTAL_MIDDLE: f32 = 16.0;
/// What the fade never takes, as the original adds.
const PORTAL_FLOOR: f32 = 0.04;

/// A loop wanted now: its sound, which of them, and how loud.
type Wanted = (u16, u32, f32);

#[derive(Default)]
pub struct Loops {
    playing: BTreeMap<(u16, u32), VoiceId>,
    /// The skill grid's two loops.
    held: [Option<VoiceId>; 2],
    /// Loops fading out, with the seconds left of it.
    fading: Vec<(VoiceId, f32)>,
    /// Seconds each called star has been falling.
    falling: Vec<f32>,
    /// Where carts and locomotives were in the last frame, and the seconds since
    /// they moved.
    stood: BTreeMap<u32, (Vec2, f32)>,
}

impl Loops {
    /// A star was called down, which is heard coming.
    pub fn star_called(&mut self) {
        self.falling.push(0.0);
    }

    /// Starts, changes and stops loops for the world as it is, seen from `ear`.
    pub fn update(&mut self, audio: &mut Audio, world: &World, ear: Vec2, seconds: f32) {
        let mut wanted: Vec<Wanted> = Vec::new();

        Self::enemies(audio, world, &mut wanted);
        self.vehicles(audio, world, seconds, &mut wanted);
        self.portals(audio, world, ear, &mut wanted);
        self.stars(world, ear, seconds, &mut wanted);

        let scene = world.scene();

        if !scene.bombs.is_empty() || scene.atomic.is_some() {
            wanted.push((sound::BOMB_FUSE, 0, 1.0));
        }

        if scene
            .shots
            .iter()
            .any(|shot| shot.kind == ShotKind::Boomerang)
        {
            wanted.push((sound::BONE_LOOP, 0, 1.0));
        }

        self.settle(audio, &wanted, seconds);
    }

    fn enemies(audio: &mut Audio, world: &World, wanted: &mut Vec<Wanted>) {
        for enemy in world.enemies() {
            match (enemy.species, enemy.pose) {
                (Species::Watcher, Pose::Windup) => {
                    audio.set_pitch(
                        sound::WATCHER_ALARM_LOOP,
                        WATCH_PITCH + enemy.charge * WATCH_PITCH,
                    );
                    wanted.push((sound::WATCHER_ALARM_LOOP, 0, 1.0));
                }
                (Species::Watcher, Pose::Attack) => {
                    wanted.push((sound::WATCHER_LASER_LOOP, 0, 1.0));
                }
                (Species::ToxicGuardian, Pose::Walk) => {
                    wanted.push((sound::GUARDIAN_MOVING, 0, 1.0));
                }
                (Species::ToxicGuardian, Pose::Windup) => {
                    wanted.push((sound::GUARDIAN_CHARGING, 0, 1.0));
                }
                _ => {}
            }
        }
    }

    fn vehicles(
        &mut self,
        audio: &mut Audio,
        world: &World,
        seconds: f32,
        wanted: &mut Vec<Wanted>,
    ) {
        let mut stood = BTreeMap::new();
        let mut carts = false;

        for object in world.map().objects() {
            let cart = object.name == CART;

            if !cart && object.name != LOCOMOTIVE {
                continue;
            }

            let at = object.position;
            let still = match self.stood.get(&object.id) {
                Some(&(before, _)) if before != at => 0.0,
                Some(&(_, still)) => still + seconds,
                None => STILL_ROLLING,
            };

            stood.insert(object.id, (at, still));

            if still >= STILL_ROLLING {
                continue;
            }

            if cart {
                carts = true;
            } else {
                wanted.push((sound::LOCOMOTIVE_MOVING, 0, 1.0));
            }
        }

        // The carts share one loop, which the first to move starts.
        if carts {
            if !self.playing.contains_key(&(sound::MINECART_LOOP, 0)) {
                audio.play_once(sound::MINECART_START);
            }

            wanted.push((sound::MINECART_LOOP, 0, 1.0));
        }

        self.stood = stood;
    }

    /// The portal hums once it has been heard opening.
    fn portals(&self, audio: &Audio, world: &World, ear: Vec2, wanted: &mut Vec<Wanted>) {
        for portal in world.map().objects() {
            if portal.name != VOID_PORTAL {
                continue;
            }

            let started = self
                .playing
                .contains_key(&(sound::VOID_PORTAL_LOOP, portal.id));

            if !started && audio.is_playing(sound::VOID_PORTAL_OPEN) {
                continue;
            }

            let beyond = (portal.position + Vec2::splat(PORTAL_MIDDLE)).distance(ear) - PORTAL_NEAR;
            let gain = if beyond < 0.0 {
                1.0
            } else {
                (1.0 - beyond / PORTAL_FADE * PORTAL_FADE_SHARE + PORTAL_FLOOR).max(0.0)
            };

            wanted.push((sound::VOID_PORTAL_LOOP, portal.id, gain));
        }
    }

    fn stars(&mut self, world: &World, ear: Vec2, seconds: f32, wanted: &mut Vec<Wanted>) {
        for (number, fallen) in (0..).zip(&mut self.falling) {
            *fallen += seconds;

            let gain = STAR_FALL_LOUDEST * (*fallen / STAR_FALL).min(1.0);

            wanted.push((sound::STAR_FALLING, number, gain));
        }

        self.falling.retain(|&fallen| fallen < STAR_FALL);

        for star in world.map().objects() {
            if star.name == STARFALL {
                let near = 1.0 - (star.position.distance(ear) / STAR_REACH).min(1.0);

                wanted.push((sound::STAR_IDLE, star.id, near * STAR_LOUDEST));
            }
        }
    }

    /// Makes what plays what is wanted.
    fn settle(&mut self, audio: &mut Audio, wanted: &[Wanted], seconds: f32) {
        self.fading.retain_mut(|(voice, left)| {
            *left -= seconds;

            if *left <= 0.0 {
                audio.stop(*voice);
            }

            *left > 0.0
        });

        let fading = &mut self.fading;

        self.playing.retain(|&(number, which), &mut voice| {
            if wanted
                .iter()
                .any(|&(sound, id, _)| (sound, id) == (number, which))
            {
                return true;
            }

            if number == sound::BONE_LOOP {
                audio.set_gain(number, 0.0, BONE_FALL);
                fading.push((voice, BONE_FALL));
            } else {
                audio.stop(voice);
            }

            false
        });

        for &(number, which, gain) in wanted {
            if let Some(&voice) = self.playing.get(&(number, which)) {
                audio.set_voice(voice, gain);

                continue;
            }

            let volume = audio.volumes().sound;

            // These two rise to the sound volume once more, on top of the group's.
            if number == sound::BONE_LOOP {
                audio.set_gain(number, 0.0, 0.0);
                audio.set_gain(number, volume, BONE_RISE);
            } else if number == sound::LOCOMOTIVE_MOVING {
                audio.set_gain(number, 0.0, 0.0);
                audio.set_gain(number, LOCOMOTIVE_LOUDNESS * volume, LOCOMOTIVE_RISE);
            }

            let pitch = if number == sound::STAR_IDLE {
                STAR_PITCH
            } else {
                1.0
            };

            if let Some(voice) = audio.start_loop(number, gain, pitch) {
                if number == sound::VOID_PORTAL_LOOP {
                    audio.rewind(voice, PORTAL_LOOP_FROM + PORTAL_LOOP, PORTAL_LOOP);
                }

                self.playing.insert((number, which), voice);
            }
        }
    }

    /// Silences every loop, as on leaving a game.
    pub fn stop(&mut self, audio: &mut Audio) {
        for &voice in self.playing.values() {
            audio.stop(voice);
        }

        for &(voice, _) in &self.fading {
            audio.stop(voice);
        }

        self.skill(audio, None);

        *self = Self::default();
    }

    /// The skill grid's two loops, which rise while a skill is held: `held` goes
    /// from 0 to 1.
    pub fn skill(&mut self, audio: &mut Audio, held: Option<f32>) {
        let numbers = [sound::SKILL_LOOP, sound::SKILL_LOOP_RISE];

        for (number, voice) in numbers.into_iter().zip(&mut self.held) {
            let Some(held) = held else {
                if let Some(voice) = voice.take() {
                    audio.stop(voice);
                }

                continue;
            };
            let volume = audio.volumes().sound;

            audio.set_gain(number, held.clamp(0.0, volume), 0.0);

            if number == sound::SKILL_LOOP {
                audio.set_pitch(number, 0.75 + held / 2.0);
            }

            if voice.is_none() {
                *voice = audio.start_loop(number, 1.0, 1.0);
            }
        }
    }
}
