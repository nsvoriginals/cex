use axum::Json;
use axum::extract::{Path, Query, State};
use serde::Deserialize;

use crate::api::dto::{
    CancelOrderResponse, CreateOrderRequest, HealthResponse, MyOrdersResponse, OrderBookResponse,
    PlaceOrderResponse, SymbolsResponse, TickerListResponse, TradesResponse,
};
use crate::api::state::AppState;
use crate::auth::AuthUser;
use crate::engine::NewOrderRequest;
use crate::error::{ExchangeError, ExchangeResult};
use crate::events::MarketEvent;
use crate::services;
use crate::types::OrderId;

#[derive(Debug, Deserialize)]
pub struct DepthQuery {
    #[serde(default = "default_depth")]
    pub depth: usize,
}

fn default_depth() -> usize {
    20
}

#[derive(Debug, Deserialize)]
pub struct TradesQuery {
    #[serde(default = "default_trade_limit")]
    pub limit: i64,
}

fn default_trade_limit() -> i64 {
    50
}

#[derive(Debug, Deserialize)]
pub struct MyOrdersQuery {
    #[serde(default = "default_my_limit")]
    pub limit: i64,
}

fn default_my_limit() -> i64 {
    100
}

pub async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

pub async fn list_symbols(State(state): State<AppState>) -> Json<SymbolsResponse> {
    let engine = state.engine.lock().await;
    Json(SymbolsResponse {
        symbols: engine.symbols(),
    })
}

pub async fn list_tickers(State(state): State<AppState>) -> Json<TickerListResponse> {
    let engine = state.engine.lock().await;
    Json(TickerListResponse {
        tickers: engine.ticker_snapshot(),
    })
}

pub async fn place_order(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<CreateOrderRequest>,
) -> ExchangeResult<Json<PlaceOrderResponse>> {
    let outcome = services::execute_place(
        &state,
        NewOrderRequest {
            user_id: user.user_id,
            symbol: req.symbol,
            side: req.side,
            order_type: req.order_type,
            quantity: req.quantity,
            price: req.price,
        },
    )
    .await?;
    Ok(Json(PlaceOrderResponse {
        order: outcome.order,
        trades: outcome.trades,
    }))
}

pub async fn cancel_order(
    State(state): State<AppState>,
    user: AuthUser,
    Path((symbol, order_id)): Path<(String, OrderId)>,
) -> ExchangeResult<Json<CancelOrderResponse>> {
    let owner = state.db.order_owner(order_id).await?;
    match owner {
        Some(uid) if uid == user.user_id => {}
        Some(_) => return Err(ExchangeError::Forbidden("not your order".into())),
        None => return Err(ExchangeError::OrderNotFound(order_id)),
    }

    let order = {
        let mut engine = state.engine.lock().await;
        let order = engine.cancel_order(&symbol, order_id)?;
        state.db.upsert_order(&order).await?;
        order
    };

    let _ = state.events.send(MarketEvent::OrderUpdate {
        user_id: order.user_id,
        order: order.clone(),
    });
    services::publish_orderbook_update(&state, &symbol).await;

    Ok(Json(CancelOrderResponse { order }))
}

pub async fn get_orderbook(
    State(state): State<AppState>,
    Path(symbol): Path<String>,
    Query(q): Query<DepthQuery>,
) -> ExchangeResult<Json<OrderBookResponse>> {
    let engine = state.engine.lock().await;
    let snapshot = engine.snapshot(&symbol, q.depth.min(500))?;
    Ok(Json(OrderBookResponse { snapshot }))
}

pub async fn get_trades(
    State(state): State<AppState>,
    Path(symbol): Path<String>,
    Query(q): Query<TradesQuery>,
) -> ExchangeResult<Json<TradesResponse>> {
    {
        let engine = state.engine.lock().await;
        if !engine.symbols().iter().any(|s| s == &symbol) {
            return Err(ExchangeError::UnknownSymbol(symbol));
        }
    }
    let limit = q.limit.clamp(1, 500);
    let trades = state.db.recent_trades(&symbol, limit).await?;
    Ok(Json(TradesResponse { symbol, trades }))
}

pub async fn my_orders(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<MyOrdersQuery>,
) -> ExchangeResult<Json<MyOrdersResponse>> {
    let limit = q.limit.clamp(1, 500);
    let orders = state.db.orders_for_user(user.user_id, limit).await?;
    Ok(Json(MyOrdersResponse {
        user_id: user.user_id,
        username: user.username,
        orders,
    }))
}
