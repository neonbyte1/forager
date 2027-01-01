//! A running game as this machine sees it: the owner of the world, alone or hosting,
//! or a guest of somebody else's.

use std::collections::BTreeMap;

use anyhow::{Result, anyhow, bail};
use forager_assets::Assets;
use forager_net::{Identity, Link, Reach};
use forager_protocol::{
    ClientMessage, GameId, MenuAction, PlayerState, Refusal, ServerMessage, VERSION, WireChange,
    WorldData, heard,
};
use forager_server::{
    Hosting, MAX_GUESTS, Server, Slot, Store, add_rooms, drop_box, enemy_silhouettes, frame_counts,
    furnish, player_body, player_middle, prototypes, world_of,
};
use forager_sim::{
    Change, Command, Door, FighterState, Leniency, Object, Player, PlayerId, Sfx, Speech, Vec2,
    World, vec2,
};

/// How far from the first local player the second appears.
const SECOND_PLAYER_OFFSET: Vec2 = vec2(12.0, 0.0);
/// A guest further than this from where the host has them is moved there at once.
const SNAP_DISTANCE: f32 = 32.0;
/// Share of the remaining error a standing guest removes with each message.
const CORRECTION: f32 = 0.2;
/// How often a hosted or local world is written while it runs, in seconds.
const AUTOSAVE_SECONDS: f32 = 60.0;
/// How quickly other players, seen from a guest, close in on their last position.
const SMOOTHING: f32 = 20.0;

/// What to play.
pub enum Game {
    Solo(Slot),
    /// Two players on this machine, without networking.
    SameScreen(Slot),
    Host {
        slot: Slot,
        reach: Reach,
        game: GameId,
    },
    Join {
        code: String,
        reach: Reach,
        game: GameId,
    },
}

/// Something that happened to an object, for the eyes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Struck(u32),
    /// A training dummy took a blow of this much.
    Harmed(u32, f32),
    Broke(u32),
    Appeared(u32),
    /// A puzzle paid out.
    Solved,
}

/// Something that happened that one of this machine's players is to be shown.
pub enum Told {
    /// A dialogue box for the local player of this index.
    Speech(usize, Speech),
    /// A blank signpost waits for the words of this local player.
    Prompt(usize, u32),
    Feat(u8),
}

/// A player as it should be drawn.
pub struct Shown {
    pub number: u32,
    pub position: Vec2,
    pub facing_left: bool,
    pub walking: bool,
    /// Whether this machine controls it.
    pub local: bool,
    /// Seconds left of its swing, and the direction.
    pub swing_left: f32,
    pub swing_angle: f32,
    /// The place in the hotbar of what is in hand.
    pub selected: u8,
    pub hp: u8,
    /// Ticks left of being safe from harm, of being frozen and until being back.
    pub safe: u16,
    pub frozen: u16,
    pub dead: u16,
    /// Ticks the bow has been drawn.
    pub draw: u16,
    /// Sits in a minecart or a locomotive.
    pub riding: bool,
}

/// The only player of a game has fallen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fall {
    /// Ticks until the world would bring them back.
    pub left: u16,
    /// Dying in a dungeon undoes what was done in it.
    pub in_dungeon: bool,
}

struct Remote {
    state: PlayerState,
    shown: Vec2,
}

enum Role {
    Owner {
        server: Server,
        local: Vec<PlayerId>,
        hosting: Option<Hosting>,
    },
    Guest {
        link: Link,
        /// Runs this player ahead of the host's answer, so that input is felt at once.
        prediction: Server,
        me: PlayerId,
        number: u32,
        sent: Command,
        placed: bool,
        players: BTreeMap<u32, Remote>,
    },
}

pub struct Session {
    role: Role,
    /// Objects hit since they were last asked for.
    hits: Vec<Hit>,
    told: Vec<Told>,
    /// A box or trivia holds the only player, which stops the world.
    frozen: bool,
    /// What is to be heard and was not asked for yet.
    sounds: Vec<Sfx>,
    store: Option<Store>,
    /// Seconds since the world was last written.
    unsaved: f32,
    save_failed: bool,
}

