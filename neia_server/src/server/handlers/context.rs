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
use renet2::{Bytes, ClientId, RenetServer};
use uuid::Uuid;

use crate::server::sender::{check_send_capacity, send_err_message, send_message};
use crate::server::session::GameSession;

pub struct HandlerContext<'a> {
    config: &'a GameConfig,
    client_id: u64,
    player_id: Uuid,
    server: &'a mut RenetServer,
    game_state: &'a mut GameState,
    client_map: &'a HashMap<ClientId, Uuid>,
    tick: u64,
    deltas: Vec<DeltaData>,
    plugins: &'a [PluginInfo],
}

impl<'a> HandlerContext<'a> {
    pub fn new(
        client_id: u64,
        player_id: Uuid,
        server: &'a mut RenetServer,
        session: &'a mut GameSession,
        client_map: &'a HashMap<ClientId, Uuid>,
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
            let bytes = Bytes::from(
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
                    check_send_capacity(self.server, client_id, channel, bytes.len())?;
                    recipients.push(client_id);
                }
            }
            for client_id in recipients {
                self.server.send_message(client_id, channel, bytes.clone());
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

    use neia_shared::Player;

    use super::*;

    #[tokio::test]
    async fn team_reply_only_reaches_connected_members_of_that_team() {
        let mut server = RenetServer::new(Default::default());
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
        for (cid, team) in [(1, Some(0)), (2, Some(1)), (3, None), (4, Some(0))] {
            let player_id = Uuid::new_v4();
            session
                .state
                .add_player(Player::new(player_id, cid.to_string(), team, None));
            connections.insert(cid, player_id);
            clients.push((cid, server.new_local_client(cid), team));
        }

        let mut context = HandlerContext::new(
            1,
            connections[&1],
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

        for (cid, mut client, team) in clients {
            server.process_local_client(cid, &mut client).unwrap();
            let received = client.receive_message(ServerChannel::Gameplay);
            assert_eq!(received.is_some(), team == Some(0));
        }
    }
}
