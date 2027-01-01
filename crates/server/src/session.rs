//! Guests of a hosted world: who may join, what they send and what they are told.

use std::collections::BTreeMap;
use std::sync::Arc;

use forager_net::{Error, Event, Host, Identity, Outbox, Reach};
use forager_protocol::{
    ClientMessage, DroidsData, FightData, GameId, PlayerState, Refusal, ServerMessage, VERSION,
    WireChange, WorldData, encode,
};
use forager_sim::{Area, Change, Command, PlayerId, Sfx, Vec2, vec2};

use crate::Server;

/// Players besides a host who plays.
pub const MAX_GUESTS: usize = 3;

struct Guest {
    id: PlayerId,
    outbox: Outbox,
}

pub struct Hosting {
    host: Host,
    game: GameId,
    /// Where guests appear.
    spawn: Vec2,
    guests: BTreeMap<u64, Guest>,
    max_guests: usize,
}

impl Hosting {
    pub fn start(
        reach: Reach,
        identity: Identity,
        game: GameId,
        spawn: Vec2,
        max_guests: usize,
    ) -> Result<Self, Error> {
        Ok(Self {
            max_guests,
            host: Host::start(reach, identity)?,
            game,
            spawn,
            guests: BTreeMap::new(),
        })
    }

    pub fn code(&self) -> &str {
        self.host.code()
    }

    pub fn guests(&self) -> usize {
        self.guests.len()
    }

    /// Applies what arrived from guests since the last call.
    pub fn receive(&mut self, server: &mut Server) {
        while let Some(event) = self.host.poll() {
            match event {
                Event::Joined {
                    peer,
                    hello,
                    outbox,
                } => self.admit(server, peer, &hello, outbox),
                Event::Message {
                    peer,
                    message:
                        ClientMessage::Input {
                            x,
                            y,
                            swing,
                            pointer,
                        },
                } => {
                    if let Some(guest) = self.guests.get(&peer) {
                        let command = Command {
                            direction: vec2(x, y),
                            swing: swing.map(Vec2::from),
                            pointer: pointer.map(Vec2::from),
                        };

                        server.set_input(guest.id, command);
                    }
                }
                Event::Message {
                    peer,
                    message:
                        ClientMessage::Order {
                            station,
                            item,
                            amount,
                        },
                } => {
                    if let Some(guest) = self.guests.get(&peer) {
                        server.order(guest.id, station, &item, amount);
                    }
                }
                Event::Message {
                    peer,
                    message: ClientMessage::Cancel { station },
                } => {
                    if let Some(guest) = self.guests.get(&peer) {
                        server.cancel(guest.id, station);
                    }
                }
                Event::Message {
                    peer,
                    message: ClientMessage::Use { object },
                } => {
                    if let Some(guest) = self.guests.get(&peer) {
                        server.use_object(guest.id, object);
                    }
                }
                Event::Message {
                    peer,
                    message: ClientMessage::Offer { object, item },
                } => {
                    if let Some(guest) = self.guests.get(&peer) {
                        server.offer(guest.id, object, &item);
                    }
                }
                Event::Message {
                    peer,
                    message: ClientMessage::Roll { toward },
                } => {
                    if let Some(guest) = self.guests.get(&peer) {
                        server.roll(guest.id, toward.map(|(x, y)| vec2(x, y)));
                    }
                }
                Event::Message {
                    peer,
                    message: ClientMessage::Slacken,
                } => {
                    if let Some(guest) = self.guests.get(&peer) {
                        server.slacken(guest.id);
                    }
                }
                Event::Message {
                    peer,
                    message: ClientMessage::Select { slot },
                } => {
                    if let Some(guest) = self.guests.get(&peer) {
                        server.select(guest.id, slot);
                    }
                }
                Event::Message {
                    peer,
                    message: ClientMessage::ToggleDroid { structure },
                } => {
                    if let Some(guest) = self.guests.get(&peer) {
                        server.toggle_droid(guest.id, structure);
                    }
                }
                Event::Message {
                    peer,
                    message: ClientMessage::ChooseBoon { shrine, boon },
                } => {
                    if let Some(guest) = self.guests.get(&peer) {
                        server.choose_boon(guest.id, shrine, boon);
                    }
                }
                Event::Message {
                    peer,
                    message: ClientMessage::BuyLand { column, row },
                } => {
                    if let Some(guest) = self.guests.get(&peer) {
                        server.buy_land(guest.id, column, row);
                    }
                }
                Event::Message {
                    peer,
                    message: ClientMessage::LearnSkill { skill },
                } => {
                    if let Some(guest) = self.guests.get(&peer) {
                        server.learn(guest.id, skill);
                    }
                }
                Event::Message {
                    peer,
                    message:
                        ClientMessage::Build {
                            structure,
                            column,
                            row,
                        },
                } => {
                    if let Some(guest) = self.guests.get(&peer) {
                        server.build(guest.id, structure, column, row);
                    }
                }
                Event::Message {
                    peer,
                    message: ClientMessage::Repair,
                } => {
                    if let Some(guest) = self.guests.get(&peer) {
                        server.repair(guest.id);
                    }
                }
                Event::Message {
                    peer,
                    message: ClientMessage::Menu(action),
                } => {
                    if let Some(guest) = self.guests.get(&peer) {
                        server.menu(guest.id, &action);
                    }
                }
                // A second hello changes nothing.
                Event::Message { .. } => {}
                Event::Left { peer } => {
                    if let Some(guest) = self.guests.remove(&peer) {
                        server.leave(guest.id);
                    }
                }
            }
        }
    }

