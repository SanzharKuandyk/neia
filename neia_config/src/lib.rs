use std::fs;
use std::path::{Path, PathBuf};

use neia_shared::app::AppConfig;
use neia_shared::game::config::GameConfig;

pub struct LoadedConfigs {
    pub root: PathBuf,
    pub app: AppConfig,
    pub game: GameConfig,
}

impl LoadedConfigs {
    pub fn load_from_workspace_root(root: impl Into<PathBuf>) -> Result<Self, String> {
        let root = root.into();
        let app = load_toml::<AppConfig>(&root.join("configs/app.toml"))?;
        let game = load_toml::<GameConfig>(&root.join("configs/game.toml"))?;
        Ok(Self { root, app, game })
    }
}

fn load_toml<T>(path: &Path) -> Result<T, String>
where
    T: serde::de::DeserializeOwned,
{
    let source = fs::read_to_string(path)
        .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    toml::from_str(&source).map_err(|err| format!("failed to parse {}: {err}", path.display()))
}
