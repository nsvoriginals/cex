use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{ExchangeError, ExchangeResult};
use crate::orderbook::OrderBook;
use crate::orders::{Order, OrderStatus, OrderType};
use crate::trades::Trade;
use crate::types::{OrderId, Price, Quantity, Side, Symbol, UserId};

#[derive(Debug, Clone)]
pub struct NewOrderRequest {
    pub user_id: UserId,
    pub symbol: Symbol,
    pub side: Side,
    pub order_type: OrderType,
    pub quantity: Quantity,
    pub price: Price,
}

#[derive(Debug, Clone)]
pub struct PlaceOrderOutcome {
    pub order: Order,
    pub trades: Vec<Trade>,
    pub touched_makers: Vec<Order>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DepthLevel {
    pub price: Price,
    pub quantity: Quantity,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct OrderBookSnapshot {
    pub symbol: Symbol,
    pub bids: Vec<DepthLevel>,
    pub asks: Vec<DepthLevel>,
    pub last_price: Option<Price>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Ticker {
    pub symbol: Symbol,
    pub last: f64,
    pub change_24h_pct: f64,
    pub high_24h: f64,
    pub low_24h: f64,
    pub volume_24h: f64,
    pub updated_at: u64,
}

#[derive(Debug)]
pub struct MatchingEngine {
    books: HashMap<Symbol, OrderBook>,
    next_order_id: u128,
    next_trade_id: u128,
    trade_log: Vec<Trade>,
    tickers: HashMap<Symbol, Ticker>,
}

impl MatchingEngine {
    pub fn new<I, S>(symbols: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<Symbol>,
    {
        let mut books = HashMap::new();
        for sym in symbols {
            let s: Symbol = sym.into();
            books.insert(s.clone(), OrderBook::new(s));
        }
        Self {
            books,
            next_order_id: 1,
            next_trade_id: 1,
            trade_log: Vec::new(),
            tickers: HashMap::new(),
        }
    }

    pub fn upsert_ticker(&mut self, ticker: Ticker) {
        if let Some(book) = self.books.get_mut(&ticker.symbol) {
            let scaled = ticker.last.round() as u64;
            if scaled > 0 {
                book.last_price = Some(scaled);
            }
        }
        self.tickers.insert(ticker.symbol.clone(), ticker);
    }

    pub fn ticker(&self, symbol: &str) -> Option<&Ticker> {
        self.tickers.get(symbol)
    }

    pub fn ticker_snapshot(&self) -> Vec<Ticker> {
        self.tickers.values().cloned().collect()
    }

    pub fn symbols(&self) -> Vec<Symbol> {
        self.books.keys().cloned().collect()
    }

    pub fn seed_resting_order(&mut self, order: Order) -> ExchangeResult<()> {
        let book = self
            .books
            .get_mut(&order.symbol)
            .ok_or_else(|| ExchangeError::UnknownSymbol(order.symbol.clone()))?;
        book.add_order(order);
        Ok(())
    }

    pub fn set_last_price(&mut self, symbol: &str, price: Price) -> ExchangeResult<()> {
        let book = self
            .books
            .get_mut(symbol)
            .ok_or_else(|| ExchangeError::UnknownSymbol(symbol.to_string()))?;
        book.last_price = Some(price);
        Ok(())
    }

    pub fn set_id_floor(&mut self, next_order_id: u128, next_trade_id: u128) {
        if next_order_id > self.next_order_id {
            self.next_order_id = next_order_id;
        }
        if next_trade_id > self.next_trade_id {
            self.next_trade_id = next_trade_id;
        }
    }

    fn now_ts() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    fn validate(req: &NewOrderRequest) -> ExchangeResult<()> {
        if req.quantity == 0 {
            return Err(ExchangeError::InvalidOrder("quantity must be > 0".into()));
        }
        if matches!(req.order_type, OrderType::Limit | OrderType::PostOnly) && req.price == 0 {
            return Err(ExchangeError::InvalidOrder(
                "limit price must be > 0".into(),
            ));
        }
        Ok(())
    }

    pub fn place_order(&mut self, req: NewOrderRequest) -> ExchangeResult<PlaceOrderOutcome> {
        Self::validate(&req)?;

        let book = self
            .books
            .get_mut(&req.symbol)
            .ok_or_else(|| ExchangeError::UnknownSymbol(req.symbol.clone()))?;

        let order_id = self.next_order_id;
        self.next_order_id += 1;

        let order = Order::new(
            order_id,
            req.user_id,
            req.symbol.clone(),
            req.side,
            req.order_type,
            req.quantity,
            req.price,
            Self::now_ts(),
        );

        let (final_order, trades, touched_makers) =
            book.process_order(order, &mut self.next_trade_id);

        if matches!(final_order.status, OrderStatus::Rejected) {
            return Err(ExchangeError::OrderRejected(
                "post-only would cross or FOK could not fully fill".into(),
            ));
        }

        self.trade_log.extend(trades.iter().cloned());

        Ok(PlaceOrderOutcome {
            order: final_order,
            trades,
            touched_makers,
        })
    }

    pub fn cancel_order(&mut self, symbol: &str, order_id: OrderId) -> ExchangeResult<Order> {
        let book = self
            .books
            .get_mut(symbol)
            .ok_or_else(|| ExchangeError::UnknownSymbol(symbol.to_string()))?;
        book.cancel_order(order_id)
            .ok_or(ExchangeError::OrderNotFound(order_id))
    }

    pub fn snapshot(&self, symbol: &str, depth: usize) -> ExchangeResult<OrderBookSnapshot> {
        let book = self
            .books
            .get(symbol)
            .ok_or_else(|| ExchangeError::UnknownSymbol(symbol.to_string()))?;

        let bids: Vec<DepthLevel> = book
            .bids
            .iter()
            .rev()
            .take(depth)
            .map(|(p, lvl)| DepthLevel {
                price: *p,
                quantity: lvl.total_quantity,
            })
            .collect();

        let asks: Vec<DepthLevel> = book
            .asks
            .iter()
            .take(depth)
            .map(|(p, lvl)| DepthLevel {
                price: *p,
                quantity: lvl.total_quantity,
            })
            .collect();

        Ok(OrderBookSnapshot {
            symbol: symbol.to_string(),
            bids,
            asks,
            last_price: book.last_price,
        })
    }

    pub fn recent_trades(&self, symbol: &str, limit: usize) -> ExchangeResult<Vec<Trade>> {
        if !self.books.contains_key(symbol) {
            return Err(ExchangeError::UnknownSymbol(symbol.to_string()));
        }
        Ok(self
            .trade_log
            .iter()
            .rev()
            .filter(|t| t.symbol == symbol)
            .take(limit)
            .cloned()
            .collect())
    }
}