impl Session {
    /// Starts hosting or connects, which can take a while.
    pub fn start(game: Game, assets: &Assets) -> Result<Self> {
        let mut store = None;
        let role = match game {
            Game::Solo(mut slot) => {
                store = slot.store.take();

                let (world, start) = world_of(slot, assets);

                owner(world, &[start], None)
            }
            Game::SameScreen(mut slot) => {
                store = slot.store.take();

                let (world, start) = world_of(slot, assets);

                owner(world, &local_spawns(start), None)
            }
            Game::Host {
                mut slot,
                reach,
                game,
            } => {
                store = slot.store.take();

                let (world, start) = world_of(slot, assets);
                let hosting = Hosting::start(reach, Identity::default(), game, start, MAX_GUESTS)?;

                println!(
                    "Join code, for up to {MAX_GUESTS} guests:\n{}",
                    hosting.code()
                );

                owner(world, &[start], Some(hosting))
            }
            Game::Join { code, reach, game } => join(&code, reach, game, assets)?,
        };

        Ok(Self {
            role,
            hits: Vec::new(),
            told: Vec::new(),
            frozen: false,
            sounds: Vec::new(),
            store,
            unsaved: 0.0,
            save_failed: false,
        })
    }

    /// Writes the world's progress, if it has somewhere to go and the game would
    /// save now.
    pub fn save(&mut self) -> Result<()> {
        let alone = self.alone().is_some();

        // The first player on this machine is the one of the save.
        if let (Some(store), Role::Owner { server, local, .. }) = (&mut self.store, &mut self.role)
            && let Some(&id) = local.first()
        {
            if !server.world_mut().prepare_save(id, alone) {
                return Ok(());
            }

            if let Some(position) = server.world().position_outside(id) {
                let selected = server.world().player(id).map(|player| player.selected);

                store.save(server.world(), position, selected)?;
            }
        }

        self.unsaved = 0.0;

        Ok(())
    }

    /// Takes the mercies of the owner's `secretSettings.ini`.
    pub fn set_leniency(&mut self, leniency: Leniency) {
        if let Role::Owner { server, .. } = &mut self.role {
            server.world_mut().set_leniency(leniency);
        }
    }

    pub const fn world(&self) -> &World {
        match &self.role {
            Role::Owner { server, .. } => server.world(),
            Role::Guest { prediction, .. } => prediction.world(),
        }
    }

    pub fn take_hits(&mut self) -> Vec<Hit> {
        std::mem::take(&mut self.hits)
    }

    pub fn take_told(&mut self) -> Vec<Told> {
        std::mem::take(&mut self.told)
    }

    /// Stops the world while a lone player is held by what they are told.
    pub fn set_frozen(&mut self, frozen: bool) {
        self.frozen = frozen;
    }

    /// Takes over what the config and secret settings know of feats.
    pub fn remember_feats(&mut self, most_ever: u8, not_a_monster: bool) {
        if let Role::Owner { server, .. } = &mut self.role {
            server.world_mut().remember_feats(most_ever, not_a_monster);
        }
    }

    pub fn take_sounds(&mut self) -> Vec<Sfx> {
        std::mem::take(&mut self.sounds)
    }

    /// The player of a game for one, whose death ends it.
    fn alone(&self) -> Option<&Player> {
        let Role::Owner {
            server,
            local,
            hosting: None,
        } = &self.role
        else {
            return None;
        };
        let [id] = local[..] else {
            return None;
        };

        server.world().player(id)
    }

    /// Whether a room with enemies' parts holds the only player.
    fn in_dungeon_alone(&self) -> bool {
        self.alone().is_some_and(|player| {
            self.world()
                .map()
                .rooms()
                .iter()
                .any(|room| !room.zones.is_empty() && room.area.contains(player.position))
        })
    }

    pub fn fall(&self) -> Option<Fall> {
        // A run in the Void ends on its own screen.
        let player = self.alone().filter(|_| !self.world().in_void())?;

        (player.fighter.dead > 0).then(|| Fall {
            left: player.fighter.dead,
            in_dungeon: self.in_dungeon_alone(),
        })
    }

