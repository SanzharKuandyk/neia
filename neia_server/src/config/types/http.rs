use std::env;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HttpConfigData {
    pub port: u16,
    pub header_value: String,
    pub request_timeout_ms: u64,
    #[serde(default = "default_max_request_body_size")]
    pub max_request_body_size: usize,
}

fn default_max_request_body_size() -> usize {
    16384
}

#[derive(Debug, Default, Clone)]
pub struct HttpConfig {
    pub server_port: u16,
    pub server_header_value: String,
    pub request_timeout: u64,
    pub max_request_body_size: usize,
}

impl HttpConfig {
    /// Create HttpConfig from environment variables (for main.rs testing)
    pub fn new() -> Self {
        let server_port = env::var("HTTP_SERVER_PORT")
            .expect("Failed to load `HTTP_SERVER_PORT` environment variable. Ensure it's set in .env or environment.")
            .parse::<u16>()
            .expect("Failed to parse `HTTP_SERVER_PORT` as u16. Expected valid port (0-65535).");
        let server_header_value = env::var("HTTP_SERVER_HEADER_VALUE")
            .expect("Failed to load `HTTP_SERVER_HEADER_VALUE` environment variable. Ensure it's set in .env or environment.");
        let request_timeout = env::var("HTTP_REQUEST_TIMEOUT")
            .expect("Failed to load `HTTP_REQUEST_TIMEOUT` environment variable. Ensure it's set in .env or environment.")
            .parse::<u64>()
            .expect("Failed to parse `HTTP_REQUEST_TIMEOUT` as u64. Expected valid milliseconds.");
        let max_request_body_size = env::var("HTTP_MAX_REQUEST_BODY_SIZE")
            .unwrap_or_else(|_| "16384".to_string())
            .parse::<usize>()
            .expect("Failed to parse `HTTP_MAX_REQUEST_BODY_SIZE` as usize. Expected valid bytes.");

        Self {
            server_port,
            server_header_value,
            request_timeout,
            max_request_body_size,
        }
    }

    /// Create HttpConfig from deserialized data (for config file loading)
    pub fn from_data(data: HttpConfigData) -> Self {
        Self {
            server_port: data.port,
            server_header_value: data.header_value,
            request_timeout: data.request_timeout_ms,
            max_request_body_size: data.max_request_body_size,
        }
    }
}
