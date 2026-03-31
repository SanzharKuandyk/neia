use std::env;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct ShutdownConfigData {
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
    #[serde(default = "default_graceful_wait_secs")]
    pub graceful_wait_secs: u64,
}

fn default_timeout_secs() -> u64 {
    30
}

fn default_graceful_wait_secs() -> u64 {
    5
}

/// Configuration for graceful server shutdown behavior.
#[derive(Debug, Clone)]
pub struct ShutdownConfig {
    /// Maximum time in seconds to wait for services to shutdown gracefully before forcing exit
    pub timeout_secs: u64,
    /// Time in seconds to allow tasks to cleanup after shutdown signal is sent
    pub graceful_wait_secs: u64,
}

impl ShutdownConfig {
    /// Create ShutdownConfig from environment variables (for main.rs testing)
    pub fn new() -> Self {
        let timeout_secs = env::var("SHUTDOWN_TIMEOUT_SECS")
            .unwrap_or_else(|_| "30".to_string())
            .parse()
            .expect("Failed to parse `SHUTDOWN_TIMEOUT_SECS` environment variable as u64.");

        let graceful_wait_secs = env::var("SHUTDOWN_GRACEFUL_WAIT_SECS")
            .unwrap_or_else(|_| "5".to_string())
            .parse()
            .expect("Failed to parse `SHUTDOWN_GRACEFUL_WAIT_SECS` environment variable as u64.");

        ShutdownConfig {
            timeout_secs,
            graceful_wait_secs,
        }
    }

    /// Create ShutdownConfig from deserialized data (for config file loading)
    pub fn from_data(data: ShutdownConfigData) -> Self {
        Self {
            timeout_secs: data.timeout_secs,
            graceful_wait_secs: data.graceful_wait_secs,
        }
    }
}

impl Default for ShutdownConfig {
    fn default() -> Self {
        Self {
            timeout_secs: 30,
            graceful_wait_secs: 5,
        }
    }
}
