use serde::Serialize;

use crate::engine::{DepthLevel, Ticker};
use crate::orders::Order;
use crate::trades::Trade;
use crate::types::Symbol;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "channel", rename_all = "snake_case")]
pub enum MarketEvent {
    Trade {
        symbol: Symbol,
        trade: Trade,
    },
    OrderbookUpdate {
        symbol: Symbol,
        bids: Vec<DepthLevel>,
        asks: Vec<DepthLevel>,
        last_price: Option<u64>,
    },
    OrderUpdate {
        user_id: u64,
        order: Order,
    },
    TickerUpdate {
        ticker: Ticker,
    },
}

impl MarketEvent {
    pub fn symbol(&self) -> &str {
        match self {
            MarketEvent::Trade { symbol, .. } => symbol,
            MarketEvent::OrderbookUpdate { symbol, .. } => symbol,
            MarketEvent::OrderUpdate { order, .. } => &order.symbol,
            MarketEvent::TickerUpdate { ticker } => &ticker.symbol,
        }
    }
}
