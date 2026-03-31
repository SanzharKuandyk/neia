use clap::Parser;

use neia_shared::game::lobby::LobbyConfig;
use neia_shared::ServerError;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::{filter::EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

pub mod args;
pub mod loaders;
pub mod metrics;
pub mod types;

// Re-export commonly used functions and types
pub use loaders::{default_config_path, load_full_config, load_game_config, override_config_path};
pub use types::{HttpConfig, ServerConfig, ShutdownConfig};

use self::args::Args;

#[derive(Debug, Clone)]
pub struct Config {
    pub args: Args,
    pub http_config: HttpConfig,
    pub server_config: ServerConfig,
    pub shutdown_config: ShutdownConfig,
    /// Lobby constraints (server-level, not game-level).
    pub lobby_config: LobbyConfig,
}

impl Config {
    pub fn new() -> Result<Self, ServerError> {
        Self::new_with_tracing(true)
    }

    /// Create config with optional tracing initialization
    /// Set init_tracing=false when embedding server (e.g., in GDExtension)
    pub fn new_with_tracing(init_tracing: bool) -> Result<Self, ServerError> {
        let args = Args::parse();
        Self::new_with_args(init_tracing, args)
    }

    /// Create config with provided args (for embedded scenarios)
    pub fn new_with_args(init_tracing: bool, args: Args) -> Result<Self, ServerError> {
        let app_env = std::env::var("APP_ENV").unwrap_or_else(|_| "production".into());
        let max_log_files: usize = if let Ok(n) = std::env::var("MAX_LOG_FILES") {
            n.parse()
                .expect("Failed to parse env `MAX_LOG_FILES` environment variable as usize")
        } else {
            5
        };

        if init_tracing {
            let log_level = match app_env.as_str() {
                "development" | "dev" => "debug",
                "production" | "prod" => "info",
                _ => "info",
            };

            let server_log_dir = "logs/server";
            let _ = std::fs::create_dir_all(server_log_dir);

            let file_appender: RollingFileAppender = RollingFileAppender::builder()
                .rotation(Rotation::DAILY)
                .filename_prefix("server")
                .filename_suffix("log")
                .max_log_files(max_log_files)
                .build(server_log_dir)
                .map_err(|e| {
                    ServerError::InitializationError(Some(
                        format!("Failed to create file appender for logs: {}", e,).into(),
                    ))
                })?;
            let (file_writer, _guard) = tracing_appender::non_blocking(file_appender);

            // Console logger (colored)
            let console_layer = fmt::layer().pretty().with_target(true);

            // File layer (no ANSI)
            let file_layer = fmt::layer().with_ansi(false).with_writer(file_writer);

            tracing_subscriber::registry()
                .with(EnvFilter::new(log_level))
                .with(console_layer)
                .with(file_layer)
                .init();

            tracing::info!("App starting in {} mode", app_env);
        } else {
            tracing::info!("Config created (tracing already initialized)");
        }

        if args.no_auth {
            tracing::debug!("Starting without auth");
        }
        if args.no_state {
            tracing::debug!("Starting without state");
        }

        let http_config = HttpConfig::new();
        let server_config = ServerConfig::new();
        let shutdown_config = ShutdownConfig::new();
        let lobby_config = LobbyConfig::default();

        Ok(Config {
            args,
            http_config,
            server_config,
            shutdown_config,
            lobby_config,
        })
    }
}
