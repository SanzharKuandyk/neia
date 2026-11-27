use std::path::Path;
use std::sync::Arc;

use axum::{Json, extract::State};
use neia_config::LoadedConfigs;
use neia_server::http::token_handler::token_handler;
use neia_server::server::handlers::events::{handle_player_connect, handle_player_disconnect};
use neia_server::{AppState, Config};
use neia_shared::server::channel::{ServerChannel, connection_config};
use neia_shared::server::delta::Delta;
use neia_shared::server::response::ServerResponse;
use neia_shared::{JoinRequest, JoinSnapshot, RegistryBuilder, SessionSnapshot};
use renet2::RenetServer;

fn app() -> Arc<AppState> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut configs = LoadedConfigs::load_from_workspace_root(root).unwrap();
    configs.app.lobby.teams_enabled = false;
    let config = Config {
        args: Default::default(),
        app: configs.app,
        private_key: [7; 32],
    };
    let mut registry = RegistryBuilder::new();
    registry.add_plugin(&neia_defaults::CorePlugin);
    AppState::new(config, configs.game, Default::default(), registry.build())
}

#[tokio::test]
async fn late_join_sees_the_roster_and_resume_keeps_the_player_id() {
    let app = app();
    let mut server = RenetServer::new(connection_config(&app.config.app.network));
    let request = |name: &str, resume_token| JoinRequest {
        name: name.to_string(),
        team_id: None,
        role_id: None,
        resume_token,
    };
    let Json(first) = token_handler(State(app.clone()), Json(request("Alex", None)))
        .await
        .unwrap();
    let mut first_client = server.new_local_client(1);
    assert!(handle_player_connect(&mut server, &app, 1, first.user.clone(), 1).await);
    let Json(second) = token_handler(State(app.clone()), Json(request("Sam", None)))
        .await
        .unwrap();
    let mut second_client = server.new_local_client(2);
    assert!(handle_player_connect(&mut server, &app, 2, second.user.clone(), 2).await);
    server.process_local_client(2, &mut second_client).unwrap();
    let bytes = second_client
        .receive_message(ServerChannel::Gameplay)
        .unwrap();
    let response = ServerResponse::from_bytes(&bytes).unwrap();
    assert_eq!(response.tick, 2);
    assert_eq!(response.deltas[0].delta_type, JoinSnapshot::NAME);
    let snapshot = JoinSnapshot::from_bytes(&response.deltas[0].data).unwrap();
    assert_eq!(snapshot.user.id, second.user.id);
    let SessionSnapshot::Lobby { players, teams, .. } = snapshot.session else {
        panic!("expected lobby")
    };
    assert!(teams.is_empty());
    assert_eq!(players.len(), 2);
    assert!(players.iter().any(|p| p.id == first.user.id));

    let _duplicate = server.new_local_client(3);
    assert!(!handle_player_connect(&mut server, &app, 3, first.user.clone(), 3).await);
    assert_eq!(app.server_state.get_player_id(1).await, Some(first.user.id));
    server.disconnect_local_client(1, &mut first_client);
    handle_player_disconnect(&mut server, &app, 1, 4).await;
    let Json(resumed) = token_handler(
        State(app.clone()),
        Json(request("Other", Some(first.resume_token))),
    )
    .await
    .unwrap();
    assert_eq!(resumed.user.id, first.user.id);
    assert_eq!(resumed.user.name, "Alex");
    let mut returning = server.new_local_client(4);
    assert!(handle_player_connect(&mut server, &app, 4, resumed.user, 5).await);
    server.process_local_client(4, &mut returning).unwrap();
    assert!(returning.receive_message(ServerChannel::Gameplay).is_some());

    let config = app.get_game_config().await;
    {
        let mut session = app.server_state.session.write().await;
        let lobby = session.as_lobby_mut().unwrap();
        lobby.set_player_ready(first.user.id, true).unwrap();
        lobby.set_player_ready(second.user.id, true).unwrap();
        session.start_game(config, 6).unwrap();
        session
            .as_game_mut()
            .unwrap()
            .state
            .get_player_mut(first.user.id)
            .unwrap()
            .health = 42;
    }
    let Json(late) = token_handler(State(app.clone()), Json(request("Lee", None)))
        .await
        .unwrap();
    let mut late_client = server.new_local_client(5);
    assert!(handle_player_connect(&mut server, &app, 5, late.user, 7).await);
    server.process_local_client(5, &mut late_client).unwrap();
    let bytes = late_client
        .receive_message(ServerChannel::Gameplay)
        .unwrap();
    let response = ServerResponse::from_bytes(&bytes).unwrap();
    let snapshot = JoinSnapshot::from_bytes(&response.deltas[0].data).unwrap();
    let SessionSnapshot::InGame { players, .. } = snapshot.session else {
        panic!("expected running game")
    };
    assert_eq!(players.len(), 3);
    assert_eq!(
        players
            .iter()
            .find(|p| p.id == first.user.id)
            .unwrap()
            .health,
        42
    );
}
