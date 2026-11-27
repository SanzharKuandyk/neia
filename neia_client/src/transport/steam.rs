use neia_shared::NetworkConfig;
use renet2::RenetClient;
use renet2_steam::{
    SteamClientTransport,
    steamworks::{Client, SteamId},
};

use crate::config::SteamConnectInfo;
use crate::error::ClientError;

use super::connection_config;

pub(crate) struct SteamTransport {
    client: Client,
    transport: SteamClientTransport,
}

impl SteamTransport {
    pub(crate) fn new(
        network: &NetworkConfig,
        info: SteamConnectInfo,
    ) -> Result<(RenetClient, Self), ClientError> {
        let client = Client::init_app(info.app_id)
            .map_err(|err| ClientError::Network(format!("Failed to initialize Steam: {err}")))?;
        client.networking_utils().init_relay_network_access();
        let host = SteamId::from_raw(info.host_steam_id);
        let transport = SteamClientTransport::new(&client, &host).map_err(|err| {
            ClientError::Network(format!("Failed to connect Steam transport: {err}"))
        })?;
        let renet = RenetClient::new(connection_config(network), false);
        Ok((renet, Self { client, transport }))
    }

    pub(crate) fn update(&mut self, client: &mut RenetClient) -> Result<(), ClientError> {
        self.client.run_callbacks();
        self.transport.update(client);
        Ok(())
    }

    pub(crate) fn send_packets(&mut self, client: &mut RenetClient) -> Result<(), ClientError> {
        self.transport
            .send_packets(client)
            .map_err(|err| ClientError::Network(err.to_string()))
    }

    pub(crate) fn disconnect(&mut self) {
        self.transport.disconnect();
    }

    pub(crate) fn disconnect_reason(&self) -> Option<String> {
        self.transport
            .disconnect_reason()
            .map(|reason| format!("{reason:?}"))
    }
}
