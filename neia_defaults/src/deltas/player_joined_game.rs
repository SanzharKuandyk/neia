use neia_shared::Player;
use neia_shared::server::delta::Delta;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerJoinedGame(pub Player);

impl Delta for PlayerJoinedGame {
    fn delta_type(&self) -> &'static str {
        "sys.player_joined_game"
    }
}
