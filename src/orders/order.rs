use serde::{Deserialize, Serialize};

use crate::types::{OrderId, Price, Quantity, Side, Symbol, Timestamp, UserId};

use super::order_type::OrderType;
use super::status::OrderStatus;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Order {
    pub id: OrderId,
    pub user_id: UserId,
    pub symbol: Symbol,
    pub side: Side,
    pub order_type: OrderType,
    pub price: Price,
    pub quantity: Quantity,
    pub remaining: Quantity,
    pub status: OrderStatus,
    pub timestamp: Timestamp,
}

impl Order {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: OrderId,
        user_id: UserId,
        symbol: Symbol,
        side: Side,
        order_type: OrderType,
        quantity: Quantity,
        price: Price,
        timestamp: Timestamp,
    ) -> Self {
        Self {
            id,
            user_id,
            symbol,
            side,
            order_type,
            price,
            quantity,
            remaining: quantity,
            status: OrderStatus::Open,
            timestamp,
        }
    }
}
