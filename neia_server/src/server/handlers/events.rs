use std::sync::Arc;

use hashbrown::HashMap;
use neia_shared::server::channel::ServerChannel;
use neia_shared::{ConnectionHello, UserData, validation_failed};
use renet::{RenetServer, ServerEvent};

use crate::AppState;
use crate::server::sender::send_err_message;
use crate::server::transport::{ServerTransport, TransportIdentity};

mod connect;
mod disconnect;
mod helpers;
mod spawn;

pub use connect::handle_player_connect;
pub use disconnect::handle_player_disconnect;

pub mod reconnect;

struct PendingConnection {
    identity: TransportIdentity,
    connected_tick: u64,
}

#[derive(Default)]
pub struct PendingConnections {
    entries: HashMap<u64, PendingConnection>,
}

impl PendingConnections {
    fn insert(&mut self, client_id: u64, connection: PendingConnection) -> bool {
        self.entries.insert(client_id, connection).is_none()
    }

    fn take(&mut self, client_id: u64) -> Option<PendingConnection> {
        self.entries.remove(&client_id)
    }

    fn expired(&self, tick: u64, timeout_ticks: u64) -> Vec<u64> {
        self.entries
            .iter()
            .filter_map(|(&client_id, connection)| {
                (tick.saturating_sub(connection.connected_tick) >= timeout_ticks)
                    .then_some(client_id)
            })
            .collect()
    }
}

pub async fn handle_events(
    server: &mut RenetServer,
    transport: &ServerTransport,
    app_state: Arc<AppState>,
    tick: u64,
    pending: &mut PendingConnections,
) {
    while let Some(event) = server.get_event() {
        match event {
            ServerEvent::ClientConnected { client_id } => {
                tracing::debug!("Connected user client id: {}", client_id);

                if let Some(identity) = transport.identity(client_id) {
                    if !pending.insert(
                        client_id,
                        PendingConnection {
                            identity,
                            connected_tick: tick,
                        },
                    ) {
                        reject_connection(server, client_id, tick, "Duplicate connection event")
                            .await;
                        pending.take(client_id);
                    }
                } else {
                    tracing::warn!("No authenticated identity found for client {}", client_id);
                    let error = validation_failed!("identity", "No authenticated identity");
                    let _ = send_err_message(server, client_id, error, tick).await;
                    server.disconnect(client_id);
                }
            }
            ServerEvent::ClientDisconnected { client_id, reason } => {
                tracing::debug!("Disconnected user client id: {client_id}, reason: {reason}");
                pending.take(client_id);
                handle_player_disconnect(server, &app_state, client_id, tick).await;
            }
        }
    }
}

pub async fn handle_connection_hellos(
    server: &mut RenetServer,
    app_state: &AppState,
    pending: &mut PendingConnections,
    tick: u64,
    timeout_ticks: u64,
) {
    for client_id in server.clients_id() {
        let Some(bytes) = server.receive_message(client_id, ServerChannel::Connection) else {
            continue;
        };

        if server
            .receive_message(client_id, ServerChannel::Connection)
            .is_some()
        {
            reject_connection(server, client_id, tick, "Duplicate connection hello").await;
            pending.take(client_id);
            continue;
        }

        let Some(connection) = pending.take(client_id) else {
            reject_connection(server, client_id, tick, "Unexpected connection hello").await;
            continue;
        };
        let hello = match postcard::from_bytes::<ConnectionHello>(&bytes) {
            Ok(hello) => hello,
            Err(err) => {
                tracing::warn!(client_id, error = %err, "Malformed connection hello");
                reject_connection(server, client_id, tick, "Malformed connection hello").await;
                continue;
            }
        };
        let user_data = merge_identity(connection.identity, hello);
        if handle_player_connect(server, app_state, client_id, user_data, tick).await {
            let player_id = app_state.server_state.get_player_id(client_id).await;
            let mut owner = app_state.server_state.owner_info.lock().await;
            if owner.cid.is_none() {
                owner.cid = Some(client_id);
                owner.player_id = player_id;
            }
        }
    }

    for client_id in pending.expired(tick, timeout_ticks) {
        pending.take(client_id);
        reject_connection(server, client_id, tick, "Connection hello timed out").await;
    }
}

fn merge_identity(identity: TransportIdentity, hello: ConnectionHello) -> UserData {
    UserData {
        id: identity.id,
        name: identity.name,
        team_id: hello.team_id,
        role_id: hello.role_id,
    }
}

async fn reject_connection(server: &mut RenetServer, client_id: u64, tick: u64, reason: &str) {
    let error = validation_failed!("connection", reason);
    let _ = send_err_message(server, client_id, error, tick).await;
    server.disconnect(client_id);
}

#[cfg(test)]
mod tests {
    use neia_shared::ConnectionHello;
    use uuid::Uuid;

    use crate::server::transport::TransportIdentity;

    use super::{PendingConnection, PendingConnections};

    #[test]
    fn hello_only_supplies_join_metadata() {
        let id = Uuid::new_v4();
        let user = super::merge_identity(
            TransportIdentity {
                id,
                name: "Authenticated".to_string(),
            },
            ConnectionHello {
                team_id: Some(3),
                role_id: Some("tank".to_string()),
            },
        );
        assert_eq!(user.id, id);
        assert_eq!(user.name, "Authenticated");
        assert_eq!(user.team_id, Some(3));
        assert_eq!(user.role_id.as_deref(), Some("tank"));
    }

    #[test]
    fn pending_connection_can_only_be_taken_once() {
        let mut pending = PendingConnections::default();
        let connection = PendingConnection {
            identity: TransportIdentity {
                id: Uuid::new_v4(),
                name: "Player".to_string(),
            },
            connected_tick: 4,
        };
        assert!(pending.insert(7, connection));
        assert!(pending.take(7).is_some());
        assert!(pending.take(7).is_none());
    }

    #[test]
    fn pending_connection_expires_at_timeout() {
        let mut pending = PendingConnections::default();
        pending.insert(
            9,
            PendingConnection {
                identity: TransportIdentity {
                    id: Uuid::new_v4(),
                    name: "Player".to_string(),
                },
                connected_tick: 10,
            },
        );
        assert!(pending.expired(14, 5).is_empty());
        assert_eq!(pending.expired(15, 5), vec![9]);
    }
}
