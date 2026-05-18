use crate::types::{
    Price,
    OrderId,
    Quantity,
    Timestamp,
    Side
};


use super::order_type::OrderType;
use super::status::OrderStatus;


#[derive(Debug,Clone,PartialEq)]
pub struct Order{
    pub id:OrderId,
    pub side:Side,
    pub order_type:OrderType,
    pub price:Price,
    pub status:OrderStatus,
    pub quantity:Quantity,
    pub timestamp:Timestamp,
    pub remaining:Quantity,
}

impl Order{
   pub fn new(id:OrderId,side:Side,order_type:OrderType,quantity:Quantity,price:Price,timestamp:Timestamp)->Self{
    Self{
        id,
        side,
        order_type,
        quantity,
        price,
        remaining:quantity,
        timestamp,
        status:OrderStatus::Open

    }
   }
}