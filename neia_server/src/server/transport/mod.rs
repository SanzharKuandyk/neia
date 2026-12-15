use std::io;
use std::sync::Arc;
use std::time::Instant;

use hashbrown::HashMap;
use neia_shared::{
    NetworkConfig, ServerError, TransportMode, UserData,
    server::channel::{NeiaChannels, ServerChannel, connection_limits},
};
use sapsan::{
    ClientId, ConnectionStats, DefaultProfile, ServerConfig, ServerEvent,
    transport::{PeerId, ServerTransport, ServerTransportEvent, TransportError},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::AppState;

mod dtls;
mod memory;
#[cfg(feature = "steam")]
mod steam;

pub use memory::LocalClient;
use memory::MemoryServerTransport;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransportIdentity {
    pub id: Uuid,
    pub name: String,
}

pub enum NeiaServerTransport {
    Dtls(Box<sapsan::DtlsServer>),
    #[cfg(feature = "steam")]
    Steam(Box<sapsan::SteamServer>),
    Memory(MemoryServerTransport),
}

impl ServerTransport for NeiaServerTransport {
    fn poll(
        &mut self,
        now: Instant,
        on_event: &mut dyn FnMut(ServerTransportEvent<'_>),
    ) -> io::Result<()> {
        match self {
            Self::Dtls(inner) => inner.poll(now, on_event),
            #[cfg(feature = "steam")]
            Self::Steam(inner) => inner.poll(now, on_event),
            Self::Memory(inner) => inner.poll(now, on_event),
        }
    }

    fn can_send(&self, peer: PeerId) -> bool {
        match self {
            Self::Dtls(inner) => inner.can_send(peer),
            #[cfg(feature = "steam")]
            Self::Steam(inner) => inner.can_send(peer),
            Self::Memory(inner) => inner.can_send(peer),
        }
    }

    fn send(&mut self, peer: PeerId, plaintext: &[u8]) -> Result<(), TransportError> {
        match self {
            Self::Dtls(inner) => inner.send(peer, plaintext),
            #[cfg(feature = "steam")]
            Self::Steam(inner) => inner.send(peer, plaintext),
            Self::Memory(inner) => inner.send(peer, plaintext),
        }
    }

    fn flush_peer(&mut self, peer: PeerId) -> io::Result<bool> {
        match self {
            Self::Dtls(inner) => inner.flush_peer(peer),
            #[cfg(feature = "steam")]
            Self::Steam(inner) => inner.flush_peer(peer),
            Self::Memory(inner) => inner.flush_peer(peer),
        }
    }

    fn close_peer(&mut self, peer: PeerId) {
        match self {
            Self::Dtls(inner) => inner.close_peer(peer),
            #[cfg(feature = "steam")]
            Self::Steam(inner) => inner.close_peer(peer),
            Self::Memory(inner) => inner.close_peer(peer),
        }
    }
}

pub type SapsanServer =
    sapsan::Server<NeiaChannels, TransportIdentity, DefaultProfile, NeiaServerTransport>;

/// Concrete server endpoint wrapping Sapsan with `u64` client ID lookup for game handlers.
pub struct GameServer {
    inner: SapsanServer,
    by_raw: HashMap<u64, ClientId>,
}

impl GameServer {
    pub fn new(app_state: &Arc<AppState>) -> Result<Self, ServerError> {
        let inner = match app_state.config.app.transport.mode {
            TransportMode::Dtls => dtls::bind(app_state)?,
            #[cfg(feature = "steam")]
            TransportMode::Steam => steam::bind(app_state)?,
            #[cfg(not(feature = "steam"))]
            TransportMode::Steam => {
                return Err(ServerError::ConfigurationError {
                    config_type: Some("transport".into()),
                    reason: "Steam mode requires building neia_server with `--features steam`"
                        .into(),
                });
            }
        };
        Ok(Self {
            inner,
            by_raw: HashMap::new(),
        })
    }

    /// Creates an in-memory Sapsan server for deterministic integration and unit tests.
    pub fn new_memory(network: &NetworkConfig) -> Self {
        let limits = connection_limits(network);
        let config = ServerConfig {
            connection: limits,
            send_bytes: limits.send_bytes.saturating_mul(16),
            ..ServerConfig::default()
        };
        let inner = SapsanServer::with_transport(
            NeiaServerTransport::Memory(MemoryServerTransport::default()),
            config,
            |_, credential| postcard::from_bytes::<TransportIdentity>(credential).ok(),
        )
        .expect("in-memory Sapsan server should initialize");
        Self {
            inner,
            by_raw: HashMap::new(),
        }
    }

    /// Attaches an in-memory Sapsan client to a [`GameServer::new_memory`] instance.
    pub fn connect_local_client(&mut self, user: &UserData) -> (u64, LocalClient) {
        let pipe = match self.inner.transport_mut() {
            NeiaServerTransport::Memory(memory) => memory.attach_peer(),
            _ => panic!("connect_local_client requires a Memory transport"),
        };
        let now = Instant::now();
        let identity = TransportIdentity {
            id: user.id,
            name: user.name.clone(),
        };
        let credential = postcard::to_allocvec(&identity).expect("identity should encode");
        let mut client = LocalClient::new(pipe, &credential, now);

        for _ in 0..32 {
            client.tick(now);
            let _ = self.inner.tick(now);
            if let Some(id) = client.id() {
                while let Some(event) = self.next_event() {
                    if let ServerEvent::Connected { client_id, .. } = event
                        && client_id == id
                    {
                        return (id.raw(), client);
                    }
                }
                self.by_raw.insert(id.raw(), id);
                return (id.raw(), client);
            }
        }
        panic!("in-memory local client failed to complete admission");
    }

    /// Pumps queued frames between this in-memory server and a [`LocalClient`].
    pub fn pump_local_client(&mut self, client: &mut LocalClient) {
        let now = Instant::now();
        for _ in 0..8 {
            let _ = self.inner.tick(now);
            client.tick(now);
        }
    }

    /// Disconnects an in-memory [`LocalClient`] from this server.
    pub fn disconnect_local_client(&mut self, client_id: u64, client: &mut LocalClient) {
        let now = Instant::now();
        client.disconnect(now);
        self.disconnect(client_id, now);
    }

    pub fn poll(&mut self, now: Instant) -> Result<(), ServerError> {
        self.inner
            .poll(now)
            .map_err(|err| ServerError::TransportError(Some(err.to_string().into())))
    }

    pub fn flush(&mut self, now: Instant) -> Result<(), ServerError> {
        self.inner
            .flush(now)
            .map_err(|err| ServerError::TransportError(Some(err.to_string().into())))
    }

    pub fn next_event(&mut self) -> Option<ServerEvent<TransportIdentity>> {
        let event = self.inner.next_event()?;
        match &event {
            ServerEvent::Connected { client_id, .. } => {
                self.by_raw.insert(client_id.raw(), *client_id);
            }
            ServerEvent::Disconnected { client_id, .. } => {
                self.by_raw.remove(&client_id.raw());
            }
        }
        Some(event)
    }

    pub fn connected_clients_count(&self) -> usize {
        self.inner.connected_clients().len()
    }

    pub fn connected_client_ids(&self) -> Vec<u64> {
        self.inner
            .connected_clients()
            .map(|(id, _)| id.raw())
            .collect()
    }

    pub fn is_connected(&self, client_id: u64) -> bool {
        self.by_raw
            .get(&client_id)
            .is_some_and(|id| self.inner.player_id(*id).is_some())
    }

    pub fn stats(&self, client_id: u64, now: Instant) -> Option<ConnectionStats> {
        let id = *self.by_raw.get(&client_id)?;
        self.inner.stats(id, now)
    }

    pub fn receive(&mut self, client_id: u64, channel: ServerChannel) -> Option<Vec<u8>> {
        let id = *self.by_raw.get(&client_id)?;
        self.inner.receive_from(id, channel.into())
    }

    pub fn send(
        &mut self,
        client_id: u64,
        channel: ServerChannel,
        bytes: Vec<u8>,
    ) -> Result<(), ServerError> {
        let id = *self.by_raw.get(&client_id).ok_or_else(|| {
            ServerError::TransportError(Some(format!("Client {client_id} disconnected").into()))
        })?;
        self.inner
            .send(id, channel.into(), bytes)
            .map(|_| ())
            .map_err(|err| {
                ServerError::TransportError(Some(
                    format!("Send failed for client {client_id} on {channel:?}: {err}").into(),
                ))
            })
    }

    pub fn send_shared(
        &mut self,
        client_id: u64,
        channel: ServerChannel,
        bytes: Arc<[u8]>,
    ) -> Result<(), ServerError> {
        let id = *self.by_raw.get(&client_id).ok_or_else(|| {
            ServerError::TransportError(Some(format!("Client {client_id} disconnected").into()))
        })?;
        self.inner
            .send_shared(id, channel.into(), None, bytes)
            .map(|_| ())
            .map_err(|err| {
                ServerError::TransportError(Some(
                    format!("Send failed for client {client_id} on {channel:?}: {err}").into(),
                ))
            })
    }

    pub fn broadcast(&mut self, channel: ServerChannel, bytes: Vec<u8>) {
        let shared: Arc<[u8]> = Arc::from(bytes);
        let ids: Vec<ClientId> = self.inner.connected_clients().map(|(id, _)| id).collect();
        for id in ids {
            if let Err(err) = self
                .inner
                .send_shared(id, channel.into(), None, Arc::clone(&shared))
            {
                tracing::warn!(client_id = id.raw(), ?channel, %err, "Broadcast send failed");
            }
        }
    }

    pub fn broadcast_except(&mut self, except: u64, channel: ServerChannel, bytes: Vec<u8>) {
        let shared: Arc<[u8]> = Arc::from(bytes);
        let ids: Vec<ClientId> = self
            .inner
            .connected_clients()
            .filter_map(|(id, _)| (id.raw() != except).then_some(id))
            .collect();
        for id in ids {
            if let Err(err) = self
                .inner
                .send_shared(id, channel.into(), None, Arc::clone(&shared))
            {
                tracing::warn!(client_id = id.raw(), ?channel, %err, "Broadcast send failed");
            }
        }
    }

    pub fn disconnect(&mut self, client_id: u64, now: Instant) {
        if let Some(id) = self.by_raw.remove(&client_id) {
            let _ = self.inner.disconnect(id, now);
        }
    }

    pub fn disconnect_all(&mut self, now: Instant) {
        let _ = self.inner.disconnect_all(now);
        self.by_raw.clear();
    }
}

pub(super) fn server_config(app_state: &AppState) -> ServerConfig {
    let server = app_state.config.server_config();
    let limits = connection_limits(&app_state.config.app.network);
    ServerConfig {
        max_clients: server.max_clients.max(1),
        max_handshakes: server.max_clients.max(32),
        send_bytes: limits.send_bytes.saturating_mul(server.max_clients.max(1)),
        connection: limits,
    }
}
