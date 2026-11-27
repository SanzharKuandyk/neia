use std::time::Duration;

use crate::NetworkConfig;
use renet2::{ChannelConfig, ConnectionConfig, SendType};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ServerChannel {
    Gameplay,
    Snapshots,
    Chat,
    Errors,
    Connection,
}

impl From<ServerChannel> for u8 {
    fn from(channel: ServerChannel) -> u8 {
        match channel {
            ServerChannel::Gameplay => 0,
            ServerChannel::Snapshots => 1,
            ServerChannel::Chat => 2,
            ServerChannel::Errors => 3,
            ServerChannel::Connection => 4,
        }
    }
}

pub const UDP_SOCKET_ID: u8 = 0;

pub fn connection_config(network: &NetworkConfig) -> ConnectionConfig {
    let channels = vec![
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
            send_type: SendType::Unreliable {
                ordered_reliable_substrate: false,
            },
        },
        ChannelConfig {
            channel_id: ServerChannel::Errors.into(),
            max_memory_usage_bytes: network.errors_channel_memory_bytes,
            send_type: SendType::Unreliable {
                ordered_reliable_substrate: false,
            },
        },
        ChannelConfig {
            channel_id: ServerChannel::Connection.into(),
            max_memory_usage_bytes: network.connection_channel_memory_bytes,
            send_type: SendType::ReliableOrdered {
                resend_time: Duration::from_millis(network.resend_time_ms),
            },
        },
    ];

    ConnectionConfig {
        ack_config: Default::default(),
        available_bytes_per_tick: network.available_bytes_per_tick,
        server_channels_config: channels.clone(),
        client_channels_config: channels,
    }
}
