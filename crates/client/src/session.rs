//! A running game as this machine sees it: the owner of the world, alone or hosting,
//! or a guest of somebody else's.

use std::collections::BTreeMap;

use anyhow::{Result, anyhow, bail};
use forager_assets::Assets;
use forager_net::{Identity, Link, Reach};
use forager_protocol::{
    ClientMessage, GameId, PlayerState, Refusal, ServerMessage, VERSION, WireChange,
};
use forager_server::{
    Hosting, MAX_GUESTS, Server, Slot, Store, add_rooms, furnish, player_body, world_of,
};
use forager_sim::{Change, Command, Object, PlayerId, Vec2, World, vec2};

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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Struck(u32),
    Broke(u32),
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
            store,
            unsaved: 0.0,
            save_failed: false,
        })
    }

    /// Writes the world's progress, if it has somewhere to go.
    pub fn save(&mut self) -> Result<()> {
        self.unsaved = 0.0;

        if let (Some(store), Role::Owner { server, local, .. }) = (&mut self.store, &self.role)
            && let Some(position) = local
                .first()
                .and_then(|&id| server.world().position_outside(id))
        {
            // The first player on this machine is the one of the save.
            store.save(server.world(), position)?;
        }

        Ok(())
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

    /// Has the local player `index` use a door or dig spot.
    pub fn use_object(&mut self, index: usize, object: u32) {
        match &mut self.role {
            Role::Owner { server, local, .. } => {
                if let Some(&id) = local.get(index) {
                    server.use_object(id, object);
                }
            }
            Role::Guest { link, .. } => link.send(&ClientMessage::Use { object }),
        }
    }

    /// Asks for items to be crafted at a station by the local player `index`.
    pub fn order(&mut self, index: usize, station: u32, item: &str, amount: u32) {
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
    pub fn update(&mut self, elapsed: f32, inputs: &[Command]) {
        self.unsaved += elapsed;

        if self.unsaved >= AUTOSAVE_SECONDS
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
                if let Some(hosting) = hosting {
                    hosting.receive(server);
                }

                for (&id, &input) in local.iter().zip(inputs) {
                    server.set_input(id, input);
                }

                let ticks = server.advance(elapsed);
                let changes = server.take_changes();

                self.hits.extend(changes.iter().filter_map(hit));

                if let Some(hosting) = hosting {
                    hosting.send_changes(server, &changes);

                    if ticks > 0 {
                        hosting.send_state(server);
                    }
                }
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
                    });
                    *sent = input;
                }

                while let Some(message) = link.poll() {
                    let states = match message {
                        ServerMessage::State(states) => states,
                        ServerMessage::Changes(changes) => {
                            for change in changes.into_iter().filter_map(WireChange::into_change) {
                                self.hits.extend(hit(&change));
                                prediction.apply(change);
                            }

                            continue;
                        }
                        ServerMessage::Welcome { .. } | ServerMessage::Refused(_) => continue,
                    };

                    apply(players, &states);

                    let Some(mine) = players.get(number) else {
                        continue;
                    };
                    let authoritative = vec2(mine.state.x, mine.state.y);
                    let predicted = prediction
                        .world()
                        .player(*me)
                        .map_or(authoritative, |player| player.position);
                    let target = if *placed {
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
    let local = spawns
        .iter()
        .map(|&position| server.join(position))
        .collect();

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

/// The object a change says was hit.
const fn hit(change: &Change) -> Option<Hit> {
    match *change {
        Change::Struck(id) => Some(Hit::Struck(id)),
        Change::Removed(id) => Some(Hit::Broke(id)),
        _ => None,
    }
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
        ServerMessage::State(_) | ServerMessage::Changes(_) => {
            bail!("the host answered out of turn")
        }
    };
    let mut world = world
        .into_world()
        .ok_or_else(|| anyhow!("the host sent a broken world"))?;

    furnish(world.map_mut(), assets);
    add_rooms(world.map_mut(), assets);
    world.set_body(player_body(assets));

    let mut prediction = Server::mirror(world);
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
