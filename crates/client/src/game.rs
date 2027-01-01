//! Draws a running session and reads its input. The animation speed is our own guess:
//! the original is compiled into `Forager.exe`, not stored in the data file.

use anyhow::Result;
use forager_assets::Assets;
use forager_sim::{
    Command, Drop, Enemy, Map, Object, PICKAXE, SHRINE, Station, TILE, Tool, World, dig_size,
    offered, tends, usable,
};
use macroquad::prelude::*;

use crate::boon_panel::BoonPanel;
use crate::clipboard::Clipboard;
use crate::combat::Combat;
use crate::craft_panel::Panel;
use crate::effects::Effects;
use crate::font::Font;
use crate::held::Held;
use crate::hud::Icons;
use crate::machines::Machines;
use crate::marks::Marks;
use crate::scenery::Scenery;
use crate::session::{Session, Shown};
use crate::sights::Sights;
use crate::socket_panel::SocketPanel;
use crate::sprite::Animation;
use crate::status::Status;

const SCALE: f32 = 4.0;
const FRAMES_PER_SECOND: f32 = 10.0;
const IDLE_SPRITE: &str = "sprPlayerIdle";
const WALK_SPRITE: &str = "sprPlayerWalk";
const GRASS: Color = Color::from_rgba(72, 140, 80, 255);
const SHARED_HELP: &str =
    "P1: WASD+Space  P2: arrows+Enter, , .  Shift: roll  E: use  R: droid  Esc: menu";
const SINGLE_HELP: &str =
    "WASD: move  Space/click: tool  Shift: roll  1-0: hotbar  E: use  R: droid  Esc: menu";
