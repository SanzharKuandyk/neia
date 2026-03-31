use std::fs;
use std::path::Path;

use neia_shared::game::config::GameConfig;
use neia_shared::ServerError;

use crate::config::args::Args;
use crate::config::types::{FullConfigFile, HttpConfig, ServerConfig, ShutdownConfig};
use crate::config::Config;

use super::validation;

/// Recursively merge override JSON values into base.
/// Objects are merged field-by-field, other types are replaced entirely.
fn merge_json_values(base: &mut serde_json::Value, override_val: serde_json::Value) {
    match (base, override_val) {
        (serde_json::Value::Object(base_map), serde_json::Value::Object(override_map)) => {
            for (key, override_v) in override_map {
                if let Some(base_v) = base_map.get_mut(&key) {
                    merge_json_values(base_v, override_v);
                } else {
                    base_map.insert(key, override_v);
                }
            }
        }
        (base, override_val) => *base = override_val,
    }
}

/// Load full configuration file (server, http, shutdown, lobby, game) from YAML
fn load_full_config_file(path: &Path) -> Result<FullConfigFile, ServerError> {
    let data = fs::read_to_string(path).map_err(|e| {
        ServerError::InitializationError(Some(
            format!("Failed to read config file at {}: {}", path.display(), e).into(),
        ))
    })?;

    let cfg: FullConfigFile = serde_yaml::from_str(&data).map_err(|e| {
        ServerError::DecodeError(Some(format!("Failed to parse YAML config: {}", e).into()))
    })?;

    Ok(cfg)
}

/// Merge override config (as JSON) into full config
fn merge_full_configs(
    base: FullConfigFile,
    override_path: &Path,
) -> Result<FullConfigFile, ServerError> {
    let mut base_value = serde_json::to_value(&base)
        .map_err(|e| ServerError::DecodeError(Some(e.to_string().into())))?;

    let data = fs::read_to_string(override_path).map_err(|e| {
        ServerError::InitializationError(Some(
            format!("Failed to read override config: {e}").into(),
        ))
    })?;
    let override_value: serde_json::Value = serde_json::from_str(&data).map_err(|e| {
        ServerError::DecodeError(Some(format!("Failed to parse override JSON: {e}").into()))
    })?;

    merge_json_values(&mut base_value, override_value);

    let merged = serde_json::from_value(base_value).map_err(|e| {
        ServerError::DecodeError(Some(
            format!("Failed to deserialize merged config: {e}").into(),
        ))
    })?;

    Ok(merged)
}

/// Load full configuration from file paths.
/// Returns (Config, GameConfig) tuple.
pub fn load_full_config(
    default_path: &Path,
    override_path: Option<&Path>,
    args: Args,
) -> Result<(Config, GameConfig), ServerError> {
    let full_config = load_full_config_file(default_path)?;

    let merged = if let Some(override_path) = override_path {
        if override_path.exists() {
            match merge_full_configs(full_config.clone(), override_path) {
                Ok(merged) => merged,
                Err(e) => {
                    tracing::warn!("Failed to merge override config, using defaults: {e}");
                    full_config
                }
            }
        } else {
            full_config
        }
    } else {
        full_config
    };

    validation::validate_full_config(&merged)?;

    let http_config = HttpConfig::from_data(merged.http);
    let server_config = ServerConfig::from_data(merged.server);
    let shutdown_config = ShutdownConfig::from_data(merged.shutdown);
    let lobby_config = merged.lobby;

    let config = Config {
        args,
        http_config,
        server_config,
        shutdown_config,
        lobby_config,
    };

    Ok((config, merged.game))
}
