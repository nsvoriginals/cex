use std::collections::{BTreeMap, HashMap};

use super::level::PriceLevel;
use crate::events::{Event, EventBus};
use crate::orders::{Order, OrderStatus, OrderType};
use crate::trades::Trade;
use crate::types::{OrderId, Price, Side, Symbol};

#[derive(Debug)]
pub struct OrderBook {
    pub symbol: Symbol,
    pub bids: BTreeMap<Price, PriceLevel>,
    pub asks: BTreeMap<Price, PriceLevel>,
    pub event_bus: EventBus,
    pub order_index: HashMap<OrderId, (Side, Price)>,
    pub last_price: Option<Price>,
}

impl OrderBook {
    pub fn new(symbol: Symbol) -> Self {
        Self {
            symbol,
            bids: BTreeMap::new(),
            asks: BTreeMap::new(),
            event_bus: EventBus::new(),
            order_index: HashMap::new(),
            last_price: None,
        }
    }

    fn add_resting(&mut self, order: Order) {
        let side = order.side;
        let price = order.price;
        let bookside = match side {
            Side::Buy => &mut self.bids,
            Side::Sell => &mut self.asks,
        };

        let level = bookside
            .entry(price)
            .or_insert_with(|| PriceLevel::new(price));

        self.order_index.insert(order.id, (side, price));
        level.add(order);
    }

    pub fn add_order(&mut self, order: Order) {
        self.add_resting(order);
    }

    pub fn best_bid(&self) -> Option<&PriceLevel> {
        self.bids.last_key_value().map(|(_, level)| level)
    }

    pub fn best_ask(&self) -> Option<&PriceLevel> {
        self.asks.first_key_value().map(|(_, level)| level)
    }

    pub fn spread(&self) -> Option<Price> {
        let best_bid = self.best_bid()?;
        let best_ask = self.best_ask()?;
        Some(best_ask.price - best_bid.price)
    }

    pub fn cancel_order(&mut self, order_id: OrderId) -> Option<Order> {
        let (side, price) = self.order_index.remove(&order_id)?;

        let bookside = match side {
            Side::Buy => &mut self.bids,
            Side::Sell => &mut self.asks,
        };

        let level = bookside.get_mut(&price)?;
        let mut removed = level.remove_order(order_id)?;
        level.total_quantity -= removed.remaining;
        if level.is_empty() {
            bookside.remove(&price);
        }

        removed.status = OrderStatus::Cancelled;
        self.event_bus.publish(Event::OrderCancelled(removed.id));
        Some(removed)
    }

    fn can_match(taker_side: Side, taker_price: Price, best_price: Price, order_type: OrderType) -> bool {
        if matches!(order_type, OrderType::Market) {
            return true;
        }
        match taker_side {
            Side::Buy => taker_price >= best_price,
            Side::Sell => taker_price <= best_price,
        }
    }

    fn available_liquidity(&self, order: &Order) -> u64 {
        match order.side {
            Side::Buy => self
                .asks
                .iter()
                .take_while(|(p, _)| matches!(order.order_type, OrderType::Market) || **p <= order.price)
                .map(|(_, lvl)| lvl.total_quantity)
                .sum(),
            Side::Sell => self
                .bids
                .iter()
                .rev()
                .take_while(|(p, _)| matches!(order.order_type, OrderType::Market) || **p >= order.price)
                .map(|(_, lvl)| lvl.total_quantity)
                .sum(),
        }
    }

    fn would_cross(&self, order: &Order) -> bool {
        match order.side {
            Side::Buy => self.best_ask().map(|l| order.price >= l.price).unwrap_or(false),
            Side::Sell => self.best_bid().map(|l| order.price <= l.price).unwrap_or(false),
        }
    }

    fn match_order(
        &mut self,
        order: &mut Order,
        next_trade_id: &mut u128,
    ) -> (Vec<Trade>, Vec<Order>) {
        let mut all_trades = Vec::new();
        let mut all_makers = Vec::new();
        let symbol = self.symbol.clone();
        let opposite = match order.side {
            Side::Buy => &mut self.asks,
            Side::Sell => &mut self.bids,
        };

        while order.remaining > 0 && !opposite.is_empty() {
            let best_price = match order.side {
                Side::Buy => *opposite.first_key_value().unwrap().0,
                Side::Sell => *opposite.last_key_value().unwrap().0,
            };

            if !Self::can_match(order.side, order.price, best_price, order.order_type) {
                break;
            }

            let level = opposite.get_mut(&best_price).unwrap();
            let (filled, trades, touched) =
                level.match_order(&symbol, order, order.remaining, next_trade_id);

            for trade in &trades {
                self.event_bus.publish(Event::TradeExecuted(trade.clone()));
            }
            for maker in &touched {
                if matches!(maker.status, OrderStatus::Filled) {
                    self.order_index.remove(&maker.id);
                }
            }

            order.remaining -= filled;
            if !trades.is_empty() {
                self.last_price = Some(best_price);
            }
            all_trades.extend(trades);
            all_makers.extend(touched);

            if level.is_empty() {
                opposite.remove(&best_price);
            }
        }

        order.status = if order.remaining == 0 {
            OrderStatus::Filled
        } else if order.remaining < order.quantity {
            OrderStatus::PartiallyFilled
        } else {
            OrderStatus::Open
        };

        (all_trades, all_makers)
    }

    pub fn process_order(
        &mut self,
        mut order: Order,
        next_trade_id: &mut u128,
    ) -> (Order, Vec<Trade>, Vec<Order>) {
        self.event_bus.publish(Event::OrderPlaced(order.clone()));

        if matches!(order.order_type, OrderType::PostOnly) && self.would_cross(&order) {
            order.status = OrderStatus::Rejected;
            return (order, Vec::new(), Vec::new());
        }

        if matches!(order.order_type, OrderType::Fok)
            && self.available_liquidity(&order) < order.quantity
        {
            order.status = OrderStatus::Rejected;
            return (order, Vec::new(), Vec::new());
        }

        let (trades, makers) = self.match_order(&mut order, next_trade_id);

        match order.order_type {
            OrderType::Market | OrderType::Ioc | OrderType::Fok | OrderType::PostOnly => {
                if order.remaining > 0 && !matches!(order.status, OrderStatus::Filled) {
                    order.status = OrderStatus::Cancelled;
                }
            }
            OrderType::Limit => {
                if order.remaining > 0 {
                    self.add_resting(order.clone());
                }
            }
        }

        (order, trades, makers)
    }
}
