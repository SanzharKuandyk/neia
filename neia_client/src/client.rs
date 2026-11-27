use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neia_shared::client::message::{Message, encode_message};
use neia_shared::server::channel::ServerChannel;
use neia_shared::server::delta::Delta;
use neia_shared::{JoinResponse, JoinSnapshot, NetworkConfig, UserData};
use renet2::RenetClient;

use crate::config::{ClientConfig, ConnectTarget, NetcodeConnectTarget, RemoteConnectInfo};
use crate::error::{ClientError, ClientStatus};
use crate::events::{ClientEvent, IncomingBatch};
use crate::{poll, transport};

pub struct Client {
    user_data: UserData,
    client: RenetClient,
    transport: transport::ClientTransport,
    last_poll: Instant,
    last_status: ClientStatus,
    hello_sent: bool,
    joined_at: Option<u64>,
}

impl Client {
    pub fn connect(config: ClientConfig, target: ConnectTarget) -> Result<Self, ClientError> {
        let ClientConfig { network, user_data } = config;
        let current_time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|err| ClientError::Network(err.to_string()))?;
        let (client, transport) =
            transport::ClientTransport::new(&network, target, &user_data, current_time)?;

        Ok(Self {
            user_data,
            client,
            transport,
            last_poll: Instant::now(),
            last_status: ClientStatus::Connecting,
            hello_sent: false,
            joined_at: None,
        })
    }

    /// Opens the secure Netcode connection described by an HTTP join response.
    pub fn connect_with_grant(
        network: NetworkConfig,
        grant: &JoinResponse,
    ) -> Result<Self, ClientError> {
        let bytes =
            hex::decode(&grant.token).map_err(|err| ClientError::Decode(err.to_string()))?;
        Self::connect(
            ClientConfig {
                network,
                user_data: grant.user.clone(),
            },
            ConnectTarget::Netcode(NetcodeConnectTarget::Remote(
                RemoteConnectInfo::SecureToken(bytes),
            )),
        )
    }

    pub fn disconnect(&mut self) -> Result<(), ClientError> {
        self.client.disconnect();
        self.transport.disconnect();
        self.last_status = ClientStatus::Disconnected;
        Ok(())
    }

    pub fn user_data(&self) -> &UserData {
        &self.user_data
    }

    /// Connection status observed by the most recent poll or explicit disconnect.
    pub fn status(&self) -> &ClientStatus {
        &self.last_status
    }

    pub fn round_trip_time(&self) -> Duration {
        Duration::from_secs_f64(self.client.rtt())
    }

    pub fn poll_events(&mut self) -> (Vec<ClientEvent>, Vec<IncomingBatch>) {
        let mut events = poll::update_connection(
            &mut self.client,
            &mut self.transport,
            &mut self.last_poll,
            &mut self.last_status,
            &self.user_data,
            &mut self.hello_sent,
        );
        let mut batches = Vec::new();
        poll::collect_channel_batches(
            &mut self.client,
            ServerChannel::Gameplay,
            &mut events,
            &mut batches,
        );
        batches.retain_mut(|batch| self.accept_batch(batch, &mut events));
        poll::collect_channel_batches(
            &mut self.client,
            ServerChannel::Errors,
            &mut events,
            &mut batches,
        );
        if let Some(join_tick) = self.joined_at {
            for channel in [ServerChannel::Snapshots, ServerChannel::Chat] {
                poll::collect_channel_batches(&mut self.client, channel, &mut events, &mut batches);
            }
            batches.retain(|batch| batch.tick >= join_tick);
        } else {
            batches.clear();
        }
        (events, batches)
    }

    fn accept_batch(&mut self, batch: &mut IncomingBatch, events: &mut Vec<ClientEvent>) -> bool {
        if let Some(tick) = self.joined_at {
            return batch.tick >= tick;
        }
        let Some(first) = batch.deltas.first() else {
            return false;
        };
        if batch.channel != ServerChannel::Gameplay || first.delta_type != JoinSnapshot::NAME {
            return false;
        }
        match JoinSnapshot::from_bytes(&first.data) {
            Ok(snapshot) => {
                self.user_data = snapshot.user.clone();
                self.joined_at = Some(batch.tick);
                events.push(ClientEvent::Joined {
                    tick: batch.tick,
                    snapshot,
                });
                batch.deltas.remove(0);
                !batch.deltas.is_empty()
            }
            Err(error) => {
                events.push(ClientEvent::Error(neia_shared::ServerError::DecodeError(
                    Some(error.to_string().into()),
                )));
                self.client.disconnect();
                self.transport.disconnect();
                false
            }
        }
    }

    pub fn send_system_message<M: Message>(&mut self, msg: &M) -> Result<(), ClientError> {
        self.send(msg)
    }

    pub fn send_game_message<M: Message>(&mut self, msg: &M) -> Result<(), ClientError> {
        self.send(msg)
    }

    /// Queues a reliable, ordered system or game message.
    pub fn send<M: Message>(&mut self, msg: &M) -> Result<(), ClientError> {
        if self.client.is_disconnected() {
            return Err(ClientError::Network("Client disconnected".into()));
        }
        let bytes = encode_message(msg).map_err(|err| ClientError::Protocol(err.to_string()))?;
        if !self
            .client
            .can_send_message(ServerChannel::Gameplay, bytes.len())
        {
            return Err(ClientError::Network(
                "Insufficient gameplay send capacity".into(),
            ));
        }
        self.client.send_message(ServerChannel::Gameplay, bytes);
        Ok(())
    }
}