    /// Notes whether a menu is open, which only matters to a lone player.
    pub fn set_menu_open(&mut self, open: bool) {
        let alone = self.alone().is_some();

        if let Role::Owner { server, .. } = &mut self.role {
            server.set_menu_open(open && alone);
        }
    }

    /// Has the local player `index` roll, `toward` a direction if a stick gave one.
    pub fn roll(&mut self, index: usize, toward: Option<Vec2>) {
        match &mut self.role {
            Role::Owner { server, local, .. } => {
                if let Some(&id) = local.get(index) {
                    server.roll(id, toward);
                }
            }
            Role::Guest {
                link,
                prediction,
                me,
                ..
            } => {
                prediction.roll(*me, toward);
                link.send(&ClientMessage::Roll {
                    toward: toward.map(|way| (way.x, way.y)),
                });
            }
        }
    }

    /// Has the local player `index` let go of a drawn bow.
    pub fn slacken(&mut self, index: usize) {
        match &mut self.role {
            Role::Owner { server, local, .. } => {
                if let Some(&id) = local.get(index) {
                    server.slacken(id);
                }
            }
            Role::Guest { link, .. } => link.send(&ClientMessage::Slacken),
        }
    }

    /// Whether using `object` leads into a building.
    fn enters_building(&self, object: u32) -> bool {
        self.world()
            .map()
            .objects()
            .iter()
            .any(|found| found.id == object && matches!(found.door, Some(Door::Into(_))))
    }

    /// Has the local player `index` use a door or switch.
    pub fn use_object(&mut self, index: usize, object: u32) {
        // The game saves on the way into a building, which is what dying in a
        // dungeon goes back to.
        if self.alone().is_some()
            && self.enters_building(object)
            && let Err(error) = self.save()
        {
            eprintln!("Error: {error:#}");
            self.save_failed = true;
        }

        match &mut self.role {
            Role::Owner { server, local, .. } => {
                if let Some(&id) = local.get(index) {
                    server.use_object(id, object);
                }
            }
            Role::Guest { link, .. } => link.send(&ClientMessage::Use { object }),
        }
    }

    /// Has the local player `index` take a place of the hotbar in hand.
    pub fn select(&mut self, index: usize, slot: u8) {
        match &mut self.role {
            Role::Owner { server, local, .. } => {
                if let Some(&id) = local.get(index) {
                    server.select(id, slot);
                }
            }
            Role::Guest {
                link,
                prediction,
                me,
                ..
            } => {
                prediction.select(*me, slot);
                link.send(&ClientMessage::Select { slot });
            }
        }
    }

    /// The place of the hotbar the local player `index` has in hand.
    pub fn selected(&self, index: usize) -> u8 {
        let (server, id) = match &self.role {
            Role::Owner { server, local, .. } => (server, local.get(index).copied()),
            Role::Guest { prediction, me, .. } => (prediction, Some(*me)),
        };

        id.and_then(|id| server.world().player(id))
            .map_or(0, |player| player.selected)
    }

    /// Has the local player `index` put an item into a socket or statue.
    pub fn offer(&mut self, index: usize, object: u32, item: String) {
        match &mut self.role {
            Role::Owner { server, local, .. } => {
                if let Some(&id) = local.get(index) {
                    server.offer(id, object, &item);
                }
            }
            Role::Guest { link, .. } => link.send(&ClientMessage::Offer { object, item }),
        }
    }

    /// Asks for items to be crafted at a station by the local player `index`.
    pub fn order(&mut self, index: usize, station: u32, item: &str, amount: Option<u32>) {
        match &mut self.role {
            Role::Owner { server, local, .. } => {
                if let Some(&id) = local.get(index) {
                    server.order(id, station, item, amount);
                }
            }
            Role::Guest { link, .. } => link.send(&ClientMessage::Order {
                station,
                item: item.to_owned(),
                amount,
            }),
        }
    }

