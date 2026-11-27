use neia_defaults::deltas::{
    player_joined_game::PlayerJoinedGame, player_joined_lobby::PlayerJoinedLobby,
    player_joined_team::PlayerJoinedTeam,
};
use neia_shared::server::DeltaData;
use neia_shared::server::channel::ServerChannel;
use neia_shared::server::message::MessageTarget;
use neia_shared::server::response::ServerResponse;
use neia_shared::{JoinSnapshot, Player, Registry, ServerError, UserData, invalid_state};
use renet2::{ClientId, RenetServer};

use crate::AppState;
use crate::server::sender::{send_err_message, send_message};
use crate::server::session::SessionState;

fn encode_error(error: postcard::Error) -> ServerError {
    ServerError::EncodeError(Some(error.to_string().into()))
}

fn add_player(session: &mut SessionState, user: &UserData) -> Result<Vec<DeltaData>, ServerError> {
    match session {
        SessionState::Lobby(lobby) => {
            let mut changes = vec![
                DeltaData::from_delta(&PlayerJoinedLobby {
                    player_id: user.id,
                    name: user.name.clone(),
                })
                .map_err(encode_error)?,
            ];
            if let Some(team_id) = user.team_id {
                changes.push(
                    DeltaData::from_delta(&PlayerJoinedTeam {
                        player_id: user.id,
                        team_id,
                    })
                    .map_err(encode_error)?,
                );
            }
            lobby.add_player(
                user.id,
                user.team_id,
                user.name.clone(),
                user.role_id.clone(),
            )?;
            Ok(changes)
        }
        SessionState::InGame(game) => {
            if game.state.has_player(user.id) {
                return Err(invalid_state!("Player is already in the game"));
            }
            let player = Player::new(
                user.id,
                user.name.clone(),
                user.team_id,
                user.role_id.clone(),
            );
            let change =
                DeltaData::from_delta(&PlayerJoinedGame(player.clone())).map_err(encode_error)?;
            game.state.add_player(player);
            Ok(vec![change])
        }
        SessionState::Finished { .. } => Err(invalid_state!("Game is finished")),
    }
}

fn join_response(
    session: &SessionState,
    registry: &Registry,
    user: &UserData,
    tick: u64,
) -> Result<ServerResponse, ServerError> {
    let snapshot = JoinSnapshot {
        user: user.clone(),
        session: session.snapshot()?,
    };
    let mut response = ServerResponse::single(tick, snapshot).map_err(encode_error)?;
    if let SessionState::InGame(game) = session {
        response
            .deltas
            .extend(registry.game_snapshot(&game.state, user.id)?);
    }
    Ok(response)
}

pub async fn handle_player_connect(
    server: &mut RenetServer,
    app_state: &AppState,
    client_id: ClientId,
    user: UserData,
    tick: u64,
) -> bool {
    if let Err(error) = admit(server, app_state, client_id, user, tick).await {
        tracing::warn!(client_id, %error, "Join rejected");
        let _ = send_err_message(server, client_id, error, tick).await;
        server.disconnect(client_id);
        return false;
    }
    true
}

async fn admit(
    server: &mut RenetServer,
    app: &AppState,
    client_id: ClientId,
    mut user: UserData,
    tick: u64,
) -> Result<(), ServerError> {
    let state = &app.server_state;
    let mut connections = state.client_map.lock().await;
    if connections.contains_key(&client_id) || connections.values().any(|id| *id == user.id) {
        return Err(invalid_state!("Player is already connected"));
    }

    let mut session = state.session.write().await;
    user.team_id = session.team_for_join(app.config.lobby_config(), user.team_id)?;
    let changes = add_player(&mut session, &user)?;
    let initial = match join_response(&session, &app.registry, &user, tick) {
        Ok(response) => {
            send_message(
                server,
                MessageTarget::Single(client_id),
                response,
                ServerChannel::Gameplay,
                None,
            )
            .await
        }
        Err(error) => Err(error),
    };
    if let Err(error) = initial {
        match &mut *session {
            SessionState::Lobby(lobby) => {
                lobby.remove_player(user.id);
            }
            SessionState::InGame(game) => {
                let _ = game.state.remove_player(user.id);
            }
            SessionState::Finished { .. } => {}
        }
        return Err(error);
    }

    state.resume_tokens.lock().await.connected(user.id);
    connections.insert(client_id, user.id);
    let mut owner = state.owner_info.lock().await;
    if owner.player_id.is_none() || owner.player_id == Some(user.id) {
        owner.player_id = Some(user.id);
        owner.cid = Some(client_id);
    }
    drop(owner);
    drop(session);
    drop(connections);

    let response = ServerResponse {
        tick,
        deltas: changes,
        error: None,
    };
    if let Err(error) = send_message(
        server,
        MessageTarget::AllExceptOne(client_id),
        response,
        ServerChannel::Gameplay,
        None,
    )
    .await
    {
        tracing::warn!(client_id, %error, "Could not announce player join");
    }
    Ok(())
}
