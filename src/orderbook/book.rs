use std::collections::{BTreeMap, HashMap};

use super::level::PriceLevel;
use crate::events::{Event, EventBus};
use crate::orders::Order;
use crate::trades::Trade;
use crate::types::{OrderId, Price, Side};
use crate::types::OrderLocation;

#[derive(Debug)]
pub struct OrderBook {
    pub bids: BTreeMap<Price, PriceLevel>,
    pub asks: BTreeMap<Price, PriceLevel>,
    pub event_bus: EventBus,
    pub order_index: HashMap<OrderId, OrderLocation>,
}

impl OrderBook {
    pub fn new() -> Self {
        Self {
            bids: BTreeMap::new(),
            asks: BTreeMap::new(),
            event_bus: EventBus::new(),
            order_index: HashMap::new(),
        }
    }

    pub fn add_order(&mut self, order: Order) {
        let bookside = match order.side {
            Side::Buy => &mut self.bids,
            Side::Sell => &mut self.asks,
        };

        let level = bookside
            .entry(order.price)
            .or_insert_with(|| PriceLevel::new(order.price));

        self.order_index.insert(
            order.id,
            OrderLocation::new(order.side, order.price),
        );
        
        level.add(order);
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
        let location = self.order_index.get(&order_id)?;
        
        let bookside = match location.side {
            Side::Buy => &mut self.bids,
            Side::Sell => &mut self.asks,
        };
        
        let level = bookside.get_mut(&location.price)?;
        let removed_order = level.remove_order(order_id);
        
        if let Some(order) = removed_order {
            level.total_quantity -= order.remaining;
            
            if level.is_empty() {
                bookside.remove(&location.price);
            }
            
            self.order_index.remove(&order_id);
            self.event_bus.publish(Event::OrderCancelled(order.id));
            
            Some(order)
        } else {
            None
        }
    }

    pub fn match_order(&mut self, order: &mut Order) -> Vec<Trade> {
        let mut all_trades = Vec::new();
        let opposite_side = match order.side {
            Side::Buy => &mut self.asks,
            Side::Sell => &mut self.bids,
        };

        while order.remaining > 0 && !opposite_side.is_empty() {
            let best_price = match order.side {
                Side::Buy => *opposite_side.first_key_value().unwrap().0,
                Side::Sell => *opposite_side.last_key_value().unwrap().0,
            };

            let can_match = match order.side {
                Side::Buy => order.price >= best_price,
                Side::Sell => order.price <= best_price,
            };

            if !can_match {
                break;
            }

            let level = opposite_side.get_mut(&best_price).unwrap();
            let (filled, trades) = level.match_order(order, order.remaining);

            for trade in &trades {
                self.event_bus.publish(Event::TradeExecuted(trade.clone()));
            }

            order.remaining -= filled;
            all_trades.extend(trades);
            
            if level.is_empty() {
                opposite_side.remove(&best_price);
            }
        }

        order.status = if order.remaining == 0 {
            crate::orders::OrderStatus::Filled
        } else if order.remaining < order.quantity {
            crate::orders::OrderStatus::PartiallyFilled
        } else {
            crate::orders::OrderStatus::Open
        };

        all_trades
    }

    pub fn process_order(&mut self, mut order: Order) -> Vec<Trade> {
        self.event_bus.publish(Event::OrderPlaced(order.clone()));
        let trades = self.match_order(&mut order);

        if order.remaining > 0 {
            self.add_order(order);
        }

        trades
    }
}