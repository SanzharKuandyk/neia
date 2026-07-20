use std::net::SocketAddr;

use neia_shared::NetworkConfig;
use neia_shared::UserData;

#[derive(Clone)]
pub struct ClientConfig {
    pub network: NetworkConfig,
    pub user_data: UserData,
}

#[derive(Debug, Clone)]
pub enum ConnectTarget {
    Netcode(NetcodeConnectTarget),
    #[cfg(feature = "steam")]
    Steam(SteamConnectInfo),
}

#[derive(Debug, Clone)]
pub enum NetcodeConnectTarget {
    Remote(RemoteConnectInfo),
    Local(LocalConnectInfo),
}

#[derive(Debug, Clone)]
pub enum RemoteConnectInfo {
    Unsecure {
        server_addr: SocketAddr,
        protocol_id: u64,
    },
    SecureToken(Vec<u8>),
}

#[derive(Debug, Clone)]
pub struct LocalConnectInfo {
    pub server_addr: SocketAddr,
    pub protocol_id: u64,
}

#[cfg(feature = "steam")]
#[derive(Debug, Clone)]
pub struct SteamConnectInfo {
    pub app_id: u32,
    pub host_steam_id: u64,
}