/// Ticks before the world would revive a lone player at which the game is over.
const GAME_OVER_AT: u16 = 30;
const GAME_OVER: &str = "GAME OVER";
const KNOCKED_OUT: &str = "KNOCKED OUT";
const DEATH_SHADE: Color = Color::from_rgba(40, 0, 0, 150);
const DEATH_SCALE: f32 = 4.0;
/// A player who was just hurt is tinted and blinks, this many ticks at a time.
const BLINK_TICKS: u16 = 8;
const HURT_TINT: Color = Color::from_rgba(255, 90, 90, 255);
const FROZEN_TINT: Color = Color::from_rgba(130, 190, 255, 255);
/// The keys of the first places of the hotbar.
const NUMBER_KEYS: [KeyCode; 10] = [
    KeyCode::Key1,
    KeyCode::Key2,
    KeyCode::Key3,
    KeyCode::Key4,
    KeyCode::Key5,
    KeyCode::Key6,
    KeyCode::Key7,
    KeyCode::Key8,
    KeyCode::Key9,
    KeyCode::Key0,
];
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
    Enemy(&'a Enemy),
    Player(&'a Shown),
}

/// How a game was left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    ToMenu,
    /// Died in a dungeon: the save is loaded again.
    Reload,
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
    let scenery = Scenery::load(assets, session.world().map(), session.world().prototypes())?;
    let status = Status::load(assets)?;
    let marks = Marks::load(assets)?;
    let sights = Sights::load(assets)?;
    // The socket or statue the first player is choosing an item for.
    let mut offering: Option<SocketPanel> = None;
    let mut combat = Combat::load(assets)?;
    let mut machines = Machines::load(assets)?;
    // The shrine whose boons are shown to the first player.
    let mut boons: Option<BoonPanel> = None;
    let mut icons = Icons::default();
    // Which way each local player last walked, which is where keys swing.
    let mut headings = [Vec2::X; 2];
    let mut effects = Effects::new(session.world().map().objects());
    let held = Held::load(assets)?;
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
            // Closes the recipes, boons or offerings first.
            if panel.take().is_none() && boons.take().is_none() && offering.take().is_none() {
                break Left::ToMenu;
            }
        }

        if (is_key_pressed(KeyCode::E) || is_mouse_button_pressed(MouseButton::Right))
            && panel.take().is_none()
            && boons.take().is_none()
            && offering.take().is_none()
            && let Some(object) = session.aimed_at(0, aims[0])
        {
            let id = object.id;

            if let Some(job) = &object.job {
                panel = Station::of(&object.name)
                    .map(|kind| Panel::open(id, kind, &job.last, session.world()));
            } else if session.world().takes_offering(object) {
                offering = Some(SocketPanel::new(id));
            } else if usable(object) {
                if object.name == SHRINE && object.upkeep.cooldown == 0 {
                    boons = Some(BoonPanel::new(id));
                }

                session.use_object(0, id);
            }
        }

        if is_key_pressed(KeyCode::R) {
            let structure = panel.as_ref().map(|open| open.station).or_else(|| {
                session
                    .aimed_at(0, aims[0])
                    .filter(|object| tends(object))
                    .map(|object| object.id)
            });

            if let Some(structure) = structure {
                session.toggle_droid(0, structure);
            }
        }

        let shared = session.local_players() > 1;

        if panel.is_none() && boons.is_none() && offering.is_none() {
            hotbar_input(&mut session);

            let rolls: &[&[KeyCode]] = if shared {
                &[&[KeyCode::LeftShift], &[KeyCode::RightShift]]
            } else {
                &[&[KeyCode::LeftShift, KeyCode::RightShift]]
            };

            for (index, keys) in rolls.iter().enumerate() {
                if keys.iter().any(|&key| is_key_pressed(key)) {
                    session.roll(index);
                }
            }
        }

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
                    pointer: mouse.filter(|_| index == 0),
                }
            })
            .collect();

        // While the recipes are open the first player stands still.
        let mut commands = commands;

        if let Some(open) = &mut panel {
            if let Some(order) = open.input(session.world()) {
                session.order(0, order.station, order.item, order.amount);
            }

            if let Some(first) = commands.first_mut() {
                *first = Command::default();
            }
        }

        // Standing still only while there is something to choose from.
        if let Some(open) = &mut boons
            && open.offer(session.world()).is_some()
        {
            if let Some(boon) = open.input(session.world()) {
                session.choose_boon(0, open.shrine, boon);
                boons = None;
            }

            if let Some(first) = commands.first_mut() {
                *first = Command::default();
            }
        }

        if let Some(open) = &mut offering {
            if let Some(item) = open.input(session.world()) {
                session.offer(0, open.socket, item);
                offering = None;
            }

            if let Some(first) = commands.first_mut() {
                *first = Command::default();
            }
        }

        session.update(get_frame_time(), &commands, assets);

        let now = get_time();

        for hit in session.take_hits() {
            effects.hit(hit, session.world().map().objects(), &scenery, now);
        }

        effects.update(session.world().drops().iter().map(|drop| drop.id), now);
        combat.mourn(session.world().enemies(), &mut effects, now);

        let fall = session.fall();

        if let Some(fall) = fall
            && fall.left <= GAME_OVER_AT
        {
            break if fall.in_dungeon {
                Left::Reload
            } else {
                Left::ToMenu
            };
        }

        let world = session.world();
        let map = world.map();
        let players = session.players();

        view = camera(&players, map);

        // Only what is drawn shakes; aiming goes by the steady view.
        let steady = view;

        view.x += effects.quake(now).x;
        view.y += effects.quake(now).y;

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
                world
                    .enemies()
                    .iter()
                    .map(|enemy| (enemy.position.y, Standing::Enemy(enemy))),
            )
            .chain(
                players
                    .iter()
                    .filter(|player| player.dead == 0)
                    .map(|player| (player.position.y, Standing::Player(player))),
            )
            .collect();

        standing.sort_by(|a, b| a.0.total_cmp(&b.0));

        for (_, thing) in standing {
            match thing {
                Standing::Object(object) => {
                    let shift = effects.shake(object.id, now);

                    let working = object.job.as_ref().filter(|job| job.remaining > 0);
                    let frame = working
                        .map(|_| (now * WORKING_FRAMES_PER_SECOND) as u8)
                        .or_else(|| Sights::frame(object, now))
                        .or_else(|| Machines::frame(object, now));

                    match frame {
                        Some(frame) => {
                            let mut lit = object.clone();

                            lit.frame = frame;
                            scenery.draw_object(&lit, shift, view, SCALE);
                        }
                        None => {
                            let turned = scenery.animation(object).is_some_and(|animation| {
                                Machines::draw(object, animation, shift, view, SCALE)
                            });

                            if !turned {
                                scenery.draw_object(object, shift, view, SCALE);
                            }
                        }
                    }

                    sights.draw_over(object, view, SCALE, now);
                    machines.draw_over(object, view, SCALE, now);
                }
                Standing::Drop(drop) => {
                    let lifted = drop.position - vec2(0.0, effects.hop(drop.id, now));

                    icons.draw(assets, &drop.item, lifted - view.point(), SCALE);
                }
                Standing::Enemy(enemy) => combat.draw_enemy(enemy, view, SCALE),
                Standing::Player(player) => {
                    let animation = if player.walking { &walk } else { &idle };

                    animation.draw(
                        (get_time() as f32 * FRAMES_PER_SECOND) as usize,
                        player.position - view.point(),
                        SCALE,
                        player.facing_left,
                        tint(player),
                    );
                    Combat::draw_over_player(
                        player.position,
                        (player.hp, session.world().vitals().max_hp),
                        player.draw,
                        view,
                        SCALE,
                    );

                    let tool = session
                        .world()
                        .held_item(player.position, player.selected)
                        .or_else(|| session.world().worn(PICKAXE));

                    if let Some(tool) = tool.and_then(|item| icons.get(assets, item)) {
                        Held::draw_swing(
                            tool,
                            player.position,
                            (player.swing_left, session.world().swing_seconds()),
                            player.swing_angle,
                            view,
                            SCALE,
                        );
                    }
                }
            }
        }

        combat.draw_scene(world.scene(), view, SCALE);
        effects.draw(&scenery, view, SCALE, now);
        machines.draw_darkness(world, view, SCALE, get_frame_time());
        Sights::draw_night(world, map, view, SCALE, now);
        marks.draw(map, world.droids(), &font, view, SCALE);

        for (index, &aim) in aims.iter().enumerate().take(session.local_players()) {
            match session
                .world()
                .tool_for(session.position(index), session.selected(index))
            {
                Tool::Shovel(tier) => {
                    held.draw_dig_cursor(aim, dig_size(tier), view, SCALE);
                }
                tool => {
                    if let Some(object) = session
                        .aimed_at(index, aim)
                        .filter(|object| tool == Tool::Pickaxe || opens(object))
                    {
                        held.draw_cursor(object, view, SCALE);
                    }
                }
            }
        }

        // What lies in sockets and statues.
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

        let bottom = icons.draw_inventory(assets, world.inventory());

        icons.draw_hotbar(
            assets,
            world,
            (session.position(0), session.selected(0)),
            bottom,
        );

        let mut vitals = *world.vitals();
        let own = players.iter().find(|player| player.local);

        if let Some(own) = own {
            vitals.hp = own.hp;
        }

        status.draw(&vitals, &font);
        machines.draw_card(&font);

        if own.is_some_and(|own| own.dead > 0) {
            let screen = vec2(screen_width(), screen_height());
            let words = if fall.is_some() {
                GAME_OVER
            } else {
                KNOCKED_OUT
            };

            draw_rectangle(0.0, 0.0, screen.x, screen.y, DEATH_SHADE);
            font.draw(words, screen * 0.5, DEATH_SCALE, WHITE);
        }

        if let Some(open) = &panel {
            open.draw(world, &font, &mut icons, assets);
        }

        if let Some(open) = &boons {
            open.draw(world, &status, &font);
        }

        if let Some(open) = &offering {
            open.draw(world, &font, &mut icons, assets);
        }

        view = steady;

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

    if left != Left::Reload {
        session.save()?;
    }

    // So that the key that left the game is not seen by the menu as well.
    next_frame().await;

    Ok(left)
}

