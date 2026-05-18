use crate::types::{
    OrderId,
    Quantity,
    Timestamp,
    Price
};

#[derive(Debug, Clone, PartialEq)]
pub struct Trade {
    pub maker_order_id: OrderId,
    pub taker_order_id: OrderId,
    pub price: Price,
    pub quantity: Quantity,
    pub timestamp: Timestamp,
}

impl Trade {
    pub fn new(
        maker_order_id: OrderId,
        taker_order_id: OrderId,
        price: Price,
        quantity: Quantity,
        timestamp: Timestamp,
    ) -> Self {
        Self {
            maker_order_id,
            taker_order_id,
            price,
            quantity,
            timestamp,
        }
    }
}