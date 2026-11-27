use std::sync::Arc;
use std::time::Duration;

pub use neia_shared::server::channel::connection_config;
use neia_shared::{ServerError, TransportMode};
use renet2::RenetServer;
use uuid::Uuid;

use crate::AppState;

mod netcode;
#[cfg(feature = "steam")]
mod steam;

use netcode::NetcodeTransport;
#[cfg(feature = "steam")]
use steam::SteamTransport;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportIdentity {
    pub id: Uuid,
    pub name: String,
}

pub enum ServerTransport {
    Netcode(Box<NetcodeTransport>),
    #[cfg(feature = "steam")]
    Steam(Box<SteamTransport>),
}

impl ServerTransport {
    pub fn new(app_state: &Arc<AppState>) -> Result<(RenetServer, Self), ServerError> {
        match app_state.config.app.transport.mode {
            TransportMode::Netcode => NetcodeTransport::new(app_state)
                .map(|(server, transport)| (server, Self::Netcode(Box::new(transport)))),
            #[cfg(feature = "steam")]
            TransportMode::Steam => SteamTransport::new(app_state)
                .map(|(server, transport)| (server, Self::Steam(Box::new(transport)))),
            #[cfg(not(feature = "steam"))]
            TransportMode::Steam => Err(ServerError::ConfigurationError {
                config_type: Some("transport".into()),
                reason: "Steam mode requires building neia_server with `--features steam`".into(),
            }),
        }
    }

    pub fn update(
        &mut self,
        delta_time: Duration,
        server: &mut RenetServer,
    ) -> Result<(), ServerError> {
        match self {
            Self::Netcode(transport) => transport.update(delta_time, server),
            #[cfg(feature = "steam")]
            Self::Steam(transport) => transport.update(server),
        }
    }

    pub fn send_packets(&mut self, server: &mut RenetServer) -> Result<(), ServerError> {
        match self {
            Self::Netcode(transport) => transport.send_packets(server),
            #[cfg(feature = "steam")]
            Self::Steam(transport) => transport.send_packets(server),
        }
    }

    pub fn identity(&self, client_id: u64) -> Option<TransportIdentity> {
        match self {
            Self::Netcode(transport) => transport.identity(client_id),
            #[cfg(feature = "steam")]
            Self::Steam(transport) => transport.identity(client_id),
        }
    }

    pub fn disconnect_all(&mut self, server: &mut RenetServer) {
        match self {
            Self::Netcode(transport) => transport.disconnect_all(server),
            #[cfg(feature = "steam")]
            Self::Steam(transport) => transport.disconnect_all(server),
        }
    }
}
