use neia_shared::server::channel::connection_config;
use std::time::Duration;

use neia_shared::{NetworkConfig, UserData};
use renet2::RenetClient;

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
