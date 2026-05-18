use criterion::{criterion_group, criterion_main, Criterion};

use cex::orderbook::OrderBook;
use cex::orders::{Order, OrderType};
use cex::types::Side;

fn benchmark_order_processing(c: &mut Criterion) {
    c.bench_function("process_10k_orders", |b| {
        b.iter(|| {
            let mut book = OrderBook::new();

            for i in 0..100_000 {
                let side = if i % 2 == 0 {
                    Side::Buy
                } else {
                    Side::Sell
                };

                let price = if side == Side::Buy {
                    50000 + (i % 100)
                } else {
                    50100 + (i % 100)
                };

                let order = Order::new(
                    i as u128,
                    side,
                    OrderType::Limit,
                    100,
                    price as u64,
                    i as u64,
                );

                book.process_order(order);
            }
        });
    });
}

fn benchmark_cancellation(c: &mut Criterion) {
    c.bench_function("cancel_10k_orders", |b| {
        b.iter(|| {
            let mut book = OrderBook::new();

            for i in 0..100_000 {
                let order = Order::new(
                    i as u128,
                    Side::Buy,
                    OrderType::Limit,
                    100,
                    50000 + (i % 50) as u64,
                    i as u64,
                );

                book.add_order(order);
            }

            for i in 0..10_000 {
                let _ = book.cancel_order(i as u128);
            }
        });
    });
}

criterion_group!(
    benches,
    benchmark_order_processing,
    benchmark_cancellation
);

criterion_main!(benches);