    /// Has the local player `index` stop what a station is doing.
    pub fn cancel(&mut self, index: usize, station: u32) {
        match &mut self.role {
            Role::Owner { server, local, .. } => {
                if let Some(&id) = local.get(index) {
                    server.cancel(id, station);
                }
            }
            Role::Guest { link, .. } => link.send(&ClientMessage::Cancel { station }),
        }
    }

    /// Has the local player `index` put a droid into a structure or take it out.
    pub fn toggle_droid(&mut self, index: usize, structure: u32) {
        match &mut self.role {
            Role::Owner { server, local, .. } => {
                if let Some(&id) = local.get(index) {
                    server.toggle_droid(id, structure);
                }
            }
            Role::Guest { link, .. } => link.send(&ClientMessage::ToggleDroid { structure }),
        }
    }

    /// Has the local player `index` take a boon a shrine offers.
    pub fn choose_boon(&mut self, index: usize, shrine: u32, boon: u8) {
        match &mut self.role {
            Role::Owner { server, local, .. } => {
                if let Some(&id) = local.get(index) {
                    server.choose_boon(id, shrine, boon);
                }
            }
            Role::Guest { link, .. } => link.send(&ClientMessage::ChooseBoon { shrine, boon }),
        }
    }

    /// Does what a menu of the local player `index` asks for.
    pub fn menu(&mut self, index: usize, action: MenuAction) {
        match &mut self.role {
            Role::Owner { server, local, .. } => {
                if let Some(&id) = local.get(index) {
                    server.menu(id, &action);
                }
            }
            Role::Guest { link, .. } => link.send(&ClientMessage::Menu(action)),
        }
    }

    /// Has the local player `index` buy a land.
    pub fn buy_land(&mut self, index: usize, column: u8, row: u8) {
        match &mut self.role {
            Role::Owner { server, local, .. } => {
                if let Some(&id) = local.get(index) {
                    server.buy_land(id, column, row);
                }
            }
            Role::Guest { link, .. } => link.send(&ClientMessage::BuyLand { column, row }),
        }
    }

    /// Has the local player `index` learn a skill.
    pub fn learn(&mut self, index: usize, skill: u8) {
        match &mut self.role {
            Role::Owner { server, local, .. } => {
                if let Some(&id) = local.get(index) {
                    server.learn(id, skill);
                }
            }
            Role::Guest { link, .. } => link.send(&ClientMessage::LearnSkill { skill }),
        }
    }

    /// Has the local player `index` build a structure of the menu.
    pub fn build(&mut self, index: usize, structure: u8, column: i32, row: i32) {
        match &mut self.role {
            Role::Owner { server, local, .. } => {
                if let Some(&id) = local.get(index) {
                    server.build(id, structure, column, row);
                }
            }
            Role::Guest { link, .. } => link.send(&ClientMessage::Build {
                structure,
                column,
                row,
            }),
        }
    }

    /// What a swing towards `aim` by the local player `index` would hit.
    pub fn aimed_at(&self, index: usize, aim: Vec2) -> Option<&Object> {
        let (server, id) = match &self.role {
            Role::Owner { server, local, .. } => (server, *local.get(index)?),
            Role::Guest { prediction, me, .. } => (prediction, *me),
        };

        server.world().aimed_at(id, aim)
    }

    /// How many players are controlled from this machine.
    pub const fn local_players(&self) -> usize {
        match &self.role {
            Role::Owner { local, .. } => local.len(),
            Role::Guest { .. } => 1,
        }
    }

    /// The code guests need, while hosting.
    pub fn code(&self) -> Option<&str> {
        match &self.role {
            Role::Owner { hosting, .. } => hosting.as_ref().map(Hosting::code),
            Role::Guest { .. } => None,
        }
    }

    /// A line about the connection, if there is one.
    pub fn status(&self) -> Option<String> {
        if self.save_failed {
            return Some("Saving failed, see the terminal".to_owned());
        }

        match &self.role {
            Role::Owner { hosting, .. } => hosting
                .as_ref()
                .map(|hosting| format!("Guests: {}  C copies the code", hosting.guests())),
            Role::Guest { link, .. } if link.closed() => {
                Some("Lost the connection to the host".to_owned())
            }
            Role::Guest { .. } => Some("Connected".to_owned()),
        }
    }

