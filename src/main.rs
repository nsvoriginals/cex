
mod orders;
mod types;
mod orderbook;


use crate::orderbook::{OrderBook,PriceLevel};
use crate::orders::{Order,OrderType};
use crate::types::Side;


pub fn main() {
    let mut book = OrderBook::new();
    
    // Create fake data using a loop
    for i in 1..=10 {
        // Buy orders at descending prices
        let buy_order = Order::new(
            i,
            Side::Buy,
            OrderType::Limit,
            (i) as u64 * 10 ,                    // Quantity: 10, 20, 30, ...
            50000 - ((i) as u64 * 10),          // Price: 49990, 49980, 49970, ...
            123456789 + i as u64,
        );
        book.add_order(buy_order);
        
        // Sell orders at ascending prices
        let sell_order = Order::new(
            i + 10,
            Side::Sell,
            OrderType::Limit,
            (i) as u64 * 15,                    // Quantity: 15, 30, 45, ...
            50000 + ((i) as u64 * 10),          // Price: 50010, 50020, 50030, ...
            123456790 + i as u64,
        );
        book.add_order(sell_order);
    }
    
    // Display summary
    println!("Order Book created with:");
    println!("Bids: {} price levels", book.bids.len());
    println!("Asks: {} price levels", book.asks.len());
    println!("Best Bid: {:?}", book.best_bid());
    println!("Best Ask: {:?}", book.best_ask());
}