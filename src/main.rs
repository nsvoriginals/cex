mod orders;
mod types;
mod orderbook;
mod trades;
mod events;
use crate::orderbook::OrderBook;
use crate::orders::{Order, OrderType, OrderStatus};
use crate::types::Side;

pub fn main() {
    let mut book = OrderBook::new();
    
    println!("=== ADDING INITIAL ORDERS ===\n");
    
    // Add some initial orders to the book
    for i in 1..=5 {
        // Buy orders
        let buy_order = Order::new(
            i as u128,
            Side::Buy,
            OrderType::Limit,
            i as u64 * 10,              // 10, 20, 30, 40, 50
            50000 - (i as u64 * 100),   // 49900, 49800, 49700, 49600, 49500
            123456789 + i as u64,
        );
        book.add_order(buy_order);
        
        // Sell orders
        let sell_order = Order::new(
            (i + 10) as u128,
            Side::Sell,
            OrderType::Limit,
            i as u64 * 15,              // 15, 30, 45, 60, 75
            50000 + (i as u64 * 100),   // 50100, 50200, 50300, 50400, 50500
            123456790 + i as u64,
        );
        book.add_order(sell_order);
    }
    
    println!("Initial Order Book:");
    println!("Bids: {} levels", book.bids.len());
    println!("Asks: {} levels", book.asks.len());
    println!("Best Bid: {:?}", book.best_bid().map(|l| (l.price, l.total_quantity)));
    println!("Best Ask: {:?}", book.best_ask().map(|l| (l.price, l.total_quantity)));
    println!("Spread: {:?}\n", book.spread());
    
    // Test 1: Process a market buy order that will fill completely
    println!("=== TEST 1: Market Buy Order (Fills completely) ===");
    let market_buy = Order::new(
        100,
        Side::Buy,
        OrderType::Market,
        30,  // Buy 30 units
        0,   // Market order
        123456800,
    );
    println!("Incoming: {:?}", market_buy);
    book.process_order(market_buy);
    println!("After processing:");
    println!("Best Ask: {:?}\n", book.best_ask().map(|l| (l.price, l.total_quantity)));
    
    // Test 2: Process a limit sell order that partially fills
    println!("=== TEST 2: Limit Sell Order (Partial fill) ===");
    let limit_sell = Order::new(
        101,
        Side::Sell,
        OrderType::Limit,
        100,    // Sell 100 units
        50050,  // Limit price 50050
        123456801,
    );
    println!("Incoming: {:?}", limit_sell);
    book.process_order(limit_sell);
    println!("After processing:");
    println!("Best Ask: {:?}\n", book.best_ask().map(|l| (l.price, l.total_quantity)));
    
    // Test 3: Process a limit buy order that doesn't match any asks
    println!("=== TEST 3: Limit Buy Order (No match - adds to book) ===");
    let low_limit_buy = Order::new(
        102,
        Side::Buy,
        OrderType::Limit,
        25,     // Buy 25 units
        49000,  // Low limit price - won't match any asks at 50000+
        123456802,
    );
    println!("Incoming: {:?}", low_limit_buy);
    book.process_order(low_limit_buy);
    println!("After processing:");
    println!("Bids now: {} levels", book.bids.len());
    println!("New Best Bid: {:?}\n", book.best_bid().map(|l| (l.price, l.total_quantity)));
    
    // Test 4: Process a market sell order
    println!("=== TEST 4: Market Sell Order ===");
    let market_sell = Order::new(
        103,
        Side::Sell,
        OrderType::Market,
        45,  // Sell 45 units
        0,   // Market order
        123456803,
    );
    println!("Incoming: {:?}", market_sell);
    book.process_order(market_sell);
    println!("After processing:");
    println!("Best Bid: {:?}", book.best_bid().map(|l| (l.price, l.total_quantity)));
    println!("Best Ask: {:?}\n", book.best_ask().map(|l| (l.price, l.total_quantity)));
    
    // Final state
    println!("=== FINAL ORDER BOOK STATE ===");
    println!("\nAll Bid Levels (highest to lowest):");
    for (price, level) in book.bids.iter().rev() {
        println!("  Price: {}, Total Qty: {}, Orders: {}", 
                 price, level.total_quantity, level.orders.len());
    }
    
    println!("\nAll Ask Levels (lowest to highest):");
    for (price, level) in book.asks.iter() {
        println!("  Price: {}, Total Qty: {}, Orders: {}", 
                 price, level.total_quantity, level.orders.len());
    }
    
    println!("\nSpread: {:?}", book.spread());
}