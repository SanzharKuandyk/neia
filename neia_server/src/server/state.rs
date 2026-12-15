use std::sync::Mutex as StdMutex;

use hashbrown::HashMap;
use neia_shared::{game::config::GameConfig, game::lobby::LobbyConfig};
use tokio::sync::{Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard};
use uuid::Uuid;

use crate::server::session::SessionState;

#[derive(Default, Debug)]
pub struct OwnerInfo {
    pub cid: Option<u64>,
    pub player_id: Option<Uuid>,
}

#[derive(Debug)]
pub struct ServerState {
    pub(crate) resume_tokens: Mutex<super::identity::ResumeTokens>,
    pub(crate) join_tickets: StdMutex<super::identity::JoinTickets>,
    /// To differentiate who is the host.
    pub owner_info: Mutex<OwnerInfo>,
    /// Mapping from connection (client_id) to player_id.
    pub client_map: Mutex<HashMap<u64, Uuid>>,
    /// Session state (Lobby -> InGame -> Finished).
    pub session: RwLock<SessionState>,
}

impl ServerState {
    pub fn new(config: GameConfig, lobby_config: LobbyConfig) -> Self {
        Self {
            resume_tokens: Mutex::default(),
            join_tickets: StdMutex::default(),
            owner_info: Mutex::new(OwnerInfo::default()),
            client_map: Mutex::new(HashMap::new()),
            session: RwLock::new(SessionState::new_lobby(config, lobby_config)),
        }
    }

    pub async fn get_owner_info(&self) -> MutexGuard<'_, OwnerInfo> {
        self.owner_info.lock().await
    }

    /// Get a player's UUID by their client_id.
    pub async fn get_player_id(&self, client_id: u64) -> Option<Uuid> {
        let client_map = self.client_map.lock().await;
        client_map.get(&client_id).copied()
    }

    pub async fn get_session_state(&self) -> RwLockReadGuard<'_, SessionState> {
        self.session.read().await
    }

    pub async fn get_session_state_mut(&self) -> RwLockWriteGuard<'_, SessionState> {
        self.session.write().await
    }
}
