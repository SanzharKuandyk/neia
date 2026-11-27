use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use neia_shared::{ServerError, UserData};
use renet2::RenetServer;
use renet2_netcode::{
    NativeSocket, NetcodeServerTransport, ServerAuthentication, ServerSetupConfig,
};

use crate::AppState;

use super::{TransportIdentity, connection_config};

pub struct NetcodeTransport {
    transport: NetcodeServerTransport,
}

impl NetcodeTransport {
    pub fn new(app_state: &Arc<AppState>) -> Result<(RenetServer, Self), ServerError> {
        let config = app_state.config.server_config();
        let server_ip: IpAddr =
            config
                .bind_ip
                .parse()
                .map_err(|err| ServerError::ConfigurationError {
                    config_type: Some("server.bind_ip".into()),
                    reason: format!("Invalid bind IP: {err}").into(),
                })?;
        let bind_ip = if server_ip.is_unspecified() {
            IpAddr::V4(Ipv4Addr::UNSPECIFIED)
        } else {
            server_ip
        };
        let addr = SocketAddr::new(bind_ip, config.port);
        let socket = UdpSocket::bind(addr).map_err(|err| {
            ServerError::InitializationError(Some(
                format!("Failed to bind netcode UDP socket {addr}: {err}").into(),
            ))
        })?;
        let authentication = if app_state.config.args.no_auth {
            ServerAuthentication::Unsecure
        } else {
            ServerAuthentication::Secure {
                private_key: app_state.config.private_key,
            }
        };
        let current_time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|err| {
                ServerError::InitializationError(Some(format!("System time error: {err}").into()))
            })?;
        let lifetime = u16::try_from(config.token_expire_seconds).map_err(|_| {
            ServerError::ConfigurationError {
                config_type: Some("server.token_expire_seconds".into()),
                reason: "Token lifetime must fit in 65535 seconds".into(),
            }
        })?;
        let netcode_config = ServerSetupConfig {
            max_token_lifetime: if app_state.config.args.no_auth {
                lifetime.max(300)
            } else {
                lifetime
            },
            current_time,
            max_clients: config.max_clients,
            protocol_id: app_state.config.app.network.protocol_id,
            socket_addresses: vec![vec![addr]],
            authentication,
        };
        let socket = NativeSocket::new(socket)
            .map_err(|err| ServerError::InitializationError(Some(err.to_string().into())))?;
        let transport = NetcodeServerTransport::new(netcode_config, socket).map_err(|err| {
            ServerError::InitializationError(Some(
                format!("Failed to create netcode transport: {err}").into(),
            ))
        })?;
        let server = RenetServer::new(connection_config(&app_state.config.app.network));
        Ok((server, Self { transport }))
    }

    pub fn update(
        &mut self,
        delta_time: Duration,
        server: &mut RenetServer,
    ) -> Result<(), ServerError> {
        self.transport.update(delta_time, server).map_err(|err| {
            ServerError::RenetError(Some(format!("Netcode update failed: {err:?}").into()))
        })
    }

    pub fn send_packets(&mut self, server: &mut RenetServer) -> Result<(), ServerError> {
        self.transport.send_packets(server);
        Ok(())
    }

    pub fn identity(&self, client_id: u64) -> Option<TransportIdentity> {
        let raw = self.transport.user_data(client_id)?;
        let user = postcard::from_bytes::<UserData>(&raw).ok()?;
        Some(TransportIdentity {
            id: user.id,
            name: user.name,
        })
    }

    pub fn disconnect_all(&mut self, server: &mut RenetServer) {
        self.transport.disconnect_all(server);
    }
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, UdpSocket};
    use std::thread;
    use std::time::Duration;

    use neia_shared::server::channel::ServerChannel;
    use neia_shared::{ConnectionHello, NetworkConfig, UserData};
    use renet2::{RenetClient, RenetServer, ServerEvent};
    use renet2_netcode::{
        ClientAuthentication, NETCODE_USER_DATA_BYTES, NativeSocket, NetcodeClientTransport,
        NetcodeServerTransport, ServerAuthentication, ServerSetupConfig,
    };
    use uuid::Uuid;

    use super::connection_config;

    #[test]
    fn netcode_loopback_connects_sends_hello_and_disconnects() {
        let network = network_config();
        let server_socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).expect("server bind");
        let server_addr = server_socket.local_addr().expect("server address");
        let mut server = RenetServer::new(connection_config(&network));
        let mut server_transport = NetcodeServerTransport::new(
            ServerSetupConfig {
                max_token_lifetime: 300,
                current_time: Duration::ZERO,
                max_clients: 2,
                protocol_id: network.protocol_id,
                socket_addresses: vec![vec![server_addr]],
                authentication: ServerAuthentication::Unsecure,
            },
            NativeSocket::new(server_socket).unwrap(),
        )
        .expect("server transport");

        let user = UserData {
            id: Uuid::new_v4(),
            name: "Loopback".to_string(),
            team_id: Some(1),
            role_id: None,
        };
        let encoded = postcard::to_allocvec(&user).expect("user data encode");
        let mut user_data = [0; NETCODE_USER_DATA_BYTES];
        user_data[..encoded.len()].copy_from_slice(&encoded);
        let client_socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).expect("client bind");
        let mut client = RenetClient::new(connection_config(&network), false);
        let mut client_transport = NetcodeClientTransport::new(
            Duration::ZERO,
            ClientAuthentication::Unsecure {
                socket_id: neia_shared::server::channel::UDP_SOCKET_ID,
                protocol_id: network.protocol_id,
                client_id: 42,
                server_addr,
                user_data: Some(user_data),
            },
            NativeSocket::new(client_socket).unwrap(),
        )
        .expect("client transport");

        let dt = Duration::from_millis(16);
        let mut hello_sent = false;
        let mut connected = false;
        let mut hello_received = false;
        for _ in 0..200 {
            client.update(dt);
            client_transport
                .update(dt, &mut client)
                .expect("client update");
            if client.is_connected() && !hello_sent {
                let hello = ConnectionHello {
                    team_id: Some(1),
                    role_id: None,
                };
                client.send_message(
                    ServerChannel::Connection,
                    postcard::to_allocvec(&hello).expect("hello encode"),
                );
                hello_sent = true;
            }
            client_transport
                .send_packets(&mut client)
                .expect("client send");

            server.update(dt);
            server_transport
                .update(dt, &mut server)
                .expect("server update");
            while let Some(event) = server.get_event() {
                if matches!(event, ServerEvent::ClientConnected { client_id: 42 }) {
                    connected = true;
                }
            }
            if let Some(bytes) = server.receive_message(42, ServerChannel::Connection) {
                let hello: ConnectionHello = postcard::from_bytes(&bytes).expect("hello decode");
                assert_eq!(hello.team_id, Some(1));
                hello_received = true;
            }
            server_transport.send_packets(&mut server);
            if connected && hello_received {
                break;
            }
            thread::sleep(Duration::from_millis(1));
        }
        assert!(connected, "server should observe connection");
        assert!(hello_received, "server should receive connection hello");

        client_transport.disconnect();
        let mut disconnected = false;
        for _ in 0..100 {
            server.update(dt);
            server_transport
                .update(dt, &mut server)
                .expect("server update after disconnect");
            while let Some(event) = server.get_event() {
                if matches!(event, ServerEvent::ClientDisconnected { client_id: 42, .. }) {
                    disconnected = true;
                }
            }
            if disconnected {
                break;
            }
            thread::sleep(Duration::from_millis(1));
        }
        assert!(disconnected, "server should observe disconnect");
    }

    fn network_config() -> NetworkConfig {
        NetworkConfig {
            protocol_id: 17,
            available_bytes_per_tick: 65536,
            resend_time_ms: 20,
            gameplay_channel_memory_bytes: 65536,
            snapshots_channel_memory_bytes: 65536,
            chat_channel_memory_bytes: 65536,
            errors_channel_memory_bytes: 65536,
            connection_channel_memory_bytes: 65536,
        }
    }
}
