use std::time::Instant;

use neia_shared::{NetworkConfig, server::channel::connection_limits};
use sapsan::{
    SteamClient,
    steamworks::{Client, SteamId},
};

use crate::{config::SteamConnectInfo, error::ClientError};

use super::{NeiaClientTransport, SapsanClient};

pub(crate) fn connect(
    network: &NetworkConfig,
    info: SteamConnectInfo,
    now: Instant,
) -> Result<SapsanClient, ClientError> {
    let steam = Client::init_app(info.app_id)
        .map_err(|err| ClientError::Network(format!("Failed to initialize Steam: {err}")))?;
    steam.networking_utils().init_relay_network_access();
    let host = SteamId::from_raw(info.host_steam_id);
    let transport = SteamClient::connect_p2p(&steam, host, 0)
        .map_err(|err| ClientError::Network(format!("Failed to connect Steam transport: {err}")))?;

    SapsanClient::with_transport(
        NeiaClientTransport::Steam(Box::new(transport)),
        &[],
        connection_limits(network),
        now,
    )
    .map_err(|err| ClientError::Network(err.to_string()))
}