    /// Tells every guest what happened. Unlike positions, none of it may be lost, so
    /// a guest too far behind is disconnected.
    pub fn send_changes(&mut self, server: &mut Server, changes: &[Change]) {
        if self.guests.is_empty() || changes.is_empty() {
            return;
        }

        // Another zone is a world of its own, which holds all that happened to it; only
        // what is to be told besides still goes as changes.
        let moved = changes.contains(&Change::Zone);
        let told = changes
            .iter()
            .filter(|change| !moved || matches!(change, Change::Feat(_)))
            .map(WireChange::from)
            .collect::<Vec<_>>();
        let zone = moved.then(|| ServerMessage::Zone(Box::new(WorldData::of(server.world()))));
        let Some(bytes) = zone
            .iter()
            .chain(std::iter::once(&ServerMessage::Changes(told)))
            .map(|message| encode(message).ok().map(Arc::<[u8]>::from))
            .collect::<Option<Vec<_>>>()
        else {
            return;
        };

        self.guests.retain(|_, guest| {
            let sent = bytes.iter().all(|bytes| guest.outbox.send(bytes.clone()));

            if !sent {
                server.leave(guest.id);
            }

            sent
        });
    }

    /// Lets every guest hear what happened. Missing one is not worth a connection.
    pub fn send_sounds(&self, sounds: &[Sfx]) {
        if self.guests.is_empty() || sounds.is_empty() {
            return;
        }

        let Ok(bytes) = encode(&ServerMessage::sounds(sounds)) else {
            return;
        };
        let bytes: Arc<[u8]> = bytes.into();

        for guest in self.guests.values() {
            let _ = guest.outbox.send(bytes.clone());
        }
    }

    /// Tells every guest where everybody is, and what fights around them.
    pub fn send_state(&self, server: &Server) {
        if self.guests.is_empty() {
            return;
        }

        let players = server
            .world()
            .players()
            .map(|(id, player)| PlayerState {
                hp: player.fighter.hp,
                safe: player.fighter.safe,
                frozen: player.fighter.frozen,
                dead: player.fighter.dead,
                draw: player.fighter.draw,
                riding: player.fighter.riding,
                sleeping: server.world().is_asleep(id),
                number: id.number(),
                x: player.position.x,
                y: player.position.y,
                facing_left: player.facing_left,
                walking: player.walking,
                swing_left: player.swing.left,
                swing_angle: player.swing.angle,
                selected: player.selected,
            })
            .collect::<Vec<_>>();
        let map = server.world().map();
        // Guests are mostly in one place, which is then encoded only once.
        let mut encoded: Vec<(Area, Arc<[u8]>)> = Vec::new();

        for guest in self.guests.values() {
            let Some(player) = server.world().player(guest.id) else {
                continue;
            };
            let region = map.region(player.position);
            let bytes = match encoded.iter().find(|(area, _)| *area == region) {
                Some((_, bytes)) => bytes.clone(),
                None => {
                    let state = ServerMessage::State {
                        players: players.clone(),
                        vitals: server.world().vitals().into(),
                        droids: DroidsData::of(server.world()),
                        clock: server.world().clock().into(),
                        fight: FightData::seen(server.world().scene(), |at| {
                            map.region(at) == region
                        }),
                        restock: server.world().market_restock() as f32,
                    };
                    let Ok(bytes) = encode(&state) else {
                        return;
                    };
                    let bytes: Arc<[u8]> = bytes.into();

                    encoded.push((region, bytes.clone()));

                    bytes
                }
            };

            // A missed position is made up for by the next one.
            let _ = guest.outbox.send(bytes);
        }
    }

    /// Lets a connection in, or tells it why not. A refused one is dropped with its
    /// outbox.
    fn admit(&mut self, server: &mut Server, peer: u64, hello: &ClientMessage, outbox: Outbox) {
        let ClientMessage::Hello { version, game } = *hello else {
            return;
        };
        let refusal = if version != VERSION {
            Some(Refusal::Version)
        } else if game != self.game {
            Some(Refusal::GameFiles)
        } else if self.guests.len() >= self.max_guests {
            Some(Refusal::Full)
        } else {
            None
        };

        if let Some(refusal) = refusal {
            if let Ok(bytes) = encode(&ServerMessage::Refused(refusal)) {
                let _ = outbox.send(bytes.into());
            }

            return;
        }

        let id = server.join(self.spawn);
        let welcome = ServerMessage::Welcome {
            you: id.number(),
            world: WorldData::of(server.world()),
        };
        let Ok(bytes) = encode(&welcome) else {
            server.leave(id);

            return;
        };

        let _ = outbox.send(bytes.into());
        // The guest builds the rooms afresh and needs to hear what was pressed since.
        let turned: Vec<WireChange> = server
            .world()
            .room_state()
            .map(|change| WireChange::from(&change))
            .collect();

        if !turned.is_empty()
            && let Ok(bytes) = encode(&ServerMessage::Changes(turned))
        {
            let _ = outbox.send(bytes.into());
        }

        self.guests.insert(peer, Guest { id, outbox });
    }
}

#[cfg(test)]
mod tests;
