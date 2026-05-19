use criterion::{criterion_group, criterion_main, Criterion};

use cex::engine::{MatchingEngine, NewOrderRequest};
use cex::orderbook::OrderBook;
use cex::orders::{Order, OrderType};
use cex::types::Side;

fn benchmark_order_processing(c: &mut Criterion) {
    c.bench_function("process_100k_orders", |b| {
        b.iter(|| {
            let mut engine = MatchingEngine::new(["BENCH"]);

            for i in 0..100_000u64 {
                let side = if i % 2 == 0 { Side::Buy } else { Side::Sell };
                let price = if side == Side::Buy {
                    50000 + (i % 100)
                } else {
                    50100 + (i % 100)
                };

                let _ = engine.place_order(NewOrderRequest {
                    user_id: 1,
                    symbol: "BENCH".to_string(),
                    side,
                    order_type: OrderType::Limit,
                    quantity: 100,
                    price,
                });
            }
        });
    });
}

fn benchmark_cancellation(c: &mut Criterion) {
    c.bench_function("cancel_100k_orders", |b| {
        b.iter(|| {
            let mut book = OrderBook::new("BENCH".to_string());

            for i in 0..100_000u128 {
                let order = Order::new(
                    i,
                    1,
                    "BENCH".to_string(),
                    Side::Buy,
                    OrderType::Limit,
                    100,
                    50000 + (i as u64 % 50),
                    i as u64,
                );
                book.add_order(order);
            }

            for i in 0..100_000u128 {
                let _ = book.cancel_order(i);
            }
        });
    });
}

criterion_group!(benches, benchmark_order_processing, benchmark_cancellation);
criterion_main!(benches);
