//! Connections between a hosting game and its guests, over iroh.
//!
//! The game loop is synchronous, so everything here returns at once except starting
//! and joining. The work happens on a runtime of its own.

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddrV4, SocketAddrV6};
use std::sync::Arc;
use std::time::Duration;

use forager_protocol::{ClientMessage, ServerMessage, decode, encode};
use iroh::endpoint::{BindOpts, Connection, Incoming, RecvStream, RelayMode, SendStream, presets};
use iroh::{Endpoint, EndpointAddr, SecretKey};
use iroh_tickets::endpoint::EndpointTicket;
use tokio::runtime::Runtime;
use tokio::sync::{Semaphore, mpsc};
use tokio::time::timeout;

use crate::frame::{read_frame, write_frame};

mod frame;

/// Names this protocol in the connection handshake.
const ALPN: &[u8] = b"forager-rs/coop";
/// Guests only send input.
const MAX_FROM_GUEST: usize = 1024;
/// A welcome carries the whole world.
const MAX_FROM_HOST: usize = 4 << 20;
/// Connections a host serves at once, also those that have not said hello.
const MAX_CONNECTIONS: usize = 8;
/// Messages waiting in either direction.
const QUEUE: usize = 256;
/// How long connecting, the first message or a relay may take.
const PATIENCE: Duration = Duration::from_secs(15);
/// How long a closing connection may take to deliver what was sent.
const FAREWELL: Duration = Duration::from_secs(2);
const WORKER_THREADS: usize = 1;

/// Where the other players are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Anywhere. Uses the public relays and address lookup of iroh's makers to get
    /// through home routers.
    Internet,
    /// The same network, without any service in between.
    Local,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot start networking: {0}")]
    Start(String),
    #[error("that is not a join code")]
    Code,
    #[error("cannot reach the host: {0}")]
    Connect(String),
    #[error("the host did not answer")]
    NoAnswer,
}

/// What a host is reached by. The default is new on every start.
#[derive(Clone, Copy, Debug, Default)]
pub struct Identity {
    /// The secret behind the join code; the same key gives the same code.
    pub key: Option<[u8; 32]>,
    /// The UDP port to listen on; a free one without it.
    pub port: Option<u16>,
}

/// A fresh secret for [`Identity::key`].
pub fn new_key() -> [u8; 32] {
    SecretKey::generate().to_bytes()
}

/// The way to one guest. Dropping it disconnects them after what was sent.
pub struct Outbox(mpsc::Sender<Arc<[u8]>>);

impl Outbox {
    /// Never waits. `false` if the guest is too slow to keep up or already gone.
    #[must_use]
    pub fn send(&self, message: Arc<[u8]>) -> bool {
        self.0.try_send(message).is_ok()
    }
}

pub enum Event {
    /// A connection said its first message.
    Joined {
        peer: u64,
        hello: ClientMessage,
        outbox: Outbox,
    },
    Message {
        peer: u64,
        message: ClientMessage,
    },
    Left {
        peer: u64,
    },
}

/// The hosting side.
pub struct Host {
    runtime: Runtime,
    endpoint: Endpoint,
    events: mpsc::Receiver<Event>,
    code: String,
}

impl Host {
    pub fn start(reach: Reach, identity: Identity) -> Result<Self, Error> {
        let runtime = runtime()?;
        let endpoint = runtime.block_on(bind(reach, identity))?;
        let code = EndpointTicket::new(endpoint.addr()).to_string();
        let (sender, events) = mpsc::channel(QUEUE);

        runtime.spawn(accept(endpoint.clone(), sender));

        Ok(Self {
            runtime,
            endpoint,
            events,
            code,
        })
    }

    /// What a guest needs to join.
    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn poll(&mut self) -> Option<Event> {
        self.events.try_recv().ok()
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.runtime.block_on(self.endpoint.close());
    }
}

/// The guest's side.
pub struct Link {
    runtime: Runtime,
    endpoint: Endpoint,
    outgoing: mpsc::Sender<Arc<[u8]>>,
    incoming: mpsc::Receiver<ServerMessage>,
}

impl Link {
    /// Connects, says `hello` and waits for the host's answer.
    pub fn join(
        code: &str,
        reach: Reach,
        hello: &ClientMessage,
    ) -> Result<(Self, ServerMessage), Error> {
        let address: EndpointAddr = code
            .trim()
            .parse::<EndpointTicket>()
            .map_err(|_| Error::Code)?
            .into();
        let runtime = runtime()?;
        let endpoint = runtime.block_on(bind(reach, Identity::default()))?;
        let connection = runtime.block_on(async {
            timeout(PATIENCE, endpoint.connect(address, ALPN))
                .await
                .map_err(|_| Error::NoAnswer)?
                .map_err(|error| Error::Connect(error.to_string()))
        })?;
        let (send, recv) = runtime
            .block_on(connection.open_bi())
            .map_err(|error| Error::Connect(error.to_string()))?;
        let (outgoing, to_send) = mpsc::channel(QUEUE);
        let (received, mut incoming) = mpsc::channel(QUEUE);

        runtime.spawn(write_all(connection, send, to_send));
        runtime.spawn(read_from_host(recv, received));

        let link_hello = encode(hello).map_err(|error| Error::Connect(error.to_string()))?;

        // The queue is new and empty.
        let _ = outgoing.try_send(link_hello.into());

        let answer = runtime
            .block_on(async { timeout(PATIENCE, incoming.recv()).await })
            .ok()
            .flatten()
            .ok_or(Error::NoAnswer)?;
        let link = Self {
            runtime,
            endpoint,
            outgoing,
            incoming,
        };

        Ok((link, answer))
    }

