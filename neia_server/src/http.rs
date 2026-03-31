use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::State;
use tokio::net::TcpListener;

use crate::AppState;

pub mod router;
pub mod token_handler;

use router::create_router;

pub async fn run(
    app_state: Arc<AppState>,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> Result<(), Box<dyn std::error::Error>> {
    let addr = SocketAddr::from(([0, 0, 0, 0], app_state.config.http_config.server_port));
    let listener = TcpListener::bind(&addr).await.map_err(|e| {
        tracing::error!("Failed to bind HTTP listener on {}: {}", addr, e);
        Box::new(e) as Box<dyn std::error::Error>
    })?;

    let local_addr = listener.local_addr().map_err(|e| {
        tracing::error!("Failed to get local address: {}", e);
        Box::new(e) as Box<dyn std::error::Error>
    })?;

    tracing::info!("HTTP server listening on {}", local_addr);

    let app = create_router(State(app_state));

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await
        .map_err(|e| {
            tracing::error!("HTTP server error: {}", e);
            Box::new(e) as Box<dyn std::error::Error>
        })?;

    tracing::info!("HTTP server shut down gracefully");
    Ok(())
}
