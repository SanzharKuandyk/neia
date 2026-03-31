use neia_shared::game::config::GameConfig;
use neia_shared::game::lobby::LobbyConfig;
use serde::{Deserialize, Serialize};

use super::http::HttpConfigData;
use super::server::ServerConfigData;
use super::shutdown::ShutdownConfigData;

/// Top-level configuration file structure.
/// Maps to the complete YAML/JSON config file format.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FullConfigFile {
    pub server: ServerConfigData,
    pub http: HttpConfigData,
    #[serde(default)]
    pub shutdown: ShutdownConfigData,
    #[serde(default)]
    pub lobby: LobbyConfig,
    pub game: GameConfig,
}
