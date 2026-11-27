use std::io::Cursor;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::Duration;

use neia_shared::{NetworkConfig, UserData};
use renet2::RenetClient;
use renet2_netcode::{
    ClientAuthentication, ConnectToken, NETCODE_USER_DATA_BYTES, NativeSocket,
    NetcodeClientTransport,
};

use crate::config::{NetcodeConnectTarget, RemoteConnectInfo};
use crate::error::ClientError;

use super::connection_config;

pub(crate) struct NetcodeTransport {
    transport: NetcodeClientTransport,
}

impl NetcodeTransport {
    pub(crate) fn new(
        network: &NetworkConfig,
        target: NetcodeConnectTarget,
        user_data: &UserData,
        current_time: Duration,
    ) -> Result<(RenetClient, Self), ClientError> {
        let authentication = match target {
            NetcodeConnectTarget::Local(info) => ClientAuthentication::Unsecure {
                socket_id: neia_shared::server::channel::UDP_SOCKET_ID,
                protocol_id: info.protocol_id,
                client_id: rand::random::<u64>(),
                server_addr: info.server_addr,
                user_data: Some(encode_user_data(user_data)?),
            },
            NetcodeConnectTarget::Remote(RemoteConnectInfo::Unsecure {
                server_addr,
                protocol_id,
            }) => ClientAuthentication::Unsecure {
                socket_id: neia_shared::server::channel::UDP_SOCKET_ID,
                protocol_id,
                client_id: rand::random::<u64>(),
                server_addr,
                user_data: Some(encode_user_data(user_data)?),
            },
            NetcodeConnectTarget::Remote(RemoteConnectInfo::SecureToken(bytes)) => {
                let connect_token = ConnectToken::read(&mut Cursor::new(bytes))
                    .map_err(|err| ClientError::Network(err.to_string()))?;
                ClientAuthentication::Secure { connect_token }
            }
        };

        let socket = UdpSocket::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0))
            .map_err(|err| ClientError::Network(err.to_string()))?;
        let client = RenetClient::new(connection_config(network), false);
        let socket =
            NativeSocket::new(socket).map_err(|err| ClientError::Network(err.to_string()))?;
        let transport = NetcodeClientTransport::new(current_time, authentication, socket)
            .map_err(|err| ClientError::Network(err.to_string()))?;
        Ok((client, Self { transport }))
    }

    pub(crate) fn update(
        &mut self,
        dt: Duration,
        client: &mut RenetClient,
    ) -> Result<(), ClientError> {
        self.transport
            .update(dt, client)
            .map_err(|err| ClientError::Network(err.to_string()))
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
            .map(|reason| reason.to_string())
    }
}

fn encode_user_data(user_data: &UserData) -> Result<[u8; NETCODE_USER_DATA_BYTES], ClientError> {
    let bytes = postcard::to_allocvec(user_data)
        .map_err(|err| ClientError::InvalidUserData(err.to_string()))?;
    if bytes.len() > NETCODE_USER_DATA_BYTES {
        return Err(ClientError::InvalidUserData(
            "Encoded user_data exceeds netcode limit".into(),
        ));
    }

    let mut buffer = [0u8; NETCODE_USER_DATA_BYTES];
    buffer[..bytes.len()].copy_from_slice(&bytes);
    Ok(buffer)
}
