use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::{Json, extract::State, http::StatusCode};
use neia_shared::{JoinGrant, JoinRequest, JoinResponse, UserData};
use uuid::Uuid;

use crate::{AppState, server::transport::TransportIdentity};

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
    let token = encode_grant(&app_state, &user, now)?;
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

fn encode_grant(app_state: &AppState, user: &UserData, now: Instant) -> Result<String, StatusCode> {
    let server = app_state.config.server_config();
    let server_ip: IpAddr = server
        .bind_ip
        .parse()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let server_addr = SocketAddr::new(server_ip, server.port);

    let secret = app_state
        .server_state
        .join_tickets
        .lock()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .issue(
            TransportIdentity {
                id: user.id,
                name: user.name.clone(),
            },
            now,
            Duration::from_secs(server.token_expire_seconds.max(1)),
        );

    let grant = JoinGrant {
        server_addr,
        fingerprint: app_state.config.certificate.fingerprint().into_bytes(),
        credential: secret.to_vec(),
    };
    let encoded = postcard::to_allocvec(&grant).map_err(|error| {
        tracing::error!("Failed to encode join grant: {}", error);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    Ok(hex::encode(encoded))
}
