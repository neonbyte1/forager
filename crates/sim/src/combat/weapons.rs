//! What players hurt with: sword, bow, rods, bombs and what buffs add.

use std::collections::BTreeMap;

use glam::Vec2;

use super::{Beam, BeamKind, Blow, Impact, Shot, ShotKind, Species, Weapon, ai};
use crate::gear::Tool;
use crate::helpers::blocked;
use crate::map::Area;
use crate::stats::skill;
use crate::vitals::buff;
use crate::{Command, PlayerId, TILE, World, gather, registry, vec2};

/// How far from what is aimed at a pickaxe still hits an enemy.
const AIM_SLACK: f32 = 16.0;
const ARROW: &str = "Forager.arrow";
pub(crate) const BOMB: &str = "Forager.bomb";
const QUIVER: &str = "Forager.Quiver";
const SCEPTER: &str = "Forager.MagicScepter";
/// Damage by tier, starting with none crafted.
const SWORD_DAMAGE: [f32; 9] = [1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.0];
const BOW_DAMAGE: [f32; 9] = [1.0, 3.0, 4.0, 5.0, 6.0, 6.0, 7.0, 8.0, 9.0];
const ROD_DAMAGE: f32 = 1.0;
/// Damage with nothing in hand.
const BARE_DAMAGE: f32 = 0.1;
const SWORD_ENERGY: f32 = 0.25;
const BOW_ENERGY: f32 = 0.35;
const BOMB_ENERGY: f32 = 0.35;
/// How far towards the aim the sword's box sits, and half its size.
const SWORD_REACH: f32 = 16.0;
const SWORD_HALF: Vec2 = vec2(24.0, 16.0);
const CRYSTAL_SWORD: u8 = 4;
const VOID_SWORD: u8 = 6;
const DEMON_PICKAXE: u8 = 5;
const PERK_PERCENT: u32 = 30;
const FREEZE_TICKS: u16 = 240;
const BURN_TICKS: u16 = 300;
/// Ticks of drawing before an arrow flies, and of rest after.
const DRAW_TICKS: u16 = 30;
const BOW_REST: u16 = 60;
const ARROW_SPEED: f32 = 6.0;
/// Degrees off the aim of the extra arrows of the archery skill.
const ARROW_SPREAD: f32 = 15.0;
/// Ticks every rod rests after a use, and starts with.
pub(crate) const ROD_REST: u16 = 180;
const SCEPTER_ICE: u16 = 90;
const ICE_ENERGY: f32 = 0.35;
const FIRE_ENERGY: f32 = 0.35;
const NECRO_ENERGY: f32 = 0.75;
const ICE_SPEED: f32 = 5.0;
const BLIZZARD_BOLTS: u8 = 7;
const BLIZZARD_SPREAD: u32 = 60;
/// Speed of a blizzard's bolts in tenths of a pixel per tick.
const BLIZZARD_SPEED: (u32, u32) = (50, 70);
const METEOR_SPREAD: f32 = 15.0;
/// Ticks of thunder a full rod holds.
pub(crate) const CHARGE: u16 = 180;
/// The beam takes this share of all energy every tick.
const THUNDER_ENERGY_SHARE: f32 = 1.0 / 5000.0;
/// How far the beam reaches. Guessed.
const THUNDER_REACH: f32 = 160.0;
const THUNDER_DAMAGE: f32 = 0.15;
const THUNDER_BOSS_DAMAGE: f32 = 0.3;
const THUNDER_TOMB_BOSS_DAMAGE: f32 = 0.2;
const THUNDER_OBJECT_DAMAGE: f32 = 0.1;
const BEAM_TICKS: u16 = 2;
/// Percent chance per tick that a dragonheart spits a fireball.
const DRAGON_PERCENT: u32 = 1;
/// Ticks between two arcs of the thunderbound, and how far they reach. Guessed.
const LIGHTNING_TICKS: u16 = 60;
const LIGHTNING_REACH: f32 = 80.0;
const LIGHTNING_SHOWN: u16 = 10;
const VENOM_SPEED: f32 = 4.0;
const VENOM_ANGLES: [f32; 4] = [-30.0, -15.0, 0.0, 15.0];
const VENOM_DAMAGE: f32 = 0.0;
/// Ticks a summoned skeleton stays, how far it looks, walks and reaches. Guessed.
const ALLY_TICKS: u16 = 1200;
const ALLY_SIGHT: f32 = 160.0;
const ALLY_SPEED: f32 = 0.8;
const ALLY_REACH: f32 = 16.0;
const ALLY_REST: u16 = 60;
const ALLY_BIG_PERCENT: u32 = 15;
const DEATH_ROD_ALLIES: u8 = 3;
const ALLY_EXTENT: Area = Area {
    min: vec2(-4.0, -6.0),
    max: vec2(4.0, 2.0),
};

