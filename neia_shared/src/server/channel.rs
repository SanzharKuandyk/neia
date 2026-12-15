use sapsan::{Limits, ReliableOrdered, ReliableUnordered, Unreliable, channels};
use serde::{Deserialize, Serialize};

use crate::NetworkConfig;

const CHANNEL_RECEIVE_BYTES_TOTAL: usize =
    1024 * 1024 + 1024 * 1024 + 64 * 1024 + 64 * 1024 + 64 * 1024;

channels! {
    /// Compile-time Sapsan channel layout agreed by both `neia_client` and `neia_server`.
    pub struct NeiaChannels {
        GAMEPLAY = 0 => ReliableOrdered {
            send_slots: 256,
            send_bytes: 1024 * 1024,
            max_message_bytes: 256 * 1024,
            receive_slots: 64,
            receive_bytes: 1024 * 1024,
        },
        SNAPSHOTS = 1 => ReliableUnordered {
            send_slots: 64,
            send_bytes: 1024 * 1024,
            max_message_bytes: 256 * 1024,
            receive_slots: 32,
            receive_bytes: 1024 * 1024,
        },
        CHAT = 2 => Unreliable {
            send_slots: 64,
            send_bytes: 64 * 1024,
            max_message_bytes: 4 * 1024,
            receive_slots: 32,
            receive_bytes: 64 * 1024,
        },
        ERRORS = 3 => Unreliable {
            send_slots: 64,
            send_bytes: 64 * 1024,
            max_message_bytes: 4 * 1024,
            receive_slots: 32,
            receive_bytes: 64 * 1024,
        },
        CONNECTION = 4 => ReliableOrdered {
            send_slots: 16,
            send_bytes: 64 * 1024,
            max_message_bytes: 4 * 1024,
            receive_slots: 16,
            receive_bytes: 64 * 1024,
        },
    }
}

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
            ServerChannel::Gameplay => NeiaChannels::GAMEPLAY,
            ServerChannel::Snapshots => NeiaChannels::SNAPSHOTS,
            ServerChannel::Chat => NeiaChannels::CHAT,
            ServerChannel::Errors => NeiaChannels::ERRORS,
            ServerChannel::Connection => NeiaChannels::CONNECTION,
        }
    }
}

/// Computes per-connection Sapsan byte budgets from the runtime [`NetworkConfig`].
pub fn connection_limits(network: &NetworkConfig) -> Limits {
    let configured_bytes = network
        .gameplay_channel_memory_bytes
        .saturating_add(network.snapshots_channel_memory_bytes)
        .saturating_add(network.chat_channel_memory_bytes)
        .saturating_add(network.errors_channel_memory_bytes)
        .saturating_add(network.connection_channel_memory_bytes);
    Limits {
        send_bytes: configured_bytes.max(CHANNEL_RECEIVE_BYTES_TOTAL),
        receive_bytes: configured_bytes.max(CHANNEL_RECEIVE_BYTES_TOTAL),
        ..Limits::default()
    }
}
