use std::sync::Arc;

use neia_shared::ServerError;
use renet::RenetServer;
use renet_steam::{
    AccessPermission, SteamServerConfig, SteamServerTransport,
    steamworks::{Client, SteamId},
};
use uuid::Uuid;

use crate::AppState;

use super::{TransportIdentity, connection_config};

pub struct SteamTransport {
    client: Client,
    transport: SteamServerTransport,
}

impl SteamTransport {
    pub fn new(app_state: &Arc<AppState>) -> Result<(RenetServer, Self), ServerError> {
        let app_id = app_state.config.app.transport.steam_app_id.ok_or_else(|| {
            ServerError::ConfigurationError {
                config_type: Some("transport".into()),
                reason: "Steam mode requires a Steam app ID".into(),
            }
        })?;
        let client = Client::init_app(app_id).map_err(|err| {
            ServerError::InitializationError(Some(
                format!("Failed to initialize Steam: {err}").into(),
            ))
        })?;
        client.networking_utils().init_relay_network_access();
        let transport = SteamServerTransport::new(
            client.clone(),
            SteamServerConfig {
                max_clients: app_state.config.server_config().max_clients,
                access_permission: AccessPermission::Public,
            },
        )
        .map_err(|err| {
            ServerError::InitializationError(Some(
                format!("Failed to create Steam transport: {err}").into(),
            ))
        })?;
        let server = RenetServer::new(connection_config(&app_state.config.app.network));
        tracing::info!(
            app_id,
            host_steam_id = client.user().steam_id().raw(),
            "Steam host initialized"
        );
        Ok((server, Self { client, transport }))
    }

    pub fn update(&mut self, server: &mut RenetServer) -> Result<(), ServerError> {
        self.client.run_callbacks();
        self.transport.update(server);
        Ok(())
    }

    pub fn send_packets(&mut self, server: &mut RenetServer) -> Result<(), ServerError> {
        self.transport.send_packets(server);
        Ok(())
    }

    pub fn identity(&self, client_id: u64) -> Option<TransportIdentity> {
        let steam_id = SteamId::from_raw(client_id);
        let friends = self.client.friends();
        let _ = friends.request_user_information(steam_id, true);
        let mut name = friends.get_friend(steam_id).name();
        if name.trim().is_empty() {
            name = format!("steam_{client_id}");
        }
        Some(TransportIdentity {
            id: Uuid::new_v5(
                &Uuid::NAMESPACE_OID,
                format!("steam:{client_id}").as_bytes(),
            ),
            name,
        })
    }

    pub fn disconnect_all(&mut self, server: &mut RenetServer) {
        self.transport.disconnect_all(server, true);
    }
}
