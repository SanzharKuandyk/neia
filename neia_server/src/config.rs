use std::path::PathBuf;

use clap::Parser;
use neia_config::LoadedConfigs;
use neia_shared::{
    ServerError, TransportMode,
    app::{AppConfig, HttpRuntimeConfig, ServerRuntimeConfig, ShutdownRuntimeConfig},
    game::lobby::LobbyConfig,
};
use sapsan::Certificate;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::{filter::EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

pub mod metrics;

#[derive(Debug, Default, Parser, Clone)]
pub struct Args {
    #[arg(long, action)]
    pub no_auth: bool,
    #[arg(long, action)]
    pub no_state: bool,
    #[arg(long, default_value = ".")]
    pub root: PathBuf,
    #[arg(long)]
    pub transport: Option<TransportMode>,
    #[arg(long)]
    pub steam_app_id: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub args: Args,
    pub app: AppConfig,
    /// Ephemeral or loaded ECDSA P-256 certificate used by Sapsan's DTLS 1.3 transport.
    pub certificate: Certificate,
}

impl Config {
    pub fn new() -> Result<(Self, neia_shared::game::config::GameConfig), ServerError> {
        let args = Args::parse();
        let mut loaded = LoadedConfigs::load_from_workspace_root(&args.root)
            .map_err(|err| ServerError::InitializationError(Some(err.into())))?;
        if let Some(mode) = args.transport {
            loaded.app.transport.mode = mode;
        }
        if let Some(app_id) = args.steam_app_id {
            loaded.app.transport.steam_app_id = Some(app_id);
        }
        validate_transport(&loaded.app)?;
        init_tracing(&loaded.app)?;
        let certificate = Certificate::generate_self_signed().map_err(|err| {
            ServerError::InitializationError(Some(
                format!("Failed to generate DTLS server certificate: {err}").into(),
            ))
        })?;
        Ok((
            Self {
                args,
                app: loaded.app,
                certificate,
            },
            loaded.game,
        ))
    }

    pub fn http_config(&self) -> &HttpRuntimeConfig {
        &self.app.http
    }

    pub fn server_config(&self) -> &ServerRuntimeConfig {
        &self.app.server
    }

    pub fn shutdown_config(&self) -> &ShutdownRuntimeConfig {
        &self.app.shutdown
    }

    pub fn lobby_config(&self) -> &LobbyConfig {
        &self.app.lobby
    }
}

fn validate_transport(app: &AppConfig) -> Result<(), ServerError> {
    if app.transport.mode != TransportMode::Steam {
        return Ok(());
    }

    #[cfg(not(feature = "steam"))]
    {
        Err(ServerError::ConfigurationError {
            config_type: Some("transport".into()),
            reason: "Steam mode requires building neia_server with `--features steam`".into(),
        })
    }

    #[cfg(feature = "steam")]
    {
        if app.transport.steam_app_id.is_none() {
            return Err(ServerError::ConfigurationError {
                config_type: Some("transport".into()),
                reason: "Steam mode requires `transport.steam_app_id` or `--steam-app-id`".into(),
            });
        }
        Ok(())
    }
}

fn init_tracing(app: &AppConfig) -> Result<(), ServerError> {
    let server_log_dir = "logs/server";
    let _ = std::fs::create_dir_all(server_log_dir);

    let file_appender: RollingFileAppender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("server")
        .filename_suffix("log")
        .max_log_files(app.app.max_log_files)
        .build(server_log_dir)
        .map_err(|err| {
            ServerError::InitializationError(Some(
                format!("Failed to create file appender for logs: {err}").into(),
            ))
        })?;
    let (file_writer, _guard) = tracing_appender::non_blocking(file_appender);

    let log_level = match app.app.app_env.as_str() {
        "development" | "dev" => "debug",
        "production" | "prod" => "info",
        _ => "info",
    };

    let console_layer = fmt::layer().pretty().with_target(true);
    let file_layer = fmt::layer().with_ansi(false).with_writer(file_writer);

    tracing_subscriber::registry()
        .with(EnvFilter::new(log_level))
        .with(console_layer)
        .with(file_layer)
        .try_init()
        .ok();

    tracing::info!("App starting in {} mode", app.app.app_env);
    Ok(())
}

#[cfg(test)]
mod tests {
    use neia_shared::TransportMode;

    #[test]
    #[cfg(not(feature = "steam"))]
    fn steam_requires_feature() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace root");
        let mut loaded =
            neia_config::LoadedConfigs::load_from_workspace_root(root).expect("config should load");
        loaded.app.transport.mode = TransportMode::Steam;
        loaded.app.transport.steam_app_id = Some(480);
        assert!(super::validate_transport(&loaded.app).is_err());
    }

    #[test]
    #[cfg(feature = "steam")]
    fn steam_requires_app_id() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace root");
        let mut loaded =
            neia_config::LoadedConfigs::load_from_workspace_root(root).expect("config should load");
        loaded.app.transport.mode = TransportMode::Steam;
        loaded.app.transport.steam_app_id = None;
        assert!(super::validate_transport(&loaded.app).is_err());
    }
}