/// The four rods; the number is also where a fighter keeps the rod's rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RodKind {
    Thunder,
    Ice,
    Fire,
    Necro,
}

impl RodKind {
    pub const ALL: [Self; 4] = [Self::Thunder, Self::Ice, Self::Fire, Self::Necro];

    pub const fn category(self) -> &'static str {
        match self {
            Self::Thunder => "Forager.ThunderRod",
            Self::Ice => "Forager.IceRod",
            Self::Fire => "Forager.FireRod",
            Self::Necro => "Forager.NecroRod",
        }
    }

    /// The crafted upgrade of the rod.
    pub(crate) const fn upgrade(self) -> &'static str {
        match self {
            Self::Thunder => "Forager.stormrod",
            Self::Ice => "Forager.blizzardrod",
            Self::Fire => "Forager.meteorrod",
            Self::Necro => "Forager.deathrod",
        }
    }
}

/// What of a player fights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fighter {
    pub hp: u8,
    /// Ticks nothing can hurt.
    pub safe: u16,
    /// Ticks the player cannot move.
    pub frozen: u16,
    /// A roll starts with the next step, this way if one was given.
    pub(crate) rolling: bool,
    pub(crate) roll_way: Option<Vec2>,
    /// Ticks until a dead player is back; zero while alive.
    pub dead: u16,
    /// Ticks the bow has been drawn.
    pub draw: u16,
    /// Sits in a minecart, which does the moving.
    pub riding: bool,
    /// Ticks of thunder left in the rod.
    pub charge: u16,
    pub(crate) roll_rest: u16,
    aim: Vec2,
    pub(crate) rest: [u16; 4],
    pub(crate) bow_rest: u16,
    arc_wait: u16,
}

impl Default for Fighter {
    fn default() -> Self {
        Self {
            hp: 0,
            safe: 0,
            frozen: 0,
            rolling: false,
            roll_way: None,
            dead: 0,
            draw: 0,
            riding: false,
            charge: CHARGE,
            roll_rest: 0,
            aim: Vec2::ZERO,
            rest: [ROD_REST; 4],
            bow_rest: 0,
            arc_wait: 0,
        }
    }
}

/// A skeleton raised by a necro rod.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ally {
    pub position: Vec2,
    pub facing_left: bool,
    pub big: bool,
    /// Ticks until it crumbles.
    pub ticks: u16,
    owner: Option<PlayerId>,
    damage: f32,
    rest: u16,
}

impl Ally {
    /// An ally as a mirror sees it.
    pub const fn seen(position: Vec2, facing_left: bool, big: bool, ticks: u16) -> Self {
        Self {
            position,
            facing_left,
            big,
            ticks,
            owner: None,
            damage: 0.0,
            rest: 0,
        }
    }
}

impl World {
    /// Damage of a blow with a weapon of `base` damage.
    pub(crate) fn power(&self, base: f32) -> f32 {
        let strength = if self.character.has(skill::STRENGTH) {
            1.0
        } else {
            0.0
        };
        let enraged = if self.has_buff(buff::ENRAGED) {
            1.0
        } else {
            0.0
        };

        base + self.character.wrath + strength + enraged
    }

    /// What a blow of a player does now, by what they have in hand.
    pub(crate) fn damage_of(&self, id: PlayerId) -> f32 {
        let held = self
            .players
            .get(&id)
            .and_then(|player| self.held_item(player.position, player.selected));

        self.power(held.map_or(BARE_DAMAGE, |item| {
            registry::item_of(item).map_or(BARE_DAMAGE, |item| item.damage)
        }))
    }

