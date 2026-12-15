use std::net::SocketAddr;

use neia_shared::{JoinGrant, NetworkConfig, UserData};

#[derive(Clone)]
pub struct ClientConfig {
    pub network: NetworkConfig,
    pub user_data: UserData,
}

#[derive(Debug, Clone)]
pub enum ConnectTarget {
    Dtls(DtlsConnectTarget),
    #[cfg(feature = "steam")]
    Steam(SteamConnectInfo),
}

#[derive(Debug, Clone)]
pub enum DtlsConnectTarget {
    /// Authenticated join grant returned by the server's HTTP `/token` endpoint.
    Grant(JoinGrant),
    /// Direct pinned DTLS connection (used with `--no-auth` servers).
    Direct {
        server_addr: SocketAddr,
        fingerprint: [u8; 32],
    },
}

#[cfg(feature = "steam")]
#[derive(Debug, Clone)]
pub struct SteamConnectInfo {
    pub app_id: u32,
    pub host_steam_id: u64,
}
