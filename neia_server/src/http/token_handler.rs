use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use axum::http::StatusCode;
use axum::{Json, extract::State};
use neia_shared::{JoinRequest, JoinResponse, UserData};
use renet2_netcode::ConnectToken;
use uuid::Uuid;

use crate::AppState;

pub async fn token_handler(
    State(app_state): State<Arc<AppState>>,
    Json(req): Json<JoinRequest>,
) -> Result<Json<JoinResponse>, StatusCode> {
    if app_state.config.args.no_auth {
        return Err(StatusCode::BAD_REQUEST);
    }
    if req.name.trim().is_empty() || req.name.len() > 64 || req.name.chars().any(char::is_control) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let config = app_state.config.server_config();
    let session = app_state.server_state.session.read().await;
    let mut tokens = app_state.server_state.resume_tokens.lock().await;
    let now = Instant::now();
    tokens.expire(
        now,
        Duration::from_secs(config.token_expire_seconds),
        Duration::from_secs(config.resume_window_seconds),
    );
    let mut user = match req.resume_token {
        Some(token) => tokens
            .user(token)
            .cloned()
            .ok_or(StatusCode::UNAUTHORIZED)?,
        None => {
            if tokens.len() >= config.max_clients.saturating_mul(4) {
                return Err(StatusCode::TOO_MANY_REQUESTS);
            }
            UserData {
                id: Uuid::new_v4(),
                name: req.name,
                team_id: None,
                role_id: None,
            }
        }
    };
    session
        .team_for_join(app_state.config.lobby_config(), req.team_id)
        .map_err(|_| StatusCode::CONFLICT)?;
    user.team_id = req
        .team_id
        .filter(|_| app_state.config.lobby_config().teams_enabled);
    user.role_id = req.role_id;
    let token = encode_token(&app_state, &user)?;
    let resume_token = match req.resume_token {
        Some(token) => {
            tokens.refresh(token, now);
            token
        }
        None => tokens.issue(user.clone(), now),
    };
    Ok(Json(JoinResponse {
        token,
        user,
        resume_token,
    }))
}

fn encode_token(app_state: &AppState, user: &UserData) -> Result<String, StatusCode> {
    let network = &app_state.config.app.network;
    let server = app_state.config.server_config();

    let current_time = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_| {
        tracing::error!("System time error during token generation");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let server_ip: IpAddr = server
        .bind_ip
        .parse()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let server_addr = SocketAddr::new(server_ip, server.port);

    let client_id = rand::random::<u64>();
    let private_key = &app_state.config.private_key;

    let serialized = postcard::to_allocvec(user).map_err(|error| {
        tracing::error!("Failed to encode user data: {}", error);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let mut user_data = [0u8; renet2_netcode::NETCODE_USER_DATA_BYTES];
    user_data
        .get_mut(..serialized.len())
        .ok_or(StatusCode::BAD_REQUEST)?
        .copy_from_slice(&serialized);

    let token = ConnectToken::generate(
        current_time,
        network.protocol_id,
        server.token_expire_seconds,
        client_id,
        server.timeout_seconds,
        neia_shared::server::channel::UDP_SOCKET_ID,
        vec![server_addr],
        Some(&user_data),
        private_key,
    )
    .map_err(|error| {
        tracing::error!("Failed to generate token: {}", error);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let mut buf = Vec::new();
    token.write(&mut buf).map_err(|error| {
        tracing::error!("Failed to write token: {}", error);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(hex::encode(buf))
}
