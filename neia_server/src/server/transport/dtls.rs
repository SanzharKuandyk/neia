use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Instant;

use neia_shared::{ServerError, UserData};
use sapsan::{DtlsServer, EndpointSettings};

use crate::AppState;

use super::{NeiaServerTransport, SapsanServer, TransportIdentity, server_config};

pub(super) fn bind(app_state: &Arc<AppState>) -> Result<SapsanServer, ServerError> {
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
    let sapsan_config = server_config(app_state);
    let transport = DtlsServer::bind(
        addr,
        app_state.config.certificate.clone(),
        EndpointSettings::DEFAULT.max_datagram_bytes,
        EndpointSettings::DEFAULT.packets_per_pass,
        sapsan_config.max_handshakes,
    )
    .map_err(|err| {
        ServerError::InitializationError(Some(
            format!("Failed to bind Sapsan DTLS socket {addr}: {err}").into(),
        ))
    })?;

    let no_auth = app_state.config.args.no_auth;
    let state = Arc::clone(app_state);
    SapsanServer::with_transport(
        NeiaServerTransport::Dtls(Box::new(transport)),
        sapsan_config,
        move |_, credential| {
            if no_auth {
                let user = postcard::from_bytes::<UserData>(credential).ok()?;
                Some(TransportIdentity {
                    id: user.id,
                    name: user.name,
                })
            } else {
                let mut tickets = state.server_state.join_tickets.lock().ok()?;
                tickets.consume(credential, Instant::now())
            }
        },
    )
    .map_err(|err| {
        ServerError::InitializationError(Some(
            format!("Failed to initialize Sapsan DTLS server: {err}").into(),
        ))
    })
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use neia_shared::{
        ConnectionHello, UserData,
        server::channel::{NeiaChannels, ServerChannel},
    };
    use sapsan::{Certificate, Client, Limits, Server, ServerConfig, ServerEvent};
    use uuid::Uuid;

    #[test]
    fn dtls_loopback_connects_sends_hello_and_disconnects() {
        let cert = Certificate::generate_self_signed().expect("self-signed cert");
        let pin = cert.fingerprint();
        let user = UserData {
            id: Uuid::new_v4(),
            name: "Loopback".to_string(),
            team_id: Some(1),
            role_id: None,
        };
        let credential = postcard::to_allocvec(&user).expect("user encode");

        let mut server = Server::<NeiaChannels, UserData>::bind(
            ("127.0.0.1", 0),
            cert,
            ServerConfig {
                connection: Limits {
                    send_bytes: 4 * 1024 * 1024,
                    receive_bytes: 4 * 1024 * 1024,
                    ..Limits::default()
                },
                ..ServerConfig::default()
            },
            |bytes| postcard::from_bytes::<UserData>(bytes).ok(),
        )
        .expect("DTLS server bind");
        let server_addr = server.local_addr().expect("server addr");

        let mut now = Instant::now();
        let mut client = Client::<NeiaChannels>::connect(
            ("127.0.0.1", 0),
            server_addr,
            pin,
            &credential,
            Limits {
                send_bytes: 4 * 1024 * 1024,
                receive_bytes: 4 * 1024 * 1024,
                ..Limits::default()
            },
            now,
        )
        .expect("DTLS client connect");

        let mut hello_sent = false;
        let mut connected_id = None;
        let mut hello_received = false;

        for _ in 0..200 {
            client.tick(now).expect("client tick");
            server.tick(now).expect("server tick");
            while let Some(event) = server.next_event() {
                if let ServerEvent::Connected {
                    client_id,
                    player_id,
                } = event
                {
                    assert_eq!(player_id.id, user.id);
                    connected_id = Some(client_id);
                }
            }
            if client.id().is_some() && !hello_sent {
                let hello = ConnectionHello {
                    team_id: Some(1),
                    role_id: None,
                };
                client
                    .send(
                        ServerChannel::Connection.into(),
                        postcard::to_allocvec(&hello).expect("hello encode"),
                    )
                    .expect("hello queue");
                hello_sent = true;
            }
            if let Some(cid) = connected_id
                && let Some(bytes) = server.receive_from(cid, ServerChannel::Connection.into())
            {
                let hello: ConnectionHello = postcard::from_bytes(&bytes).expect("hello decode");
                assert_eq!(hello.team_id, Some(1));
                hello_received = true;
            }
            if connected_id.is_some() && hello_received {
                break;
            }
            now += Duration::from_millis(5);
        }

        let cid = connected_id.expect("server should observe connection");
        assert!(hello_received, "server should receive connection hello");

        client.disconnect(now).expect("client disconnect");
        let mut disconnected = false;
        for _ in 0..40 {
            server.tick(now).expect("server tick after disconnect");
            while let Some(event) = server.next_event() {
                if matches!(event, ServerEvent::Disconnected { client_id, .. } if client_id == cid)
                {
                    disconnected = true;
                }
            }
            if disconnected {
                break;
            }
            now += Duration::from_millis(5);
        }
        assert!(disconnected, "server should observe disconnect");
    }
}
