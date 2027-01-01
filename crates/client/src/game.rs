use anyhow::Result;
use forager_assets::Assets;
use forager_protocol::MenuAction;
use forager_save::config::{Secret, option};
use forager_sim::{
    Drop, Enemy, GAME_OVER_LEAD, HOP_FROG, MARKET, Object, PICKAXE, SLOT_MACHINE, Sfx, TILE, Tool,
    dig_size, offered, usable,
};
use macroquad::prelude::*;

use self::controls::Hands;
use self::overlays::{draw_death, draw_fps, draw_jobs};
use self::screens::{Screens, sight};
use self::story::{draw_person, end_screen, poor, unharmed};
use crate::atmosphere::Atmosphere;
use crate::audio::ui;
use crate::camera::{self, Camera};
use crate::combat::Combat;
use crate::details::Details;
use crate::effects::Effects;
use crate::font::Font;
use crate::gui::{self, Align, Face, Gui};
use crate::held::Held;
use crate::hotbar::{self, BarMenu};
use crate::hud::{Hud, draw_hearts};
use crate::icons::Icons;
use crate::input::{self, action};
use crate::interact::{VAULT, driving};
use crate::intro::Intro;
use crate::lighting::Lighting;
use crate::living;
use crate::machines::Machines;
use crate::marks::{Looks, Marks};
use crate::options::{ConfigMenu, Outcome};
use crate::panels;
use crate::pinned;
use crate::placement::Lens;
use crate::player_menu::{self, Order, Tab};
use crate::popups::Popups;
use crate::ranges::Ranges;
use crate::scenery::Scenery;
use crate::session::{Hit, Session, Shown};
use crate::sights::Sights;
use crate::skill_grid::SkillGrid;
use crate::soundscape::Soundscape;
use crate::status::Status;
use crate::story::{Costume, FeatList, SignBox, StoryUi, costume::Stance, museum};
use crate::voidland::Voidland;
use crate::{Shell, hear};

pub mod screens;

mod controls;
mod overlays;
mod story;

