use serde::{Deserialize, Serialize};

use crate::engine::{OrderBookSnapshot, Ticker};
use crate::orders::{Order, OrderType};
use crate::trades::Trade;
use crate::types::{Price, Quantity, Side, Symbol, UserId};

#[derive(Debug, Deserialize)]
pub struct CreateOrderRequest {
    pub symbol: Symbol,
    pub side: Side,
    #[serde(rename = "type")]
    pub order_type: OrderType,
    pub quantity: Quantity,
    #[serde(default)]
    pub price: Price,
}

#[derive(Debug, Serialize)]
pub struct PlaceOrderResponse {
    pub order: Order,
    pub trades: Vec<Trade>,
}

#[derive(Debug, Serialize)]
pub struct CancelOrderResponse {
    pub order: Order,
}

#[derive(Debug, Serialize)]
pub struct OrderBookResponse {
    #[serde(flatten)]
    pub snapshot: OrderBookSnapshot,
}

#[derive(Debug, Serialize)]
pub struct TradesResponse {
    pub symbol: Symbol,
    pub trades: Vec<Trade>,
}

#[derive(Debug, Serialize)]
pub struct SymbolsResponse {
    pub symbols: Vec<Symbol>,
}

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
}

#[derive(Debug, Serialize)]
pub struct MyOrdersResponse {
    pub user_id: UserId,
    pub username: String,
    pub orders: Vec<Order>,
}

#[derive(Debug, Serialize)]
pub struct TickerListResponse {
    pub tickers: Vec<Ticker>,
}
