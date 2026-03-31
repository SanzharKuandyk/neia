use neia_shared::ServerError;
use neia_shared::game::GameConfig;

use crate::config::types::FullConfigFile;

pub fn validate_config(_cfg: &GameConfig) -> Result<(), ServerError> {
    // Game-specific config validation goes here.
    Ok(())
}

/// Validate the full configuration (cross-field validation)
pub fn validate_full_config(cfg: &FullConfigFile) -> Result<(), ServerError> {
    // Port conflict validation
    if cfg.http.port == cfg.server.port {
        return Err(ServerError::ConfigurationError {
            config_type: Some("network".into()),
            reason: format!(
                "HTTP port ({}) and game server port cannot be the same",
                cfg.http.port
            )
            .into(),
        });
    }

    // Resource limits validation
    const MAX_SAFE_CLIENTS: usize = 1000;
    if cfg.server.max_clients > MAX_SAFE_CLIENTS {
        return Err(ServerError::ConfigurationError {
            config_type: Some("server".into()),
            reason: format!(
                "max_clients ({}) exceeds safe limit ({})",
                cfg.server.max_clients, MAX_SAFE_CLIENTS
            )
            .into(),
        });
    }

    // Memory sanity checks
    const MAX_MEMORY_PER_CHANNEL: usize = 100 * 1024 * 1024; // 100 MB
    if cfg.server.max_memory_usage_bytes > MAX_MEMORY_PER_CHANNEL {
        return Err(ServerError::ConfigurationError {
            config_type: Some("server".into()),
            reason: format!(
                "max_memory_usage_bytes ({}) exceeds safe limit ({} MB)",
                cfg.server.max_memory_usage_bytes,
                MAX_MEMORY_PER_CHANNEL / 1024 / 1024
            )
            .into(),
        });
    }

    if cfg.server.client_max_memory_usage_bytes > MAX_MEMORY_PER_CHANNEL {
        return Err(ServerError::ConfigurationError {
            config_type: Some("server".into()),
            reason: format!(
                "client_max_memory_usage_bytes ({}) exceeds safe limit ({} MB)",
                cfg.server.client_max_memory_usage_bytes,
                MAX_MEMORY_PER_CHANNEL / 1024 / 1024
            )
            .into(),
        });
    }

    // Shutdown timeout validation
    if cfg.shutdown.timeout_secs < cfg.shutdown.graceful_wait_secs {
        return Err(ServerError::ConfigurationError {
            config_type: Some("shutdown".into()),
            reason: format!(
                "shutdown timeout ({}) must be >= graceful wait time ({})",
                cfg.shutdown.timeout_secs, cfg.shutdown.graceful_wait_secs
            )
            .into(),
        });
    }

    // Validate game config
    validate_config(&cfg.game)?;

    Ok(())
}
