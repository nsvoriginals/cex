use axum::Router;
use axum::routing::{delete, get, post};
use std::path::PathBuf;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

use crate::api::auth_handlers;
use crate::api::handlers;
use crate::api::state::AppState;
use crate::api::ws::ws_handler;

pub fn router(state: AppState, web_dir: Option<PathBuf>) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let api = Router::new()
        .route("/health", get(handlers::health))
        .route("/auth/register", post(auth_handlers::register))
        .route("/auth/login", post(auth_handlers::login))
        .route("/v1/symbols", get(handlers::list_symbols))
        .route("/v1/ticker", get(handlers::list_tickers))
        .route("/v1/orders", post(handlers::place_order))
        .route(
            "/v1/orders/:symbol/:order_id",
            delete(handlers::cancel_order),
        )
        .route("/v1/orderbook/:symbol", get(handlers::get_orderbook))
        .route("/v1/trades/:symbol", get(handlers::get_trades))
        .route("/v1/me/orders", get(handlers::my_orders))
        .route("/ws", get(ws_handler));

    let mut app = api;

    if let Some(dir) = web_dir {
        let index = dir.join("index.html");
        let serve = ServeDir::new(dir).not_found_service(ServeFile::new(index));
        app = app.fallback_service(serve);
    }

    app.with_state(state)
        .layer(TraceLayer::new_for_http())
        .layer(cors)
}
