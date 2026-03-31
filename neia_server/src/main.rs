use neia_defaults::CorePlugin;
use neia_server::{Config, Server};
use neia_shared::ServerError;
use neia_shared::game::config::GameConfig;
use neia_shared::server::registry::RegistryBuilder;

#[tokio::main]
pub async fn main() -> Result<(), ServerError> {
    let config = Config::new()?;
    let game_config = GameConfig::default();

    let mut builder = RegistryBuilder::new();
    builder.add_plugin(&CorePlugin);
    // builder.add_plugin(&MyGamePlugin);
    let registry = builder.build();

    let server = Server::new(config, game_config, registry)
        .map_err(|e| ServerError::InitializationError(Some(e.to_string().into())))?;

    server.start(true).await;

    Ok(())
}
