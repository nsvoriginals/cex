use std::collections::VecDeque;

use crate::orders::Order;
use crate::types::{Price,Quantity};
#[derive(Debug,Clone,PartialEq)]
pub struct PriceLevel{
   pub price:u64,
   pub total_quantity:u64,
    pub orders:VecDeque<Order>
}


impl PriceLevel {
   pub fn new(price:u64)->Self{
        Self{
            price,
            total_quantity:0,
            orders:VecDeque::new()
        }
    }
    pub fn add(&mut self,order:Order){
        
        self.total_quantity+=order.quantity;
        self.orders.push_back(order);
    }

    pub fn match_order(&mut self,mut quantity:Quantity)->(Quantity,Vec<Order>){
        let mut filled=0;
        let mut matched_orders=Vec::new();
        while quantity>0 && !self.orders.is_empty(){
            let front_order=self.orders.front_mut().unwrap();
            let traded_quantity=quantity.min(front_order.remaining);
            front_order.remaining-=traded_quantity;
            quantity-=traded_quantity;
            filled+=traded_quantity;
            self.total_quantity-=traded_quantity;
            matched_orders.push(front_order.clone());
            if(front_order.remaining==0){
                self.orders.pop_front();
            }
        }
        (filled,matched_orders)
    }
}