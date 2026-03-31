use std::fs;
use std::path::Path;

use neia_shared::ServerError;
use neia_shared::game::config::GameConfig;

use super::paths::{default_config_path, override_config_path};
use super::validation;

/// Load GameConfig from a YAML file
fn load_game_config_file(path: &Path) -> Result<GameConfig, ServerError> {
    let data = fs::read_to_string(path).map_err(|e| {
        ServerError::InitializationError(Some(
            format!(
                "Failed to read game config file at {}: {}",
                path.display(),
                e
            )
            .into(),
        ))
    })?;
    let cfg: GameConfig = serde_yaml::from_str(&data)
        .map_err(|e| ServerError::DecodeError(Some(format!("Failed to parse YAML: {e}").into())))?;
    Ok(cfg)
}

/// Merge override config (as JSON) into base GameConfig.
///
/// Uses JSON value merging: any fields present in the override JSON will replace
/// corresponding fields in the base config, recursively. Nested objects and arrays are merged.
/// All serde validators on GameConfig fields will run during final deserialization.
fn merge_game_configs(base: GameConfig, override_path: &Path) -> Result<GameConfig, ServerError> {
    // Convert base to JSON value for merging
    let mut base_value = serde_json::to_value(&base)
        .map_err(|e| ServerError::DecodeError(Some(e.to_string().into())))?;

    // Load override as JSON value
    let data = fs::read_to_string(override_path).map_err(|e| {
        ServerError::InitializationError(Some(
            format!("Failed to read override config: {e}").into(),
        ))
    })?;
    let override_value: serde_json::Value = serde_json::from_str(&data).map_err(|e| {
        ServerError::DecodeError(Some(format!("Failed to parse override JSON: {e}").into()))
    })?;

    // Recursively merge override into base
    merge_json_values(&mut base_value, override_value);

    // Convert back to GameConfig (all serde validators run here)
    let merged = serde_json::from_value(base_value).map_err(|e| {
        ServerError::DecodeError(Some(
            format!("Failed to deserialize merged game config: {e}").into(),
        ))
    })?;

    Ok(merged)
}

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

/// Load GameConfig from default paths (config/default_config.yaml + config/override_config.json)
/// This is a convenience function for loading ONLY the GameConfig portion.
/// For loading full server config, use `load_full_config` instead.
pub fn load_game_config() -> Result<GameConfig, ServerError> {
    let base = load_game_config_file(&default_config_path())?;

    // Try to merge overrides, but fall back to default if it fails
    let override_path = override_config_path();
    let config = if override_path.exists() {
        match merge_game_configs(base.clone(), &override_path) {
            Ok(merged) => merged,
            Err(e) => {
                tracing::warn!("Failed to merge override config, using defaults: {e}");
                base
            }
        }
    } else {
        base
    };

    validation::validate_config(&config)?;
    Ok(config)
}