const FRAMES_PER_SECOND: f32 = 10.0;
/// How strongly the screen flashes as the chest of the Void comes.
const CHEST_FLASH: f32 = 0.4;
const TALKING_ZOOM: f32 = 0.15;
const CLOSEST_TALK: f32 = 0.75;
const FARTHEST_TALK: f32 = 1.0;
const SPIRIT_ORB: &str = "Forager.spiritorb";
/// Seconds from a press on the game over screen until it leaves.
const GAME_OVER_SKIP: f32 = 0.5;
/// A player who was just hurt is tinted and blinks, this many ticks at a time.
const BLINK_TICKS: u16 = 8;
const HURT_TINT: Color = Color::from_rgba(255, 90, 90, 255);
const FROZEN_TINT: Color = Color::from_rgba(130, 190, 255, 255);
/// How long a quake and its rumble last, and those of putting something down.
const SHAKE_SECONDS: f32 = 0.25;
const PLACE_SHAKE_SECONDS: f32 = 0.2;
/// Frames per second of a working station.
const WORKING_FRAMES_PER_SECOND: f64 = 8.0;
/// By player number, so that everybody sees the same colours.
const TINTS: [Color; 4] = [WHITE, PINK, SKYBLUE, GOLD];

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
pub async fn run(assets: &mut Assets, shell: &mut Shell, mut session: Session) -> Result<Left> {
    let mut scenery = Scenery::load(assets, session.world().map(), session.world().prototypes())?;
    let status = Status::load(assets)?;
    let marks = Marks::load(assets)?;
    let sights = Sights::load(assets)?;
    let mut lighting = Lighting::load(assets)?;
    let mut voidland = Voidland::load(assets)?;
    let mut atmosphere = Atmosphere::load(assets)?;
    let mut details = Details::load(assets)?;
    let mut bar_menu = BarMenu::new(assets.toolbar_lock_label());
    let mut combat = Combat::load(assets)?;
    let mut machines = Machines::load(assets)?;
    let mut intro = Intro::default();
    let mut icons = Icons::default();
    let mut effects = Effects::new(session.world().map().objects());
    let held = Held::load(assets)?;
    let font = Font::load(assets)?;
    let mut gui = Gui::new(assets)?;

    shell.speak(&mut gui)?;

    let mut hud = Hud::new(session.world());
    let mut screens = Screens::default();
    let mut soundscape = Soundscape::default();
    let mut camera = Camera::default();
    let mut lens = Lens {
        view: Rect::default(),
        scale: 1.0,
    };
    let mut hands = Hands::default();
    let mut popups = Popups::default();
    let mut story = StoryUi::default();
    let mut costume = Costume::default();
    let finished = session.world().clock().finished();

    session.remember_feats(
        shell.settings.config.total_feats.clamp(0.0, 255.0) as u8,
        shell.settings.secrets.on(Secret::IAmNotAMonster),
    );

    let mut ranges = Ranges::default();
    // The land sign pointed at, which the camera leans to.
    let mut sign = None;

    if let Some(code) = session.code() {
        // The terminal shows it too, if this fails.
        shell.clipboard.set(code);
    }

    // Seconds until a game over screen that was pressed on leaves.
    let mut leaving_in: Option<f32> = None;
    let left = loop {
        if is_quit_requested() {
            break Left::Quit;
        }

        screens.showing = popups.showing();
        screens.talking = [story.talking(0), story.talking(1)];
        session.set_frozen(story.holding());
        shell.frame(
            session.local_players(),
            screens.owner(),
            screens.wants_cursor(),
        );
        hands.act(&mut session, &mut screens);
        hands.watch_mouse();

        let mouse = (hands.mouse_aims && !screens.pointing()).then(|| lens.in_world(gui::mouse()));
        let shown = session.players();
        // A click on the hotbar picks from it and does not swing.
        let on_menu = !screens.pointing() && bar_menu.covers();
        let on_bar = (!screens.pointing())
            .then(|| {
                shown
                    .iter()
                    .find(|player| player.local)
                    .and_then(|player| hotbar::pointed(session.world(), player.position))
            })
            .flatten();

        if let Some(place) = on_bar
            && gui::clicked()
        {
            session.select(0, place);
        }

        let commands = hands.commands(
            &session,
            &screens,
            shell,
            &shown,
            mouse,
            on_bar.is_some() || on_menu,
        );

        // Standing still only while there is something to choose from.
        if let Some(open) = &mut screens.boons
            && open.offer(session.world()).is_some()
        {
            let before = open.selected();

            if let Some(boon) = open.input(session.world()) {
                session.choose_boon(0, open.shrine, boon);
                screens.boons = None;
            } else if open.selected() != before {
                gui.play(ui::MOVE);
            }
        }

        if std::mem::take(&mut screens.dismissed) {
            gui.play(ui::DIALOGUE);
        }

        if let Some(open) = &mut screens.offering {
            let before = open.selected();

            if let Some(item) = open.input(session.world()) {
                session.offer(0, open.socket, item);
                gui.play(ui::SCROLL);
                screens.offering = None;
            } else if open.selected() != before {
                gui.play(ui::TYPING);
            }
        }

        // A spirit orb in hand asks what it is for.
        let first = input::player(0);
        let used_hand = if first.pad {
            first.pressed(action::ATTACK)
        } else {
            gui::clicked()
        };
        let orb = !screens.pointing()
            && on_bar.is_none()
            && !on_menu
            && used_hand
            && session
                .players()
                .iter()
                .find(|player| player.local)
                .and_then(|player| session.world().held_item(player.position, player.selected))
                == Some(SPIRIT_ORB);

        if orb {
            screens.panel = Some(panels::Panel {
                screen: panels::Screen::Orb,
                player: 0,
            });
        }

        let elapsed = get_frame_time();

        session.set_menu_open(screens.pointing());
        session.update(elapsed, &commands, gui.assets);

        let sounds = session.take_sounds();

        if let Some(seconds) = sounds
            .iter()
            .filter_map(|&sfx| shaking(sfx))
            .reduce(f32::max)
        {
            shell.input.vibrate(&shell.settings, 1.0, seconds);
        }

        let chest_came = sounds.contains(&Sfx::VoidChestSpawn);

        soundscape.hear(&mut shell.audio, sounds, &shell.settings.secrets);

        let now = get_time();
        let mut told = session.take_told();
        let ear = session
            .players()
            .iter()
            .find(|player| player.local)
            .map_or(Vec2::ZERO, |player| player.position);
        let weather = shell.settings.flag(option::WEATHER);

        if chest_came {
            atmosphere.flash(CHEST_FLASH);
        }

        if atmosphere.update(session.world(), &mut shell.audio, ear, weather, elapsed) {
            effects.jolt(now);
        }

        if let Some(player) = screens.broke.take() {
            told.push(poor(player));
        }

        if let Some(asked) = story.hear(told, session.world(), &session.players()) {
            screens.panel = Some(panels::Panel {
                screen: panels::Screen::Sign(SignBox::new(asked.sign)),
                player: asked.player,
            });
        }

        let total = f64::from(session.world().feats().total());

        if total > shell.settings.config.total_feats {
            shell.settings.config.total_feats = total;
            shell.settings.keep();
        }

        let numbers = shell.settings.secrets.on(Secret::DamageNumbers);

        details.update(session.world(), numbers, elapsed, now);

        for hit in session.take_hits() {
            if let Hit::Harmed(id, amount) = hit
                && numbers
                && let Some(struck) = session
                    .world()
                    .map()
                    .objects()
                    .iter()
                    .find(|object| object.id == id)
            {
                details.harmed(struck.area().min, amount);
            }

            if hit == Hit::Solved {
                shell.input.vibrate(&shell.settings, 1.0, SHAKE_SECONDS);
            }

            effects.hit(hit, session.world().map().objects(), &scenery, now);
        }

        effects.update(session.world().drops().iter().map(|drop| drop.id), now);
        effects.poison(session.world(), elapsed);
        combat.mourn(session.world().enemies(), &mut effects, now);
        voidland.update(session.world(), now);
        hud.update(
            session.world(),
            screens.menu.is_some(),
            shell.settings.config.text(option::TOAST),
            elapsed,
        );

        let fall = session.fall();

        if fall.is_none() {
            leaving_in = None;
        } else if leaving_in.is_some() || overlays::skipped(input::player(0)) {
            let left = leaving_in.get_or_insert(GAME_OVER_SKIP);

            *left -= elapsed;
        }

        if let Some(fall) = fall
            && (fall.left <= GAME_OVER_LEAD || leaving_in.is_some_and(|left| left <= 0.0))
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
        let indoors = players
            .iter()
            .find(|player| player.local)
            .is_some_and(|player| {
                map.rooms()
                    .iter()
                    .any(|room| room.area.contains(player.position))
            });
        let panned = mouse.filter(|_| shell.settings.flag(option::PAN));
        let mut zoom = camera::zoom_of(shell.settings.config.number(option::ZOOM));

        // `Dialogue` draws closer while it holds.
        if story.holding() {
            zoom = (zoom - TALKING_ZOOM).clamp(CLOSEST_TALK, FARTHEST_TALK);
        }

        let sight = sight(&players, map, &screens, sign, panned, (indoors, zoom));
        let (view, scale) = camera.follow(&sight, map, elapsed);

        // Only what is drawn shakes; aiming goes by the steady view.
        lens = Lens { view, scale };

        let mut view = view;

        if shell.settings.flag(option::SHAKE) {
            view.x += effects.quake(now).x;
            view.y += effects.quake(now).y;
        }

        scenery.rainbows_forever = shell.settings.secrets.on(Secret::RainbowsForever);
        scenery.draw_ground(map, view, scale);

        let quiz = story.quizzed(world);
        // The trivia's wash lies over everything but the frog and the players.
        let mut wash = Some(quiz);
        let raised = quiz || atmosphere.washing();

        details.draw_leaving(&scenery, view, scale);

        let see_through = shell.settings.secrets.on(Secret::TransparentBuildings);
        let dancing = story.dancing();
        let friend = shell.settings.secrets.value(Secret::PickAFriend);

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

        let above = |thing: &Standing<'_>| {
            raised
                && match thing {
                    Standing::Object(object) => object.name == HOP_FROG,
                    Standing::Player(_) => true,
                    _ => false,
                }
        };

        standing.sort_by(|a, b| above(&a.1).cmp(&above(&b.1)).then(a.0.total_cmp(&b.0)));

        for (_, thing) in standing {
            if above(&thing)
                && let Some(quiz) = wash.take()
            {
                atmosphere.draw_wash(quiz, elapsed);
            }

            match thing {
                Standing::Object(object) => {
                    if voidland.draw_object(&scenery, object, view, scale, now)
                        || details.draw_pet(object, friend, view, scale, now)
                    {
                        continue;
                    }

                    let mut shift = effects.shake(object.id, now);

                    if shell.settings.flag(option::FLOATING) && floats(object) {
                        // `Wave(0, 2, 1.5, x / 128)`.
                        let phase = f64::from(object.position.x / 128.0);
                        let turn = (now / 1.5 + phase).fract() * std::f64::consts::TAU;

                        shift.y += 1.0 + turn.sin() as f32;
                    }

                    if let Some(lift) = museum::lift(world, object) {
                        shift.y += lift;
                    }

                    let alpha = story
                        .looks
                        .alpha(object, world, &players, see_through, elapsed);

                    if draw_person(
                        &mut scenery,
                        gui.assets,
                        (object, alpha, dancing == Some(object.id)),
                        (world, &story),
                        (shift, view, scale, now),
                    ) {
                        continue;
                    }

                    let working = object.job.as_ref().filter(|job| job.remaining > 0);
                    let frame = working
                        .map(|_| (now * WORKING_FRAMES_PER_SECOND) as u8)
                        .or_else(|| Sights::frame(object, now))
                        .or_else(|| Machines::frame(object, now));

                    match frame {
                        Some(frame) => {
                            let mut lit = object.clone();

                            lit.frame = frame;
                            scenery.draw_object(&lit, shift, view, scale);
                        }
                        None => {
                            let turned = scenery.animation(object).is_some_and(|animation| {
                                Machines::draw(object, animation, shift, view, scale)
                            });

                            if !turned {
                                scenery.draw_object(object, shift, view, scale);
                            }
                        }
                    }

                    sights.draw_over(object, view, scale, now);
                    machines.draw_over(object, view, scale, now);
                    details.draw_over(&mut gui, object, view, scale);
                }
                Standing::Drop(drop) => {
                    let lifted = drop.position - vec2(0.0, effects.hop(drop.id, now));

                    icons.draw(gui.assets, &drop.item, lifted - view.point(), scale);
                }
                Standing::Enemy(enemy) => {
                    combat.draw_enemy(enemy, view, scale, scenery.rainbows_forever)
                }
                // Whoever drives a train is inside it.
                Standing::Player(player) if driving(map, player) => {}
                Standing::Player(player) => {
                    costume.draw(
                        gui.assets,
                        world.outfit().worn,
                        Stance {
                            walking: player.walking,
                            frame: (get_time() as f32 * FRAMES_PER_SECOND) as usize,
                            at: player.position - view.point(),
                            scale,
                            flipped: player.facing_left,
                        },
                        tint(player),
                        unharmed(player),
                    );
                    Combat::draw_over_player(
                        player.position,
                        (player.hp, world.vitals().max_hp),
                        player.draw,
                        view,
                        scale,
                    );

                    let tool = world
                        .held_item(player.position, player.selected)
                        .or_else(|| world.worn(PICKAXE));

                    if let Some(tool) = tool.and_then(|item| icons.get(gui.assets, item)) {
                        Held::draw_swing(
                            tool,
                            player.position,
                            (player.swing_left, world.swing_seconds()),
                            player.swing_angle,
                            view,
                            scale,
                        );
                    }
                }
            }
        }

        if let Some(quiz) = wash {
            atmosphere.draw_wash(quiz, elapsed);
        }

        combat.draw_scene(world.scene(), view, scale);
        atmosphere.draw(world, view, scale, weather);
        living::draw(world, &mut icons, gui.assets, &font, view, scale);
        details.draw_smoke(view, scale);
        effects.draw(&scenery, view, scale, now);
        machines.draw_darkness(world, &mut intro, view, scale, elapsed);

        if !atmosphere.washing() {
            lighting.draw(gui.assets, world, &players, view, scale);
        }

        let looks = Looks {
            generic: shell.settings.secrets.on(Secret::GenericDroids),
            baby: shell.settings.secrets.on(Secret::BabyDroids),
        };

        marks.draw(map, world.droids(), looks, &font, view, scale);

        let places: Vec<Vec2> = players
            .iter()
            .filter(|player| player.local)
            .map(|player| player.position)
            .collect();

        voidland.draw_arrows(world, &places, view, scale, now);

        let seeking = shell.settings.secrets.on(Secret::TheSeeker);

        voidland.draw_pointers(world, &places, seeking, view, scale, now);

        for (index, (&aim, &at)) in hands.aims.iter().zip(&places).enumerate() {
            if screens.busy(index) {
                continue;
            }

            if let Some(held) = world.held_item(at, session.selected(index)) {
                living::draw_seed(world, &scenery, (at, aim), held, view, scale);
            }

            match world.tool_for(at, session.selected(index)) {
                Tool::Shovel(tier) => {
                    held.draw_dig_cursor(aim, dig_size(tier), view, scale);
                }
                tool => {
                    if let Some(object) = session
                        .aimed_at(index, aim)
                        .filter(|object| tool == Tool::Pickaxe || opens(object))
                    {
                        held.draw_cursor(object, view, scale);
                    }
                }
            }
        }

        // What lies in sockets and statues.
        for object in map.objects() {
            if let Some(item) = offered(object) {
                let on_top = vec2(object.position.x, object.position.y - TILE);

                icons.draw(gui.assets, item, on_top - view.point(), scale);
            }
        }

        let shaken = Lens { view, scale };

        ranges.draw(
            &mut gui,
            (map, &places),
            screens.placing.as_ref().map(|(placement, _)| placement),
            shaken,
            shell.settings.config.text(option::RANGES),
            elapsed,
        );
        draw_jobs(&mut gui, &shell.strings, map, shaken);
        museum::showcases(&mut gui, world, shaken);

        for object in map.objects().iter().filter(|o| o.name == "objMuseum") {
            museum::glow(&mut gui, world, object, shaken);
        }

        story
            .looks
            .overlays(&mut gui, &shell.strings, world, shaken, story.holding());

        let own_at = places.first().copied();

        popups.watch(
            world,
            own_at,
            own_at.map_or_else(|| gui::size() * 0.5, |at| shaken.on_screen(at)),
            shell.settings.flag(option::EXPERIENCE),
        );
        popups.draw_experience(&mut gui, |at| shaken.on_screen(at), shaken.zoom(), elapsed);
        details.draw_top(&mut gui, shaken);

        let mut orders = Vec::new();
        // Who the orders of this frame come from.
        let mut by = 0;

        if let Some(&(_, player)) = screens.placing.as_ref() {
            by = player;

            let (pointer, confirmed) = hands.place(player, lens);

            if let Some((placement, _)) = &mut screens.placing {
                placement.aim(pointer, elapsed);
                placement.draw(&mut gui, world, lens);

                if confirmed {
                    orders.extend(placement.confirm(&mut gui, world));
                }
            }
        } else {
            hands.drop_ghost();
        }

        sign = None;

        if screens.placing.is_none()
            && let Some(menu) = &screens.menu
            && menu.tab == Tab::Land
        {
            by = menu.player;

            let standing: Vec<Vec2> = players.iter().map(|player| player.position).collect();

            sign = player_menu::signs(
                &mut gui,
                &shell.strings,
                world,
                &standing,
                lens,
                &mut orders,
            );
        }

        let own = players.iter().find(|player| player.local);
        let hp = own.map_or(world.vitals().hp, |own| own.hp);
        let preview = screens
            .menu
            .as_ref()
            .and_then(|menu| menu.energy_preview(world));

        if shell.settings.flag(option::FLASH) {
            atmosphere.draw_flash();
        }

        hud.draw(&mut gui, &shell.strings, world, hp, preview);

        if screens.menu.is_none() && screens.craft.is_none() {
            pinned::draw(&mut gui, &shell.strings, world);
        }

        let keys = input::menu();
        let confirmed = [action::MENU, action::INTERACT, action::ATTACK]
            .iter()
            .any(|&action| keys.pressed(action))
            || is_key_pressed(KeyCode::Escape)
            || gui::clicked();

        if voidland.draw_hud(&mut gui, &shell.strings, world, confirmed, now) {
            orders.push(Order::Menu(MenuAction::LeaveVoid));
        }

        if let Some(second) = players.iter().filter(|player| player.local).nth(1) {
            draw_hearts(
                &mut gui,
                second.hp,
                world.vitals().max_hp,
                vec2(gui::size().x - 24.0, 24.0),
                true,
                now,
            );
        }

        if let Some(own) = own {
            let selected: Vec<u8> = (0..session.local_players())
                .map(|index| session.selected(index))
                .collect();

            hotbar::draw(&mut gui, &shell.strings, world, own.position, &selected);

            if !screens.pointing() {
                bar_menu.draw(&mut gui, world, &mut orders);
            }
        }

        // Bosses of the Void come without a card.
        if !world.in_void() {
            intro.watch(world.enemies());
        }

        intro.draw(&font, elapsed);

        if own.is_some_and(|own| own.dead > 0) {
            draw_death(&mut gui, &shell.strings, world, fall);
        }

        if screens.placing.is_none()
            && let Some(menu) = &mut screens.menu
        {
            by = menu.player;
            menu.rebinding = screens.config.as_ref().is_some_and(ConfigMenu::rebinding);
            menu.frame(
                &mut gui,
                &shell.strings,
                world,
                indoors,
                elapsed,
                &mut orders,
            );
        }

        let mut left_by_options = false;
        let mut left_by_end = false;
        let menu_was_open = screens.menu.is_some();
        let options = screens.placing.is_none()
            && screens
                .menu
                .as_ref()
                .is_some_and(|menu| menu.tab == Tab::Settings);

        if options {
            let config = screens.config.get_or_insert_with(|| ConfigMenu::new(true));

            left_by_options = config.frame(&mut gui, shell, elapsed) == Outcome::Exit;
        } else if screens.config.take().is_some() {
            shell.settings.keep();
        }

        if let Some(craft) = &mut screens.craft {
            by = craft.player;

            if !craft.frame(&mut gui, &shell.strings, world, elapsed, &mut orders) {
                screens.craft = None;
            }
        }

        if let Some(skills) = &mut screens.skills {
            by = 0;
            skills.frame(&mut gui, &shell.strings, world, elapsed, &mut orders);
        }

        if let Some(open) = &screens.boons {
            open.draw(world, &status, &font);
        }

        if let Some(open) = &screens.offering {
            open.draw(world, &font, &mut icons, gui.assets);
        }

        if let Some(open) = &mut screens.panel {
            by = open.player;

            if !open.frame(&mut gui, &shell.strings, world, elapsed, &mut orders) {
                screens.panel = None;
            }
        }

        let spoken = story.talk(&mut gui, &shell.strings, world, &players, shaken, elapsed);

        story.toasts(&mut gui, &shell.strings, elapsed);

        if !finished && world.clock().finished() {
            let done = end_screen(&mut gui, &shell.strings, world);

            left_by_end = done;
        }

        if let Some(line) = session.status() {
            let size = gui::size();

            gui.text(
                Face::Menu,
                &line.to_lowercase(),
                vec2(size.x - 16.0, 80.0),
                1.0,
                Align::Right,
                WHITE,
            );
        }

        gui.focus_frame();

        if popups.showing() {
            let hurried = shell.settings.secrets.on(Secret::HurryUp);

            screens.menu = None;
            screens.craft = None;
            popups.draw(&mut gui, &shell.strings, elapsed, hurried);
        }

        if shell.settings.flag(option::FPS) {
            draw_fps(&mut gui);
        }

        if left_by_options || left_by_end {
            break Left::ToMenu;
        }

        for (index, action) in spoken {
            session.menu(index, action);
        }

        for order in orders {
            if matches!(order, Order::Build { .. } | Order::BuyLand { .. }) {
                shell
                    .input
                    .vibrate(&shell.settings, 1.0, PLACE_SHAKE_SECONDS);
            }

            match order {
                Order::Menu(action) => session.menu(by, action),
                Order::Craft {
                    station,
                    item,
                    amount,
                } => {
                    session.order(by, station, item, amount);
                    // The menu closes with an order, as the original's does.
                    screens.craft = None;
                }
                Order::CancelCraft(station) => session.cancel(by, station),
                Order::Learn(skill) => session.learn(by, skill),
                Order::BuyLand { column, row } => session.buy_land(by, column, row),
                Order::Build { structure, corner } => {
                    session.build(by, structure, corner.x, corner.y);
                }
                Order::Place(placement) => {
                    // One from the inventory closes the menu.
                    if placement.carried() {
                        screens.menu = None;
                    }

                    screens.placing = Some((placement, by));
                }
                Order::SkillGrid => {
                    screens.menu = None;
                    screens.skills = Some(SkillGrid::default());
                }
                Order::Close => screens.menu = None,
                Order::Feats => {
                    screens.menu = None;
                    screens.panel = Some(panels::Panel {
                        screen: panels::Screen::Feats(FeatList::default()),
                        player: by,
                    });
                }
            }
        }

        if menu_was_open && screens.menu.is_none() {
            session.menu(0, MenuAction::MenuClosed);
        }

        if screens
            .placing
            .as_ref()
            .is_some_and(|(placement, _)| !placement.remains(session.world()))
        {
            screens.placing = None;
        }

        hear(&mut gui, shell);

        if let Some(own) = session.players().iter().find(|player| player.local) {
            soundscape.quiz(
                &mut shell.audio,
                session.world(),
                story.quizzed(session.world()),
            );

            let prompt = session
                .aimed_at(0, hands.aims[0])
                .filter(|object| {
                    !screens.pointing() && opens(object) && session.world().welcomes(object)
                })
                .map(|object| object.id);

            soundscape.frame(
                &mut shell.audio,
                session.world(),
                &screens,
                (own.position, own.selected, prompt),
                elapsed,
            );
        }

        next_frame().await;
    };

    soundscape.stop(&mut shell.audio);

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
    object.job.is_some()
        || usable(object)
        || [MARKET, VAULT, SLOT_MACHINE].contains(&object.name.as_str())
}

/// `v431`: what bobs where it stands.
fn floats(object: &Object) -> bool {
    ["objFishTrap", "objFloatingSkull", "objRainbow"].contains(&object.name.as_str())
}

/// `Vibrate` and the quake that goes with it: how long for what is heard.
const fn shaking(sfx: Sfx) -> Option<f32> {
    match sfx {
        Sfx::Secret | Sfx::Explosion | Sfx::AtomicBoom | Sfx::ShrineBoon | Sfx::BridgeDown => {
            Some(SHAKE_SECONDS)
        }
        _ => None,
    }
}