    /// Advances by `elapsed` seconds. `inputs` belong to the local players in order.
    pub fn update(&mut self, elapsed: f32, inputs: &[Command], assets: &Assets) {
        self.unsaved += elapsed;

        // The game saves at once after a chest or a boon outdoors, and on the way
        // into or out of the Void.
        let asked = match &mut self.role {
            Role::Owner { server, .. } => server.world_mut().take_save_request(),
            Role::Guest { .. } => false,
        };

        // What a death would undo is not written in the meantime.
        if (asked || self.unsaved >= AUTOSAVE_SECONDS)
            && !self.in_dungeon_alone()
            && self.fall().is_none()
            && let Err(error) = self.save()
        {
            eprintln!("Error: {error:#}");
            self.save_failed = true;
        }

        match &mut self.role {
            Role::Owner {
                server,
                local,
                hosting,
            } => {
                server.travel();

                if let Some(hosting) = hosting {
                    hosting.receive(server);
                }

                for (&id, &input) in local.iter().zip(inputs) {
                    server.set_input(id, input);
                }

                let held = self.frozen && hosting.is_none() && local.len() == 1;
                let ticks = server.advance(if held { 0.0 } else { elapsed });

                let changes = server.take_changes();
                let sounds = server.take_sounds();

                self.hits.extend(changes.iter().filter_map(hit));
                self.told.extend(changes.iter().filter_map(|change| {
                    told(change, |player| local.iter().position(|&id| id == player))
                }));

                if let Some(hosting) = hosting {
                    hosting.send_changes(server, &changes);
                    hosting.send_sounds(&sounds);

                    if ticks > 0 {
                        hosting.send_state(server);
                    }
                }

                self.sounds.extend(sounds);
            }
            Role::Guest {
                link,
                prediction,
                me,
                number,
                sent,
                placed,
                players,
            } => {
                let input = inputs.first().copied().unwrap_or_default();

                if input != *sent {
                    link.send(&ClientMessage::Input {
                        x: input.direction.x,
                        y: input.direction.y,
                        swing: input.swing.map(Into::into),
                        pointer: input.pointer.map(Into::into),
                    });
                    *sent = input;
                }

                while let Some(message) = link.poll() {
                    let states = match message {
                        ServerMessage::State {
                            players: states,
                            vitals,
                            droids,
                            clock,
                            fight,
                            restock,
                        } => {
                            let world = prediction.world_mut();

                            if let Some(clock) = clock.into_clock() {
                                world.set_clock(clock);
                            }

                            world.set_market_restock(restock.into());

                            if let Some(vitals) = vitals.into_vitals() {
                                world.set_vitals(vitals);
                            }

                            if let Some((free, assigned)) = droids.into_droids() {
                                world.set_droids(free, assigned);
                            }

                            if let Some(scene) = fight.into_scene() {
                                world.set_scene(scene);
                            }

                            states
                        }
                        ServerMessage::Changes(changes) => {
                            for change in changes.into_iter().filter_map(WireChange::into_change) {
                                self.hits.extend(hit(&change));
                                self.told.extend(told(&change, |player| {
                                    (player.number() == *number).then_some(0)
                                }));
                                prediction.apply(change);
                            }

                            continue;
                        }
                        ServerMessage::Sounds(numbers) => {
                            self.sounds.extend(heard(&numbers));

                            continue;
                        }
                        ServerMessage::Zone(world) => {
                            match mirrored(*world, assets) {
                                Ok(zone) => {
                                    *me = enter(prediction, *me, zone);
                                    *placed = false;
                                }
                                Err(error) => eprintln!("Error: {error:#}"),
                            }

                            continue;
                        }
                        ServerMessage::Welcome { .. } | ServerMessage::Refused(_) => continue,
                    };

                    apply(players, &states);

                    let Some(mine) = players.get(number) else {
                        continue;
                    };
                    let state = mine.state;

                    prediction.world_mut().mirror_fighter(
                        *me,
                        FighterState {
                            hp: state.hp,
                            safe: state.safe,
                            frozen: state.frozen,
                            dead: state.dead,
                            draw: state.draw,
                            riding: state.riding,
                            sleeping: state.sleeping,
                        },
                    );

                    let authoritative = vec2(mine.state.x, mine.state.y);
                    let predicted = prediction
                        .world()
                        .player(*me)
                        .map_or(authoritative, |player| player.position);
                    let target = if *placed && !state.riding && !state.sleeping {
                        corrected(predicted, authoritative, input.direction != Vec2::ZERO)
                    } else {
                        authoritative
                    };

                    if target != predicted {
                        prediction.place(*me, target);
                    }

                    *placed = true;
                }

                prediction.set_input(*me, input);
                prediction.advance(elapsed);

                for remote in players.values_mut() {
                    let target = vec2(remote.state.x, remote.state.y);

                    remote.shown = remote.shown.lerp(target, (elapsed * SMOOTHING).min(1.0));
                }
            }
        }
    }

