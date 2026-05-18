use std::collections::BTreeMap;


use crate::orders::Order;
use crate::types::{Side,Price};

use super::level::PriceLevel;


#[derive(Debug)]
pub struct OrderBook{
    pub bids:BTreeMap<Price,PriceLevel>,
    pub asks:BTreeMap<Price,PriceLevel>
}

impl OrderBook{
    pub fn new()->Self{
        Self{
            bids:BTreeMap::new(),
            asks:BTreeMap::new(),
        }
    }

    pub fn add_order(&mut self,order:Order){
         let bookside=match order.side{
            Side::Buy => &mut self.bids,
            Side::Sell => &mut self.asks,
         };

         let level = bookside.entry(order.price).or_insert_with(||PriceLevel::new(order.price));

         level.add(order);
         

    }
    pub fn best_bid(&self)->Option<&PriceLevel>{
        self.bids.last_key_value().map(|(_,level)|level)
    }


     pub fn best_ask(&self)->Option<&PriceLevel>{
        self.asks.first_key_value().map(|(_,level)|level)
    }

    pub fn spread(&self)->Option<Price>{
        let best_bid=self.best_bid()?;
        let best_ask=self.best_ask()?;
        Some(best_ask.price-best_bid.price)
    }
}