    /// Never waits; a message that cannot be queued is dropped.
    pub fn send(&self, message: &ClientMessage) {
        if let Ok(bytes) = encode(message) {
            let _ = self.outgoing.try_send(bytes.into());
        }
    }

    pub fn poll(&mut self) -> Option<ServerMessage> {
        self.incoming.try_recv().ok()
    }

    /// Whether the host is gone. Messages received before may still be waiting.
    pub fn closed(&self) -> bool {
        self.incoming.is_closed()
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.runtime.block_on(self.endpoint.close());
    }
}

fn runtime() -> Result<Runtime, Error> {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(WORKER_THREADS)
        .enable_all()
        .build()
        .map_err(|error| Error::Start(error.to_string()))
}

async fn bind(reach: Reach, identity: Identity) -> Result<Endpoint, Error> {
    let mut builder = match reach {
        Reach::Internet => Endpoint::builder(presets::N0),
        Reach::Local => Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled),
    };

    if let Some(key) = identity.key {
        builder = builder.secret_key(SecretKey::from_bytes(&key));
    }

    if let Some(port) = identity.port {
        builder = builder
            .bind_addr(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port))
            // The join code holds both addresses. Not every machine has IPv6.
            .and_then(|builder| {
                builder.bind_addr_with_opts(
                    SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, port, 0, 0),
                    BindOpts::default().set_is_required(false),
                )
            })
            .map_err(|error| Error::Start(error.to_string()))?;
    }

    let endpoint = builder
        .alpns(vec![ALPN.to_vec()])
        .bind()
        .await
        .map_err(|error| Error::Start(error.to_string()))?;

    // A join code made before a relay is known would not work from outside.
    if reach == Reach::Internet && timeout(PATIENCE, endpoint.online()).await.is_err() {
        return Err(Error::Start("no relay could be reached".to_owned()));
    }

    Ok(endpoint)
}

async fn accept(endpoint: Endpoint, events: mpsc::Sender<Event>) {
    let free = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let mut peer = 0;

    while let Some(incoming) = endpoint.accept().await {
        let Ok(slot) = Arc::clone(&free).try_acquire_owned() else {
            incoming.refuse();

            continue;
        };
        let events = events.clone();

        peer += 1;
        tokio::spawn(async move {
            serve(incoming, peer, events).await;
            drop(slot);
        });
    }
}

/// One guest, from the handshake until they are gone.
async fn serve(incoming: Incoming, peer: u64, events: mpsc::Sender<Event>) {
    let opening = async {
        let connection = incoming.await.ok()?;
        let (send, mut recv) = connection.accept_bi().await.ok()?;
        let bytes = read_frame(&mut recv, MAX_FROM_GUEST).await.ok()?;
        let hello: ClientMessage = decode(&bytes).ok()?;

        Some((connection, send, recv, hello))
    };
    let Ok(Some((connection, send, mut recv, hello))) = timeout(PATIENCE, opening).await else {
        return;
    };
    let (outgoing, to_send) = mpsc::channel(QUEUE);
    let writer = tokio::spawn(write_all(connection.clone(), send, to_send));
    let joined = Event::Joined {
        peer,
        hello,
        outbox: Outbox(outgoing),
    };

    if events.send(joined).await.is_err() {
        return;
    }

    let reading = async {
        while let Ok(bytes) = read_frame(&mut recv, MAX_FROM_GUEST).await {
            let Ok(message) = decode(&bytes) else {
                break;
            };

            if events.send(Event::Message { peer, message }).await.is_err() {
                break;
            }
        }
    };

    // The writer ends when the outbox is dropped, which disconnects the guest.
    tokio::select! {
        () = reading => connection.close(0u32.into(), &[]),
        _ = writer => {}
    }

    let _ = events.send(Event::Left { peer }).await;
}

async fn write_all(
    connection: Connection,
    mut stream: SendStream,
    mut messages: mpsc::Receiver<Arc<[u8]>>,
) {
    while let Some(message) = messages.recv().await {
        if write_frame(&mut stream, &message).await.is_err() {
            break;
        }
    }

    // Lets the last message arrive before the connection is closed.
    if stream.finish().is_ok() {
        let _ = timeout(FAREWELL, stream.stopped()).await;
    }

    connection.close(0u32.into(), &[]);
}

async fn read_from_host(mut stream: RecvStream, received: mpsc::Sender<ServerMessage>) {
    while let Ok(bytes) = read_frame(&mut stream, MAX_FROM_HOST).await {
        let Ok(message) = decode(&bytes) else {
            break;
        };

        if received.send(message).await.is_err() {
            break;
        }
    }
}