    pub fn players(&self) -> Vec<Shown> {
        match &self.role {
            Role::Owner { server, local, .. } => server
                .world()
                .players()
                .filter_map(|(id, player)| {
                    Some(Shown {
                        number: id.number(),
                        position: server.shown_position(id)?,
                        facing_left: player.facing_left,
                        walking: player.walking,
                        local: local.contains(&id),
                        swing_left: player.swing.left,
                        swing_angle: player.swing.angle,
                        selected: player.selected,
                        hp: player.fighter.hp,
                        safe: player.fighter.safe,
                        frozen: player.fighter.frozen,
                        dead: player.fighter.dead,
                        draw: player.fighter.draw,
                        riding: player.fighter.riding,
                    })
                })
                .collect(),
            Role::Guest {
                prediction,
                me,
                number,
                placed,
                players,
                ..
            } => {
                let mine = placed.then(|| {
                    let player = prediction.world().player(*me)?;

                    Some(Shown {
                        number: *number,
                        position: prediction.shown_position(*me)?,
                        facing_left: player.facing_left,
                        walking: player.walking,
                        local: true,
                        swing_left: player.swing.left,
                        swing_angle: player.swing.angle,
                        selected: player.selected,
                        hp: player.fighter.hp,
                        safe: player.fighter.safe,
                        frozen: player.fighter.frozen,
                        dead: player.fighter.dead,
                        draw: player.fighter.draw,
                        riding: player.fighter.riding,
                    })
                });

                players
                    .values()
                    .filter(|remote| remote.state.number != *number)
                    .map(|remote| Shown {
                        number: remote.state.number,
                        position: remote.shown,
                        facing_left: remote.state.facing_left,
                        walking: remote.state.walking,
                        local: false,
                        swing_left: remote.state.swing_left,
                        swing_angle: remote.state.swing_angle,
                        selected: remote.state.selected,
                        hp: remote.state.hp,
                        safe: remote.state.safe,
                        frozen: remote.state.frozen,
                        dead: remote.state.dead,
                        draw: remote.state.draw,
                        riding: remote.state.riding,
                    })
                    .chain(mine.flatten())
                    .collect()
            }
        }
    }
}

/// The world's owner, with a player of this machine at each of `spawns`.
fn owner(world: World, spawns: &[Vec2], hosting: Option<Hosting>) -> Role {
    let mut server = Server::of(world);
    let local: Vec<PlayerId> = spawns
        .iter()
        .map(|&position| server.join(position))
        .collect();

    if let Some(&first) = local.first() {
        let selected = server.world().toolbar().selected;

        server.world_mut().restore_selection(first, selected);
    }

    Role::Owner {
        server,
        local,
        hosting,
    }
}

/// Where the two players of one machine appear. The first is the player of the save
/// and starts exactly there, or saving would move them every time.
fn local_spawns(start: Vec2) -> [Vec2; 2] {
    [start, start + SECOND_PLAYER_OFFSET]
}

