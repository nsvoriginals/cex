use crate::orders::Order;
use crate::trades::Trade;
use crate::types::OrderId;

#[derive(Debug,Clone)]
pub enum Event{
    OrderPlaced(Order),
    TradeExecuted(Trade),
    OrderCancelled(OrderId)
}

impl Event{
    pub fn event_type(&self) -> &'static str{
        match self{
            Event::OrderPlaced(_)=> "Order Placed",
            Event::TradeExecuted(_)=> "Trade Executed",
            Event::OrderCancelled(_)=> " Order Cancelled"
        }
    }
}