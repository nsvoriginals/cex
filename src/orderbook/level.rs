use std::collections::VecDeque;

use crate::orders::{Order, OrderStatus};
use crate::trades::Trade;
use crate::types::{OrderId, Price, Quantity, Symbol};

#[derive(Debug, Clone, PartialEq)]
pub struct PriceLevel {
    pub price: Price,
    pub total_quantity: Quantity,
    pub orders: VecDeque<Order>,
}

impl PriceLevel {
    pub fn new(price: Price) -> Self {
        Self {
            price,
            total_quantity: 0,
            orders: VecDeque::new(),
        }
    }

    pub fn add(&mut self, order: Order) {
        self.total_quantity += order.remaining;
        self.orders.push_back(order);
    }

    pub fn is_empty(&self) -> bool {
        self.orders.is_empty()
    }

    pub fn remove_order(&mut self, order_id: OrderId) -> Option<Order> {
        let position = self.orders.iter().position(|order| order.id == order_id)?;
        self.orders.remove(position)
    }

    pub fn match_order(
        &mut self,
        symbol: &Symbol,
        taker_order: &Order,
        mut quantity: Quantity,
        next_trade_id: &mut u128,
    ) -> (Quantity, Vec<Trade>, Vec<Order>) {
        let mut filled: Quantity = 0;
        let mut trades: Vec<Trade> = Vec::new();
        let mut touched_makers: Vec<Order> = Vec::new();

        while quantity > 0 && !self.orders.is_empty() {
            let front_order = self.orders.front_mut().unwrap();
            let traded_quantity = quantity.min(front_order.remaining);

            front_order.remaining -= traded_quantity;
            quantity -= traded_quantity;
            filled += traded_quantity;
            self.total_quantity -= traded_quantity;

            let trade = Trade::new(
                *next_trade_id,
                symbol.clone(),
                front_order.id,
                taker_order.id,
                taker_order.side,
                self.price,
                traded_quantity,
                taker_order.timestamp,
            );
            *next_trade_id += 1;
            trades.push(trade);

            if front_order.remaining == 0 {
                front_order.status = OrderStatus::Filled;
                touched_makers.push(front_order.clone());
                self.orders.pop_front();
            } else {
                front_order.status = OrderStatus::PartiallyFilled;
                touched_makers.push(front_order.clone());
            }
        }

        (filled, trades, touched_makers)
    }
}