    fn towards(from: Vec2, aim: Vec2) -> Vec2 {
        let way = (aim - from).normalize_or_zero();

        if way == Vec2::ZERO { Vec2::X } else { way }
    }

    /// One swing of a sword or of the obliterator: everything in front is hit once.
    pub(crate) fn slash(&mut self, id: PlayerId, from: Vec2, aim: Vec2, tool: Tool) {
        let (weapon, tier) = match tool {
            Tool::Sword(tier) => (Weapon::Sword(tier), tier),
            Tool::Obliterator => (Weapon::Obliterator, 0),
            _ => return,
        };
        let way = Self::towards(from, aim);
        let middle = from + way * SWORD_REACH;
        let area = Area {
            min: middle - SWORD_HALF,
            max: middle + SWORD_HALF,
        };
        let damage = self.power(SWORD_DAMAGE[usize::from(tier).min(SWORD_DAMAGE.len() - 1)]);
        let blow = Blow {
            weapon,
            by: Some(id),
        };

        self.tire_of(id, SWORD_ENERGY);
        self.arena.impacts.push(Impact::Sword { area, from });

        for index in 0..self.arena.scene.enemies.len() {
            let enemy = &self.arena.scene.enemies[index];

            if !enemy.area().overlaps(area) {
                continue;
            }

            if tier >= CRYSTAL_SWORD
                && enemy.species != Species::Spikes
                && self.rng.percent(PERK_PERCENT)
            {
                self.arena.scene.enemies[index].frozen = FREEZE_TICKS;
            }

            self.damage_enemy(index, damage, blow);
        }

        let struck: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| gather::breakable(object) && object.area().overlaps(area))
            .map(|object| object.id)
            .collect();

        for object in struck {
            if let Some(index) = self.map.objects().iter().position(|o| o.id == object) {
                let force = if weapon == Weapon::Obliterator {
                    f32::MAX
                } else {
                    damage
                };

                self.damage_object(index, force, true);
            }
        }

        if weapon == Weapon::Obliterator {
            self.obliterate_puzzles(area);
        }

        if tier >= VOID_SWORD && self.rng.percent(PERK_PERCENT) {
            self.fireball(from, way, damage, blow);
        }