/// What a change has to show the local player `index` finds.
fn told(change: &Change, index: impl Fn(PlayerId) -> Option<usize>) -> Option<Told> {
    match change {
        Change::Speech(speech) => Some(Told::Speech(index(speech.to)?, speech.clone())),
        &Change::Prompt(player, sign) => Some(Told::Prompt(index(player)?, sign)),
        &Change::Feat(id) => Some(Told::Feat(id)),
        _ => None,
    }
}

/// The object a change says was hit.
const fn hit(change: &Change) -> Option<Hit> {
    match *change {
        Change::Struck(id) => Some(Hit::Struck(id)),
        Change::Harmed(id, amount) => Some(Hit::Harmed(id, amount)),
        Change::Removed(id) => Some(Hit::Broke(id)),
        Change::Spawned(ref object) => Some(Hit::Appeared(object.id)),
        Change::Solved(_) => Some(Hit::Solved),
        _ => None,
    }
}

/// Replaces the copy of the world with that of another zone, where this player still
/// has in hand what they had.
fn enter(prediction: &mut Server, me: PlayerId, zone: Server) -> PlayerId {
    let selected = prediction
        .world()
        .player(me)
        .map_or(0, |player| player.selected);

    *prediction = zone;

    let me = prediction.join(Vec2::ZERO);

    prediction.world_mut().restore_selection(me, selected);

    me
}

/// A copy of the host's world, which follows what it is told.
fn mirrored(world: WorldData, assets: &Assets) -> Result<Server> {
    let mut world = world
        .into_world()
        .ok_or_else(|| anyhow!("the host sent a broken world"))?;

    furnish(world.map_mut(), assets);

    // The Void has no rooms.
    if !world.in_void() {
        add_rooms(world.map_mut(), assets);
    }

    // Enemies come with every state; those just placed with the rooms are not them.
    world.muster();
    world.set_body(player_body(assets));
    world.set_middle(player_middle(assets));
    world.set_drop_box(drop_box(assets));
    world.set_prototypes(prototypes(assets));
    world.set_enemy_silhouettes(enemy_silhouettes(assets));
    world.set_frame_counts(frame_counts(assets));

    Ok(Server::mirror(world))
}

fn join(code: &str, reach: Reach, game: GameId, assets: &Assets) -> Result<Role> {
    let hello = ClientMessage::Hello {
        version: VERSION,
        game,
    };
    let (link, answer) = Link::join(code, reach, &hello)?;
    let (number, world) = match answer {
        ServerMessage::Welcome { you, world } => (you, world),
        ServerMessage::Refused(Refusal::Version) => {
            bail!("the host runs another version of forager-rs")
        }
        ServerMessage::Refused(Refusal::GameFiles) => {
            bail!("the host's data.win differs from yours")
        }
        ServerMessage::Refused(Refusal::Full) => bail!("the host's world is full"),
        ServerMessage::State { .. }
        | ServerMessage::Changes(_)
        | ServerMessage::Zone(_)
        | ServerMessage::Sounds(_) => {
            bail!("the host answered out of turn")
        }
    };
    let mut prediction = mirrored(world, assets)?;
    let me = prediction.join(Vec2::ZERO);

    Ok(Role::Guest {
        link,
        prediction,
        me,
        number,
        sent: Command::default(),
        placed: false,
        players: BTreeMap::new(),
    })
}

/// Takes over who is there and where they are going.
fn apply(players: &mut BTreeMap<u32, Remote>, states: &[PlayerState]) {
    players.retain(|number, _| states.iter().any(|state| state.number == *number));

    for &state in states {
        let position = vec2(state.x, state.y);

        if position.is_finite() {
            players
                .entry(state.number)
                .and_modify(|remote| remote.state = state)
                .or_insert(Remote {
                    state,
                    shown: position,
                });
        }
    }
}

/// Where a guest's own player belongs, given where the host has it. The host's answer
/// is older than the prediction, so a moving player is left alone unless it is far off.
fn corrected(predicted: Vec2, authoritative: Vec2, moving: bool) -> Vec2 {
    if predicted.distance(authoritative) > SNAP_DISTANCE {
        authoritative
    } else if moving {
        predicted
    } else {
        predicted.lerp(authoritative, CORRECTION)
    }
}

#[cfg(test)]
mod tests;
