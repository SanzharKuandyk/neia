use std::env;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use neia_shared::server::channel::ServerChannel;
use renet::{ChannelConfig, ConnectionConfig, RenetServer, SendType};
use renet_netcode::{
    NetcodeServerTransport, ServerAuthentication, ServerConfig as NetcodeServerConfig,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ServerConfigData {
    pub protocol_id: u64,
    pub max_memory_usage_bytes: usize,
    pub client_max_memory_usage_bytes: usize,
    pub available_bytes_per_tick: u64,
    pub max_clients: usize,
    pub port: u16,
    pub delta_time_ms: u64,
    pub token_expire_seconds: u64,
    pub timeout_seconds: i32,
    #[serde(default = "default_max_messages_per_tick")]
    pub max_messages_per_tick: usize,
    #[serde(default = "default_tick_latency_warn_ms")]
    pub tick_latency_warn_ms: u64,
    #[serde(default = "default_channel_resend_time_ms")]
    pub channel_resend_time_ms: u64,
}

fn default_max_messages_per_tick() -> usize {
    100
}

fn default_tick_latency_warn_ms() -> u64 {
    10
}

fn default_channel_resend_time_ms() -> u64 {
    300
}

/// A high‑level configuration struct for the game server.
#[derive(Default, Debug, Clone)]
pub struct ServerConfig {
    /// Private key for secure authentication.
    pub private_key: [u8; 32],
    /// Maximum memory per channel (bytes).
    pub server_max_memory_usage_bytes: usize,
    /// Maximum memory per client channel (bytes).
    pub client_max_memory_usage_bytes: usize,
    /// Available bandwidth per tick.
    pub available_bytes_per_tick: u64,
    /// How many simultaneous clients to support.
    pub max_clients: usize,
    /// Protocol identifier for netcode.
    pub protocol_id: u64,
    /// UDP bind port for the server.
    pub server_port: u16,
    /// Server loop iteration delta time
    pub delta_time: u64,
    /// ConnectToken expire time
    pub token_expire_seconds: u64,
    /// Game Server client timeout seconds
    pub timeout_seconds: i32,
    /// Maximum messages to process per tick per client
    pub max_messages_per_tick: usize,
    /// Tick latency warning threshold (milliseconds)
    pub tick_latency_warn_ms: u64,
    /// Channel message resend time (milliseconds) for ReliableOrdered
    pub channel_resend_time_ms: u64,
}

impl ServerConfig {
    /// Build a new `ServerConfig` reading from environment variables (for main.rs testing)
    pub fn new() -> Self {
        let private_key: [u8; 32] = rand::random();

        let protocol_id = env::var("GAME_SERVER_PROTOCOL_ID")
            .expect("Failed to load `GAME_SERVER_PROTOCOL_ID` environment variable")
            .parse()
            .expect("Failed to parse `GAME_SERVER_PROTOCOL_ID` environment variable as u64");

        let server_max_memory_usage_bytes = env::var("GAME_SERVER_MAX_MEMORY_USAGE_BYTES")
            .expect("Failed to load `GAME_SERVER_MAX_MEMORY_USAGE_BYTES` environment variable.")
            .parse()
            .expect(
                "Failed to parse `GAME_SERVER_MAX_MEMORY_USAGE_BYTES` environment variable as usize.",
            );

        let client_max_memory_usage_bytes = env::var("GAME_CLIENT_MAX_MEMORY_USAGE_BYTES")
            .expect("Failed to load `GAME_CLIENT_MAX_MEMORY_USAGE_BYTES` environment variable.")
            .parse()
            .expect(
                "Failed to parse `GAME_CLIENT_MAX_MEMORY_USAGE_BYTES` environment variable as usize.",
            );

        let available_bytes_per_tick = env::var("GAME_SERVER_AVAILABLE_BYTES_PER_TICK")
            .expect("Failed to load `GAME_SERVER_AVAILABLE_BYTES_PER_TICK` environment variable.")
            .parse()
            .expect("Failed to parse `GAME_SERVER_AVAILABLE_BYTES_PER_TICK` environment variable as u64.");

        let max_clients = env::var("GAME_SERVER_MAX_CLIENTS")
            .expect("Failed to load `GAME_SERVER_MAX_CLIENTS` environment variable.")
            .parse()
            .expect("Failed to parse `GAME_SERVER_MAX_CLIENTS` environment variable as usize.");

        let server_port = env::var("GAME_SERVER_PORT")
            .expect("Failed to load `GAME_SERVER_PORT` environment variable.")
            .parse()
            .expect("Failed to parse `GAME_SERVER_PORT` environment variable as usize.");

        let delta_time = env::var("GAME_SERVER_DELTA_TIME_MS")
            .expect("Failed to load `GAME_SERVER_DELTA_TIME_MS` environment variable.")
            .parse()
            .expect("Failed to parse `GAME_SERVER_DELTA_TIME_MS` environment variable as usize.");

        let token_expire_seconds = env::var("GAME_SERVER_TOKEN_EXPIRE_SECONDS")
            .expect("Failed to load `GAME_SERVER_TOKEN_EXPIRE_SECONDS` environment variable.")
            .parse()
            .expect(
                "Failed to parse `GAME_SERVER_TOKEN_EXPIRE_SECONDS` environment variable as usize.",
            );

        let timeout_seconds = env::var("GAME_SERVER_TIMEOUT_SECONDS")
            .expect("Failed to load `GAME_SERVER_TIMEOUT_SECONDS` environment variable.")
            .parse()
            .expect("Failed to parse `GAME_SERVER_TIMEOUT_SECONDS` environment variable.");

        let max_messages_per_tick = env::var("GAME_SERVER_MAX_MESSAGES_PER_TICK")
            .unwrap_or_else(|_| "100".to_string())
            .parse()
            .expect("Failed to parse `GAME_SERVER_MAX_MESSAGES_PER_TICK` environment variable as usize.");

        let tick_latency_warn_ms = env::var("GAME_SERVER_TICK_LATENCY_WARN_MS")
            .unwrap_or_else(|_| "10".to_string())
            .parse()
            .expect(
                "Failed to parse `GAME_SERVER_TICK_LATENCY_WARN_MS` environment variable as u64.",
            );

        let channel_resend_time_ms = env::var("GAME_SERVER_CHANNEL_RESEND_TIME_MS")
            .unwrap_or_else(|_| "300".to_string())
            .parse()
            .expect(
                "Failed to parse `GAME_SERVER_CHANNEL_RESEND_TIME_MS` environment variable as u64.",
            );

        ServerConfig {
            private_key,
            server_max_memory_usage_bytes,
            client_max_memory_usage_bytes,
            available_bytes_per_tick,
            max_clients,
            protocol_id,
            server_port,
            delta_time,
            token_expire_seconds,
            timeout_seconds,
            max_messages_per_tick,
            tick_latency_warn_ms,
            channel_resend_time_ms,
        }
    }

    /// Create ServerConfig from deserialized data (for config file loading)
    /// Note: private_key is always generated randomly for security
    pub fn from_data(data: ServerConfigData) -> Self {
        Self {
            private_key: rand::random(),
            server_max_memory_usage_bytes: data.max_memory_usage_bytes,
            client_max_memory_usage_bytes: data.client_max_memory_usage_bytes,
            available_bytes_per_tick: data.available_bytes_per_tick,
            max_clients: data.max_clients,
            protocol_id: data.protocol_id,
            server_port: data.port,
            delta_time: data.delta_time_ms,
            token_expire_seconds: data.token_expire_seconds,
            timeout_seconds: data.timeout_seconds,
            max_messages_per_tick: data.max_messages_per_tick,
            tick_latency_warn_ms: data.tick_latency_warn_ms,
            channel_resend_time_ms: data.channel_resend_time_ms,
        }
    }

    /// Create both the `RenetServer` and `NetcodeServerTransport` instances.
    pub fn build_transport(&self, no_auth: bool) -> (RenetServer, NetcodeServerTransport) {
        // Channel configs
        let channels = vec![
            ChannelConfig {
                channel_id: ServerChannel::Gameplay.into(),
                max_memory_usage_bytes: self.server_max_memory_usage_bytes,
                send_type: SendType::ReliableOrdered {
                    resend_time: Duration::from_millis(self.channel_resend_time_ms),
                },
            },
            ChannelConfig {
                channel_id: ServerChannel::Snapshots.into(),
                max_memory_usage_bytes: self.server_max_memory_usage_bytes,
                // Might change to Ordered idk
                send_type: SendType::ReliableUnordered {
                    resend_time: Duration::from_millis(self.channel_resend_time_ms),
                },
            },
            ChannelConfig {
                channel_id: ServerChannel::Chat.into(),
                max_memory_usage_bytes: self.server_max_memory_usage_bytes,
                send_type: SendType::Unreliable,
            },
            ChannelConfig {
                channel_id: ServerChannel::Errors.into(),
                max_memory_usage_bytes: self.server_max_memory_usage_bytes,
                send_type: SendType::Unreliable,
            },
        ];

        let connection_cfg = ConnectionConfig {
            available_bytes_per_tick: self.available_bytes_per_tick,
            server_channels_config: channels.clone(),
            client_channels_config: channels,
        };

        let server = RenetServer::new(connection_cfg);

        // Bind UDP socket
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), self.server_port);
        let socket = UdpSocket::bind(addr).expect("Failed to bind UDP socket for RenetServer");

        // Authentication
        let authentication = if !no_auth {
            ServerAuthentication::Secure {
                private_key: self.private_key,
            }
        } else {
            ServerAuthentication::Unsecure
        };

        // Netcode transport config
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("Time went backwards");
        let net_cfg = NetcodeServerConfig {
            current_time: now,
            max_clients: self.max_clients,
            protocol_id: self.protocol_id,
            public_addresses: vec![addr],
            authentication,
        };

        let transport = NetcodeServerTransport::new(net_cfg, socket)
            .expect("Failed to create NetcodeServerTransport");

        (server, transport)
    }
}