        self.spit_venom(id, from, way);
    }

    /// A pickaxe swing at an enemy. Says whether there was one to hit.
    pub(crate) fn strike_enemy_with_pickaxe(
        &mut self,
        id: PlayerId,
        from: Vec2,
        aim: Vec2,
        tier: u8,
        damage: f32,
    ) -> bool {
        let Some(index) = self
            .arena
            .scene
            .enemies
            .iter()
            .enumerate()
            .filter(|(_, enemy)| enemy.area().distance(from) <= crate::REACH)
            .map(|(index, enemy)| (index, enemy.area().distance(aim)))
            .filter(|&(_, distance)| distance <= AIM_SLACK)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| index)
        else {
            return false;
        };

        let enemy = &mut self.arena.scene.enemies[index];

        if tier >= DEMON_PICKAXE {
            enemy.burning = BURN_TICKS;
        }

        let blow = Blow {
            weapon: Weapon::Pickaxe(tier),
            by: Some(id),
        };

        self.damage_enemy(index, damage, blow);
        self.spit_venom(id, from, Self::towards(from, aim));

        true
    }

    /// The venomous throw bolts with every swing that lands.
    pub(crate) fn spit_venom(&mut self, id: PlayerId, from: Vec2, way: Vec2) {
        if !self.has_buff(buff::VENOMOUS) {
            return;
        }

        for degrees in VENOM_ANGLES {
            let turned = Vec2::from_angle(degrees.to_radians()).rotate(way);

            self.arena.scene.shots.push(Shot::friendly(
                ShotKind::Venom,
                from,
                turned * VENOM_SPEED,
                VENOM_DAMAGE,
                Blow {
                    weapon: Weapon::Other,
                    by: Some(id),
                },
            ));
        }
    }

    pub(crate) fn fireball(&mut self, from: Vec2, way: Vec2, damage: f32, blow: Blow) {
        // Out from under the thrower, whom its blast would catch.
        let start = from + way * TILE;

        self.arena.scene.shots.push(Shot::friendly(
            ShotKind::Fireball,
            start,
            way * ShotKind::FIRE_START,
            damage,
            blow,
        ));
    }

    /// Puts a bomb down where the player stands.
    pub(crate) fn drop_bomb(&mut self, id: PlayerId) {
        let Some(position) = self.players.get(&id).map(|player| player.position) else {
            return;
        };

        if !self.use_up(BOMB) {
            return;
        }

        let damage = self.power(1.0) * 2.0;

        self.tire_of(id, BOMB_ENERGY);
        self.place_bomb(position, damage, id);
        self.report_inventory();
    }

    /// Bows, rods and buffs, which follow the button and not the swing.
    pub(super) fn wield(&mut self, commands: &BTreeMap<PlayerId, Command>) {
        let holding: Vec<(PlayerId, Vec2, Tool, Option<Vec2>)> = self
            .players
            .iter()
            .filter(|(_, player)| player.fighter.dead == 0)
            .map(|(&id, player)| {
                let aim = commands
                    .get(&id)
                    .and_then(|command| command.swing)
                    .filter(|_| player.fighter.frozen == 0);

                (
                    id,
                    player.position,
                    self.tool_for(player.position, player.selected),
                    aim,
                )
            })
            .collect();

        for (id, from, tool, aim) in holding {
            let mut thundering = false;

            if let Some(aim) = aim
                && let Some(player) = self.players.get_mut(&id)
                && matches!(tool, Tool::Bow(_) | Tool::Rod(..))
            {
                player.fighter.aim = aim;
                player.facing_left = aim.x < from.x;
            }

            match tool {
                Tool::Bow(tier) => self.draw_bow(id, tier, aim.is_some()),
                Tool::Rod(kind, upgraded) => {
                    if let Some(aim) = aim {
                        thundering = kind == RodKind::Thunder && self.thunder(id, from, aim);

                        if kind != RodKind::Thunder {
                            self.cast(id, from, aim, kind, upgraded);
                        }
                    }
                }
                _ => {}
            }

            if let Some(player) = self.players.get_mut(&id) {
                if !matches!(tool, Tool::Bow(_)) {
                    player.fighter.draw = 0;
                }

                if !thundering {
                    player.fighter.charge = (player.fighter.charge + 1).min(CHARGE);
                }
            }

            self.simmer(id, from);
        }
    }

    /// The bow is drawn while the button is held and shoots when it is let go.
    fn draw_bow(&mut self, id: PlayerId, tier: u8, held: bool) {
        let quiver = self.worn(QUIVER).is_some();
        let stocked = quiver || self.stock(ARROW) > 0;
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        let fighter = &mut player.fighter;

        if held {
            if fighter.bow_rest == 0 && stocked {
                fighter.draw = fighter.draw.saturating_add(1);
            }

            return;
        }

        let drawn = std::mem::take(&mut fighter.draw);

        if drawn < DRAW_TICKS || !stocked {
            return;
        }

        fighter.bow_rest = BOW_REST;

        let (from, aim) = (player.position, fighter.aim);

        if !quiver {
            self.use_up(ARROW);
            self.report_inventory();
        }

        self.tire_of(id, BOW_ENERGY);
        self.loose(id, tier, from, Self::towards(from, aim));
    }

    fn loose(&mut self, id: PlayerId, tier: u8, from: Vec2, way: Vec2) {
        let damage = self.power(BOW_DAMAGE[usize::from(tier).min(BOW_DAMAGE.len() - 1)]);
        let spread: &[f32] = if self.character.has(skill::ARCHERY) {
            &[0.0, ARROW_SPREAD, -ARROW_SPREAD]
        } else {
            &[0.0]
        };
        let blow = Blow {
            weapon: Weapon::Bow(tier),
            by: Some(id),
        };

        for &degrees in spread {
            let turned = Vec2::from_angle(degrees.to_radians()).rotate(way);

            self.arena.scene.shots.push(Shot::friendly(
                ShotKind::Arrow,
                from,
                turned * ARROW_SPEED,
                damage,
                blow,
            ));
        }
    }

    /// The thunder rod's beam. Says whether it shone.
    fn thunder(&mut self, id: PlayerId, from: Vec2, aim: Vec2) -> bool {
        let Some(player) = self.players.get_mut(&id) else {
            return false;
        };

        if player.fighter.charge == 0 || player.fighter.rest[RodKind::Thunder as usize] > 0 {
            // An empty rod has to fill up again before it shines.
            if player.fighter.charge == 0 {
                player.fighter.rest[RodKind::Thunder as usize] = ROD_REST;
            }

            return false;
        }

        player.fighter.charge -= 1;

        let way = Self::towards(from, aim);
        let to = self.beam_end(from, way, THUNDER_REACH);
        let blow = Blow {
            weapon: Weapon::Rod(RodKind::Thunder),
            by: Some(id),
        };

        self.drain(id, self.vitals.max_energy * THUNDER_ENERGY_SHARE);

        for index in 0..self.arena.scene.enemies.len() {
            let enemy = &self.arena.scene.enemies[index];

            if ai::crosses(enemy.area(), from, to) {
                let damage = match enemy.species {
                    Species::ThunderBoss => THUNDER_TOMB_BOSS_DAMAGE,
                    species if species.is_boss() => THUNDER_BOSS_DAMAGE,
                    _ => THUNDER_DAMAGE,
                };

                self.damage_enemy(index, damage, blow);
            }
        }

        let struck: Vec<u32> = self
            .map
            .objects()
            .iter()
            .filter(|object| gather::breakable(object) && ai::crosses(object.area(), from, to))
            .map(|object| object.id)
            .collect();

        for object in struck {
            self.wear_down(object, THUNDER_OBJECT_DAMAGE);
        }

        self.arena.scene.beams.push(Beam {
            kind: BeamKind::Thunder,
            from,
            to,
            ticks: BEAM_TICKS,
        });
        self.arena.impacts.push(Impact::Beam { from, to });

        true
    }

    /// An ice, fire or necro rod, once it has rested.
    fn cast(&mut self, id: PlayerId, from: Vec2, aim: Vec2, kind: RodKind, upgraded: bool) {
        let scepter = self.worn(SCEPTER).is_some();
        let swing = self.character.attack_ticks as u16;
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        let rest = &mut player.fighter.rest[kind as usize];

        if *rest > 0 {
            return;
        }

        *rest = match (kind, scepter) {
            (RodKind::Ice, true) => ROD_REST - SCEPTER_ICE,
            // The scepter takes a fire rod's whole rest, leaving the swing.
            (RodKind::Fire, true) => swing,
            _ => ROD_REST,
        };

        let way = Self::towards(from, aim);
        let damage = self.power(ROD_DAMAGE);
        let blow = Blow {
            weapon: Weapon::Rod(kind),
            by: Some(id),
        };

        match kind {
            RodKind::Ice => {
                self.tire_of(id, ICE_ENERGY);
                self.arena.scene.shots.push(Shot::friendly(
                    ShotKind::IceBolt,
                    from,
                    way * ICE_SPEED,
                    damage,
                    blow,
                ));

                for _ in 0..if upgraded { BLIZZARD_BOLTS } else { 0 } {
                    let turn =
                        self.rng.range(0, BLIZZARD_SPREAD) as f32 - BLIZZARD_SPREAD as f32 * 0.5;
                    let speed = self.rng.range(BLIZZARD_SPEED.0, BLIZZARD_SPEED.1) as f32 / 10.0;
                    let turned = Vec2::from_angle(turn.to_radians()).rotate(way);

                    self.arena.scene.shots.push(Shot::friendly(
                        ShotKind::IceBolt,
                        from,
                        turned * speed,
                        damage,
                        blow,
                    ));
                }
            }
            RodKind::Fire => {
                self.tire_of(id, FIRE_ENERGY);

                let spread: &[f32] = if upgraded {
                    &[0.0, METEOR_SPREAD, -METEOR_SPREAD]
                } else {
                    &[0.0]
                };

                for &degrees in spread {
                    let turned = Vec2::from_angle(degrees.to_radians()).rotate(way);

                    self.fireball(from, turned, damage, blow);
                }
            }
            RodKind::Necro => {
                self.tire_of(id, NECRO_ENERGY);

                for _ in 0..if upgraded { DEATH_ROD_ALLIES } else { 1 } {
                    let offset = vec2(
                        self.rng.range(0, 2 * TILE as u32) as f32,
                        self.rng.range(0, 2 * TILE as u32) as f32,
                    ) - Vec2::splat(TILE);
                    let at = blocked(&self.map, ALLY_EXTENT, from, from + offset);
                    let big = self.rng.percent(ALLY_BIG_PERCENT);

                    self.arena.scene.allies.push(Ally {
                        big,
                        owner: Some(id),
                        damage: if big { damage * 2.0 } else { damage },
                        ..Ally::seen(at, false, big, ALLY_TICKS)
                    });
                }
            }
            RodKind::Thunder => {}
        }
    }

    /// What buffs do around a player all the time.
    fn simmer(&mut self, id: PlayerId, from: Vec2) {
        if self.has_buff(buff::DRAGONHEART) && self.rng.percent(DRAGON_PERCENT) {
            let turn = (self.rng.range(0, 359) as f32).to_radians();
            let damage = self.power(ROD_DAMAGE);
            let blow = Blow {
                weapon: Weapon::Other,
                by: Some(id),
            };

            self.fireball(from, Vec2::from_angle(turn), damage, blow);
        }

        if !self.has_buff(buff::THUNDERBOUND) {
            return;
        }

        let Some(player) = self.players.get_mut(&id) else {
            return;
        };

        player.fighter.arc_wait = player.fighter.arc_wait.saturating_sub(1);

        if player.fighter.arc_wait > 0 {
            return;
        }

        let Some((index, to)) = self
            .arena
            .scene
            .enemies
            .iter()
            .enumerate()
            .filter(|(_, enemy)| enemy.alive())
            .map(|(index, enemy)| (index, enemy.centre()))
            .filter(|(_, centre)| centre.distance(from) <= LIGHTNING_REACH)
            .min_by(|a, b| a.1.distance(from).total_cmp(&b.1.distance(from)))
        else {
            return;
        };

        player.fighter.arc_wait = LIGHTNING_TICKS;

        let damage = self.power(ROD_DAMAGE);
        let blow = Blow {
            weapon: Weapon::Other,
            by: Some(id),
        };

        self.damage_enemy(index, damage, blow);
        self.arena.scene.beams.push(Beam {
            kind: BeamKind::Lightning,
            from,
            to,
            ticks: LIGHTNING_SHOWN,
        });
    }

    /// Summoned skeletons go for the nearest enemy, else stay by their owner.
    pub(super) fn run_allies(&mut self) {
        let mut allies = std::mem::take(&mut self.arena.scene.allies);

        allies.retain_mut(|ally| {
            ally.ticks = ally.ticks.saturating_sub(1);
            ally.rest = ally.rest.saturating_sub(1);

            let foe = self
                .arena
                .scene
                .enemies
                .iter()
                .enumerate()
                .filter(|(_, enemy)| enemy.alive() && enemy.species != Species::Spikes)
                .map(|(index, enemy)| (index, enemy.position))
                .filter(|(_, at)| at.distance(ally.position) <= ALLY_SIGHT)
                .min_by(|a, b| {
                    a.1.distance(ally.position)
                        .total_cmp(&b.1.distance(ally.position))
                });
            let goal = foe.map(|(_, at)| at).or_else(|| {
                let owner = self.players.get(&ally.owner?)?;

                Some(owner.position).filter(|at| at.distance(ally.position) > TILE * 1.5)
            });

            if let Some(goal) = goal {
                let away = goal - ally.position;

                if away.length() > ALLY_REACH {
                    let from = ally.position;
                    let to = from + away.normalize() * ALLY_SPEED;

                    ally.position = blocked(&self.map, ALLY_EXTENT, from, to);
                    ally.facing_left = away.x < 0.0;
                }
            }

            if let Some((index, at)) = foe
                && ally.rest == 0
                && at.distance(ally.position) <= ALLY_REACH + TILE * 0.5
            {
                ally.rest = ALLY_REST;

                let blow = Blow {
                    weapon: Weapon::Other,
                    by: ally.owner,
                };

                self.damage_enemy(index, ally.damage, blow);
            }

            ally.ticks > 0
        });
        self.arena.scene.allies = allies;
    }
}
