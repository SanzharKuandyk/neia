use std::sync::Arc;

use neia_shared::ServerError;
use sapsan::{
    AccessPermission, SteamServer, SteamServerConfig,
    steamworks::{Client, SteamId},
};
use uuid::Uuid;

use crate::AppState;

use super::{NeiaServerTransport, SapsanServer, TransportIdentity, server_config};

pub(super) fn bind(app_state: &Arc<AppState>) -> Result<SapsanServer, ServerError> {
    let app_id = app_state.config.app.transport.steam_app_id.ok_or_else(|| {
        ServerError::ConfigurationError {
            config_type: Some("transport".into()),
            reason: "Steam mode requires a Steam app ID".into(),
        }
    })?;
    let steam = Client::init_app(app_id).map_err(|err| {
        ServerError::InitializationError(Some(format!("Failed to initialize Steam: {err}").into()))
    })?;
    steam.networking_utils().init_relay_network_access();

    let transport = SteamServer::new(
        &steam,
        SteamServerConfig {
            max_clients: app_state.config.server_config().max_clients,
            access_permission: AccessPermission::Public,
            virtual_port: 0,
        },
    )
    .map_err(|err| {
        ServerError::InitializationError(Some(
            format!("Failed to create Steam transport: {err}").into(),
        ))
    })?;

    tracing::info!(
        app_id,
        host_steam_id = steam.user().steam_id().raw(),
        "Steam host initialized"
    );

    let steam_for_auth = steam.clone();
    SapsanServer::with_transport(
        NeiaServerTransport::Steam(Box::new(transport)),
        server_config(app_state),
        move |identity, _| {
            let raw = u64::from_le_bytes(identity?.try_into().ok()?);
            let steam_id = SteamId::from_raw(raw);
            let friends = steam_for_auth.friends();
            let _ = friends.request_user_information(steam_id, true);
            let mut name = friends.get_friend(steam_id).name();
            if name.trim().is_empty() {
                name = format!("steam_{raw}");
            }
            Some(TransportIdentity {
                id: Uuid::new_v5(&Uuid::NAMESPACE_OID, format!("steam:{raw}").as_bytes()),
                name,
            })
        },
    )
    .map_err(|err| {
        ServerError::InitializationError(Some(
            format!("Failed to initialize Sapsan Steam server: {err}").into(),
        ))
    })
}