/// By number, unless something happens to the player.
fn tint(player: &Shown) -> Color {
    if player.frozen > 0 {
        FROZEN_TINT
    } else if player.safe > 0 && (player.safe / BLINK_TICKS) % 2 == 1 {
        HURT_TINT
    } else {
        TINTS[player.number as usize % TINTS.len()]
    }
}

/// Whether E does something with it.
fn opens(object: &Object) -> bool {
    object.job.is_some() || usable(object)
}

/// Number keys and the wheel for the first player, comma and period for the second.
fn hotbar_input(session: &mut Session) {
    let at = session.position(0);
    let places = |world: &World| world.hotbar(at).count();

    if let Some(slot) = (0..)
        .zip(NUMBER_KEYS)
        .find_map(|(slot, key)| is_key_pressed(key).then_some(slot))
    {
        session.select(0, slot);
    }

    let wheel = mouse_wheel().1;
    let steps = [
        (wheel < 0.0, wheel > 0.0),
        (
            is_key_pressed(KeyCode::Period),
            is_key_pressed(KeyCode::Comma),
        ),
    ];

    for (index, (on, back)) in steps.into_iter().enumerate().take(session.local_players()) {
        if !on && !back {
            continue;
        }

        let count = places(session.world()).min(usize::from(u8::MAX) + 1);

        if count > 0 {
            let now = usize::from(session.selected(index)).min(count - 1);
            let next = if on { now + 1 } else { now + count - 1 } % count;

            session.select(index, next as u8);
        }
    }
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
