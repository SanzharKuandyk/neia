use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Data embedded in the ConnectToken, decoded on server connect.
#[derive(Serialize, Deserialize)]
pub struct UserData {
    pub id: Uuid,
    pub name: String,
    /// Team the player wants to join. None for FFA or spectator.
    pub team_id: Option<u8>,
    /// Preferred role ID (e.g., "game.warrior"). If None, a default may be assigned.
    pub role_id: Option<String>,
}
