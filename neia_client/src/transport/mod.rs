use std::time::Duration;

use neia_shared::{NetworkConfig, UserData};
use renet::RenetClient;

use crate::config::ConnectTarget;
use crate::error::ClientError;

mod netcode;
#[cfg(feature = "steam")]
mod steam;

use netcode::NetcodeTransport;
#[cfg(feature = "steam")]
use steam::SteamTransport;

pub(crate) enum ClientTransport {
    Netcode(Box<NetcodeTransport>),
    #[cfg(feature = "steam")]
    Steam(Box<SteamTransport>),
}

impl ClientTransport {
    pub(crate) fn new(
        network: &NetworkConfig,
        target: ConnectTarget,
        user_data: &UserData,
        current_time: Duration,
    ) -> Result<(RenetClient, Self), ClientError> {
        match target {
            ConnectTarget::Netcode(target) => {
                NetcodeTransport::new(network, target, user_data, current_time)
                    .map(|(client, transport)| (client, Self::Netcode(Box::new(transport))))
            }
            #[cfg(feature = "steam")]
            ConnectTarget::Steam(info) => SteamTransport::new(network, info)
                .map(|(client, transport)| (client, Self::Steam(Box::new(transport)))),
        }
    }

    pub(crate) fn update(
        &mut self,
        dt: Duration,
        client: &mut RenetClient,
    ) -> Result<(), ClientError> {
        match self {
            Self::Netcode(transport) => transport.update(dt, client),
            #[cfg(feature = "steam")]
            Self::Steam(transport) => transport.update(client),
        }
    }

    pub(crate) fn send_packets(&mut self, client: &mut RenetClient) -> Result<(), ClientError> {
        match self {
            Self::Netcode(transport) => transport.send_packets(client),
            #[cfg(feature = "steam")]
            Self::Steam(transport) => transport.send_packets(client),
        }
    }

    pub(crate) fn disconnect(&mut self) {
        match self {
            Self::Netcode(transport) => transport.disconnect(),
            #[cfg(feature = "steam")]
            Self::Steam(transport) => transport.disconnect(),
        }
    }

    pub(crate) fn disconnect_reason(&self) -> Option<String> {
        match self {
            Self::Netcode(transport) => transport.disconnect_reason(),
            #[cfg(feature = "steam")]
            Self::Steam(transport) => transport.disconnect_reason(),
        }
    }
}

pub(crate) fn connection_config(network: &NetworkConfig) -> renet::ConnectionConfig {
    use std::time::Duration;

    use neia_shared::server::channel::ServerChannel;
    use renet::{ChannelConfig, ConnectionConfig, SendType};

    let mut channels = vec![
        ChannelConfig {
            channel_id: ServerChannel::Gameplay.into(),
            max_memory_usage_bytes: network.gameplay_channel_memory_bytes,
            send_type: SendType::ReliableOrdered {
                resend_time: Duration::from_millis(network.resend_time_ms),
            },
        },
        ChannelConfig {
            channel_id: ServerChannel::Snapshots.into(),
            max_memory_usage_bytes: network.snapshots_channel_memory_bytes,
            send_type: SendType::ReliableUnordered {
                resend_time: Duration::from_millis(network.resend_time_ms),
            },
        },
        ChannelConfig {
            channel_id: ServerChannel::Chat.into(),
            max_memory_usage_bytes: network.chat_channel_memory_bytes,
            send_type: SendType::Unreliable,
        },
        ChannelConfig {
            channel_id: ServerChannel::Errors.into(),
            max_memory_usage_bytes: network.errors_channel_memory_bytes,
            send_type: SendType::Unreliable,
        },
    ];
    channels.push(ChannelConfig {
        channel_id: ServerChannel::Connection.into(),
        max_memory_usage_bytes: network.connection_channel_memory_bytes,
        send_type: SendType::ReliableOrdered {
            resend_time: Duration::from_millis(network.resend_time_ms),
        },
    });

    ConnectionConfig {
        available_bytes_per_tick: network.available_bytes_per_tick,
        server_channels_config: channels.clone(),
        client_channels_config: channels,
    }
}
