use std::net::SocketAddr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::server::delta::{Delta, DeltaPriority};
use crate::{GameConfig, LobbyConfig, LobbyPlayer, Player, Team, UserData};

/// Secret issued by the server for reconnecting to the same player identity.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ResumeToken(pub Uuid);

#[derive(Serialize, Deserialize)]
pub struct JoinRequest {
    pub name: String,
    pub team_id: Option<u8>,
    pub role_id: Option<String>,
    pub resume_token: Option<ResumeToken>,
}

/// Connection material encoded inside [`JoinResponse::token`] for Sapsan DTLS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinGrant {
    pub server_addr: SocketAddr,
    pub fingerprint: [u8; 32],
    pub credential: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
pub struct JoinResponse {
    /// Hex-encoded postcard [`JoinGrant`] for establishing a pinned DTLS connection.
    pub token: String,
    pub user: UserData,
    pub resume_token: ResumeToken,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SessionSnapshot {
    Lobby {
        config: LobbyConfig,
        teams: Vec<Team>,
        players: Vec<LobbyPlayer>,
    },
    InGame {
        config: GameConfig,
        teams: Vec<Team>,
        players: Vec<Player>,
    },
}

/// Authoritative state for a client that has just joined.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JoinSnapshot {
    pub user: UserData,
    pub session: SessionSnapshot,
}

impl JoinSnapshot {
    pub const NAME: &'static str = "sys.join_snapshot";
}

impl Delta for JoinSnapshot {
    fn delta_type(&self) -> &'static str {
        Self::NAME
    }
    fn priority(&self) -> DeltaPriority {
        DeltaPriority::Critical
    }
}
