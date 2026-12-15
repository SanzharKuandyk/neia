use std::{
    collections::{BTreeMap, VecDeque},
    io,
    sync::{Arc, Mutex},
    time::Instant,
};

use neia_shared::server::channel::{NeiaChannels, ServerChannel};
use sapsan::{
    Client, ClientId, DefaultProfile, Limits,
    transport::{
        ClientTransport, ClientTransportEvent, PeerId, ServerTransport, ServerTransportEvent,
        TransportError,
    },
};

#[derive(Default)]
pub(super) struct Pipe {
    client_to_server: VecDeque<Vec<u8>>,
    server_to_client: VecDeque<Vec<u8>>,
    server_notified: bool,
    closed: bool,
}

#[derive(Default)]
pub struct MemoryServerTransport {
    peers: BTreeMap<PeerId, Arc<Mutex<Pipe>>>,
    next_peer: u64,
}

impl MemoryServerTransport {
    pub(super) fn attach_peer(&mut self) -> Arc<Mutex<Pipe>> {
        self.next_peer += 1;
        let peer = PeerId(self.next_peer);
        let pipe = Arc::new(Mutex::new(Pipe::default()));
        self.peers.insert(peer, Arc::clone(&pipe));
        pipe
    }
}

impl ServerTransport for MemoryServerTransport {
    fn poll(
        &mut self,
        _now: Instant,
        on_event: &mut dyn FnMut(ServerTransportEvent<'_>),
    ) -> io::Result<()> {
        let mut disconnected = Vec::new();
        for (&peer, pipe) in &self.peers {
            let (notify, closed, packets) = {
                let mut guard = pipe.lock().unwrap();
                let notify = !guard.server_notified;
                guard.server_notified = true;
                let packets: Vec<Vec<u8>> = guard.client_to_server.drain(..).collect();
                (notify, guard.closed, packets)
            };
            if notify {
                on_event(ServerTransportEvent::Connected {
                    peer,
                    identity: None,
                });
            }
            for bytes in packets {
                on_event(ServerTransportEvent::Plaintext {
                    peer,
                    bytes: &bytes,
                });
            }
            if closed {
                disconnected.push(peer);
            }
        }
        for peer in disconnected {
            self.peers.remove(&peer);
            on_event(ServerTransportEvent::Disconnected {
                peer,
                error: TransportError::Closed,
            });
        }
        Ok(())
    }

    fn can_send(&self, peer: PeerId) -> bool {
        self.peers
            .get(&peer)
            .is_some_and(|pipe| !pipe.lock().unwrap().closed)
    }

    fn send(&mut self, peer: PeerId, plaintext: &[u8]) -> Result<(), TransportError> {
        let Some(pipe) = self.peers.get(&peer) else {
            return Err(TransportError::Closed);
        };
        let mut guard = pipe.lock().unwrap();
        if guard.closed {
            return Err(TransportError::Closed);
        }
        guard.server_to_client.push_back(plaintext.to_vec());
        Ok(())
    }

    fn flush_peer(&mut self, _peer: PeerId) -> io::Result<bool> {
        Ok(true)
    }

    fn close_peer(&mut self, peer: PeerId) {
        if let Some(pipe) = self.peers.remove(&peer) {
            pipe.lock().unwrap().closed = true;
        }
    }
}

pub struct MemoryClientTransport(Arc<Mutex<Pipe>>);

impl ClientTransport for MemoryClientTransport {
    fn poll(
        &mut self,
        _now: Instant,
        on_event: &mut dyn FnMut(ClientTransportEvent<'_>),
    ) -> io::Result<()> {
        let (closed, packets) = {
            let mut guard = self.0.lock().unwrap();
            let packets: Vec<Vec<u8>> = guard.server_to_client.drain(..).collect();
            (guard.closed, packets)
        };
        for bytes in packets {
            on_event(ClientTransportEvent::Plaintext(&bytes));
        }
        if closed {
            on_event(ClientTransportEvent::Disconnected(TransportError::Closed));
        }
        Ok(())
    }

    fn can_send(&self) -> bool {
        !self.0.lock().unwrap().closed
    }

    fn send(&mut self, plaintext: &[u8]) -> Result<(), TransportError> {
        let mut guard = self.0.lock().unwrap();
        if guard.closed {
            return Err(TransportError::Closed);
        }
        guard.client_to_server.push_back(plaintext.to_vec());
        Ok(())
    }

    fn flush(&mut self) -> io::Result<bool> {
        Ok(true)
    }

    fn close(&mut self) {
        self.0.lock().unwrap().closed = true;
    }
}

/// In-memory Sapsan client used by `neia_server` tests.
pub struct LocalClient {
    inner: Client<NeiaChannels, DefaultProfile, MemoryClientTransport>,
}

impl LocalClient {
    pub(super) fn new(pipe: Arc<Mutex<Pipe>>, credential: &[u8], now: Instant) -> Self {
        let limits = Limits {
            send_bytes: 4 * 1024 * 1024,
            receive_bytes: 4 * 1024 * 1024,
            ..Limits::default()
        };
        let inner = Client::with_transport(MemoryClientTransport(pipe), credential, limits, now)
            .expect("in-memory local client should initialize");
        Self { inner }
    }

    pub fn id(&self) -> Option<ClientId> {
        self.inner.id()
    }

    pub fn tick(&mut self, now: Instant) {
        let _ = self.inner.tick(now);
    }

    pub fn receive_message(&mut self, channel: ServerChannel) -> Option<Vec<u8>> {
        self.inner.receive(channel.into())
    }

    pub fn disconnect(&mut self, now: Instant) {
        let _ = self.inner.disconnect(now);
    }
}
