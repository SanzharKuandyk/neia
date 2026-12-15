use std::sync::Arc;

use async_trait::async_trait;
use hashbrown::HashMap;
use neia_shared::game::config::GameConfig;
use neia_shared::game::state::GameState;
use neia_shared::server::DeltaData;
use neia_shared::server::channel::ServerChannel;
use neia_shared::server::context::ServerContext;
use neia_shared::server::message::MessageTarget;
use neia_shared::server::plugin::PluginInfo;
use neia_shared::server::response::ServerResponse;
use neia_shared::{ServerError, not_found};
use uuid::Uuid;

use crate::server::sender::{send_err_message, send_message};
use crate::server::session::GameSession;
use crate::server::transport::GameServer;

pub struct HandlerContext<'a> {
    config: &'a GameConfig,
    client_id: u64,
    player_id: Uuid,
    server: &'a mut GameServer,
    game_state: &'a mut GameState,
    client_map: &'a HashMap<u64, Uuid>,
    tick: u64,
    deltas: Vec<DeltaData>,
    plugins: &'a [PluginInfo],
}

impl<'a> HandlerContext<'a> {
    pub fn new(
        client_id: u64,
        player_id: Uuid,
        server: &'a mut GameServer,
        session: &'a mut GameSession,
        client_map: &'a HashMap<u64, Uuid>,
        tick: u64,
        plugins: &'a [PluginInfo],
    ) -> Result<Self, ServerError> {
        Ok(Self {
            client_id,
            player_id,
            server,
            config: &session.config,
            game_state: &mut session.state,
            client_map,
            tick,
            deltas: Vec::new(),
            plugins,
        })
    }
}

#[async_trait]
impl<'a> ServerContext for HandlerContext<'a> {
    fn tick(&self) -> u64 {
        self.tick
    }

    fn cid(&self) -> u64 {
        self.client_id
    }

    fn cid_by_player_id(&self, player_id: Uuid) -> Result<u64, ServerError> {
        for (cid, pid) in self.client_map.iter() {
            if *pid == player_id {
                return Ok(*cid);
            }
        }
        Err(not_found!("ClientId by player id", player_id))
    }

    fn player_id(&self) -> Uuid {
        self.player_id
    }

    fn active_plugins(&self) -> &[PluginInfo] {
        self.plugins
    }

    fn config(&self) -> &GameConfig {
        self.config
    }

    fn game_state(&self) -> &GameState {
        self.game_state
    }

    fn game_state_mut(&mut self) -> &mut GameState {
        self.game_state
    }

    async fn send_to(
        &mut self,
        target: MessageTarget,
        resp: ServerResponse,
        channel: ServerChannel,
    ) -> Result<(), ServerError> {
        if let MessageTarget::Team(team_id) = target {
            let bytes: Arc<[u8]> = Arc::from(
                resp.to_bytes()
                    .map_err(|err| ServerError::EncodeError(Some(err.to_string().into())))?,
            );
            let mut recipients = Vec::new();
            for (&client_id, player_id) in self.client_map {
                let team = self
                    .game_state
                    .players
                    .get(player_id)
                    .and_then(|player| player.team_id);
                if team == Some(team_id) {
                    recipients.push(client_id);
                }
            }
            for client_id in recipients {
                self.server
                    .send_shared(client_id, channel, Arc::clone(&bytes))?;
            }
            return Ok(());
        }
        send_message(self.server, target, resp, channel, None).await
    }

    async fn send_error(&mut self, err: ServerError) -> Result<(), ServerError> {
        send_err_message(self.server, self.client_id, err, self.tick).await
    }

    fn push_delta(&mut self, delta: DeltaData) -> Result<(), ServerError> {
        self.deltas.push(delta);
        Ok(())
    }

    fn take_deltas(&mut self) -> Vec<DeltaData> {
        std::mem::take(&mut self.deltas)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use neia_shared::{NetworkConfig, Player, UserData};

    use super::*;

    fn test_network_config() -> NetworkConfig {
        NetworkConfig {
            protocol_id: 7,
            available_bytes_per_tick: 60_000,
            resend_time_ms: 200,
            gameplay_channel_memory_bytes: 1024 * 1024,
            snapshots_channel_memory_bytes: 1024 * 1024,
            chat_channel_memory_bytes: 64 * 1024,
            errors_channel_memory_bytes: 64 * 1024,
            connection_channel_memory_bytes: 64 * 1024,
        }
    }

    #[tokio::test]
    async fn team_reply_only_reaches_connected_members_of_that_team() {
        let mut server = GameServer::new_memory(&test_network_config());
        let mut session = GameSession {
            config: GameConfig::default(),
            teams: HashMap::new(),
            state: GameState {
                current_tick: 0,
                players: HashMap::new(),
            },
            started_at: Instant::now(),
        };
        let mut connections = HashMap::new();
        let mut clients = Vec::new();
        for (idx, team) in [(1, Some(0)), (2, Some(1)), (3, None), (4, Some(0))] {
            let player_id = Uuid::new_v4();
            let user = UserData {
                id: player_id,
                name: idx.to_string(),
                team_id: team,
                role_id: None,
            };
            session
                .state
                .add_player(Player::new(player_id, user.name.clone(), team, None));
            let (cid, client) = server.connect_local_client(&user);
            connections.insert(cid, player_id);
            clients.push((cid, client, team));
        }

        let sender_cid = clients[0].0;
        let mut context = HandlerContext::new(
            sender_cid,
            connections[&sender_cid],
            &mut server,
            &mut session,
            &connections,
            0,
            &[],
        )
        .unwrap();
        let response = ServerResponse {
            tick: 42,
            deltas: Vec::new(),
            error: None,
        };
        context
            .send_to(MessageTarget::Team(0), response, ServerChannel::Gameplay)
            .await
            .unwrap();

        for (_cid, mut client, team) in clients {
            server.pump_local_client(&mut client);
            let received = client.receive_message(ServerChannel::Gameplay);
            assert_eq!(received.is_some(), team == Some(0));
        }
    }
}
