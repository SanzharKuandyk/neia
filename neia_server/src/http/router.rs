use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderValue, header};
use axum::routing::post;
use axum::{http::StatusCode, response::IntoResponse};
use tower::ServiceBuilder;
use tower_http::{
    limit::RequestBodyLimitLayer, set_header::SetResponseHeaderLayer, timeout::TimeoutLayer,
    trace::TraceLayer,
};

use crate::AppState;
//use crate::config::metrics::metrics_endpoint;

use super::token_handler::token_handler;

pub fn create_router(State(state): State<Arc<AppState>>) -> Router {
    let server_header_value = HeaderValue::from_str(&state.config.http_config.server_header_value)
        .unwrap_or_else(|_| HeaderValue::from_static("CXC"));

    Router::new()
        .route("/connect", post(token_handler))
        .route("/token", post(token_handler))
        //.route("/metrics", get(metrics_endpoint))
        .fallback(handler_404)
        .layer(
            ServiceBuilder::new()
                .layer(TraceLayer::new_for_http())
                .layer(SetResponseHeaderLayer::if_not_present(
                    header::SERVER,
                    server_header_value,
                ))
                .layer(RequestBodyLimitLayer::new(
                    state.config.http_config.max_request_body_size,
                ))
                .layer(TimeoutLayer::with_status_code(
                    StatusCode::REQUEST_TIMEOUT,
                    Duration::from_millis(state.config.http_config.request_timeout),
                )),
        )
        .with_state(state)
}

pub async fn handler_404() -> impl IntoResponse {
    (StatusCode::NOT_FOUND, "nothing to see here")
}
