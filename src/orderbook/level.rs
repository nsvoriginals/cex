use std::collections::VecDeque;

use crate::orders::Order;
use crate::trades::Trade;
use crate::types::{OrderId, Price, Quantity, Timestamp};

#[derive(Debug, Clone, PartialEq)]
pub struct PriceLevel {
    pub price: u64,
    pub total_quantity: u64,
    pub orders: VecDeque<Order>,
}

impl PriceLevel {
    pub fn new(price: u64) -> Self {
        Self {
            price,
            total_quantity: 0,
            orders: VecDeque::new(),
        }
    }

    pub fn add(&mut self, order: Order) {
        self.total_quantity += order.quantity;
        self.orders.push_back(order);
    }

    pub fn is_empty(&self) -> bool {
        self.orders.is_empty()
    }

    pub fn remove_order(&mut self, order_id: OrderId) -> Option<Order> {
        let position = self.orders.iter().position(|order| order.id == order_id);
        
        if let Some(index) = position {
            let removed_order = self.orders.remove(index).unwrap();
            Some(removed_order)
        } else {
            None
        }
    }

    pub fn match_order(&mut self, taker_order: &Order, mut quantity: Quantity) -> (Quantity, Vec<Trade>) {
        let mut filled = 0;
        let mut trades: Vec<Trade> = Vec::new();
        
        while quantity > 0 && !self.orders.is_empty() {
            let front_order = self.orders.front_mut().unwrap();
            let traded_quantity = quantity.min(front_order.remaining);

            front_order.remaining -= traded_quantity;
            quantity -= traded_quantity;
            filled += traded_quantity;
            self.total_quantity -= traded_quantity;
            
            let trade = Trade::new(
                front_order.id,
                taker_order.id,
                front_order.price,
                traded_quantity,
                taker_order.timestamp,
            );
            trades.push(trade);
            
            if front_order.remaining == 0 {
                self.orders.pop_front();
            }
        }
        
        (filled, trades)
    }
}