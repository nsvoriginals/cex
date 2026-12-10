use std::collections::VecDeque;
use std::time::Duration;

use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use tokio::time::interval;
use tracing::debug;

use crate::api::state::AppState;
use crate::engine::NewOrderRequest;
use crate::events::MarketEvent;
use crate::orders::{OrderStatus, OrderType};
use crate::services;
use crate::types::{OrderId, Side, UserId};

const BOT_USER_ID: UserId = 0;
const MAX_LIVE_ORDERS_PER_SYMBOL: usize = 30;

pub fn spawn_simulator(state: AppState, symbols: Vec<String>) {
    tokio::spawn(async move { run_simulator(state, symbols).await });
}

async fn run_simulator(state: AppState, symbols: Vec<String>) {
    let mut rng = SmallRng::from_entropy();
    let mut tick = interval(Duration::from_millis(900));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    let mut live_orders: std::collections::HashMap<String, VecDeque<OrderId>> = symbols
        .iter()
        .map(|s| (s.clone(), VecDeque::new()))
        .collect();

    loop {
        tick.tick().await;
        if symbols.is_empty() {
            continue;
        }

        let symbol = symbols[rng.gen_range(0..symbols.len())].clone();

        let last_price = {
            let engine = state.engine.lock().await;
            engine.ticker(&symbol).map(|t| t.last)
        };
        let Some(last) = last_price else {
            continue;
        };
        let last_u64 = last.round() as u64;
        if last_u64 < 10 {
            continue;
        }

        if let Some(queue) = live_orders.get_mut(&symbol) {
            while queue.len() >= MAX_LIVE_ORDERS_PER_SYMBOL {
                if let Some(oldest) = queue.pop_front() {
                    let cancelled = {
                        let mut engine = state.engine.lock().await;
                        match engine.cancel_order(&symbol, oldest) {
                            Ok(order) => {
                                // Persist under the engine lock so this write
                                // cannot overwrite a newer fill snapshot.
                                if state.db.upsert_order(&order).await.is_ok() {
                                    Some(order)
                                } else {
                                    None
                                }
                            }
                            Err(_) => None,
                        }
                    };
                    if let Some(order) = cancelled {
                        let _ = state.events.send(MarketEvent::OrderUpdate {
                            user_id: order.user_id,
                            order,
                        });
                    }
                }
            }
        }

        let roll: u8 = rng.gen_range(0..100);
        let actions = if roll < 70 {
            place_passive_pair(&mut rng, &symbol, last_u64)
        } else if roll < 92 {
            place_aggressive(&mut rng, &symbol, last_u64)
        } else {
            place_market(&mut rng, &symbol, last_u64)
        };

        for req in actions {
            match services::execute_place(&state, req).await {
                Ok(out) => {
                    if let Some(queue) = live_orders.get_mut(&symbol)
                        && matches!(
                            out.order.status,
                            OrderStatus::Open | OrderStatus::PartiallyFilled
                        )
                    {
                        queue.push_back(out.order.id);
                    }
                }
                Err(e) => debug!(?e, "sim: place failed"),
            }
        }
    }
}

fn place_passive_pair(rng: &mut SmallRng, symbol: &str, last: u64) -> Vec<NewOrderRequest> {
    let spread_bps = rng.gen_range(5..40);
    let bid_offset = ((last as i128) * spread_bps as i128 / 10_000).max(1) as u64;
    let ask_offset = bid_offset;
    let bid_price = last.saturating_sub(bid_offset).max(1);
    let ask_price = last.saturating_add(ask_offset);
    let qty = sim_qty(rng, last);

    let mut out = Vec::with_capacity(2);
    out.push(req(symbol, Side::Buy, OrderType::Limit, qty, bid_price));
    if rng.gen_bool(0.85) {
        out.push(req(symbol, Side::Sell, OrderType::Limit, qty, ask_price));
    }
    out
}

fn place_aggressive(rng: &mut SmallRng, symbol: &str, last: u64) -> Vec<NewOrderRequest> {
    let cross_bps = rng.gen_range(2..15);
    let offset = ((last as i128) * cross_bps as i128 / 10_000).max(1) as u64;
    let qty = sim_qty(rng, last) / 2;
    if rng.gen_bool(0.5) {
        let price = last.saturating_add(offset);
        vec![req(symbol, Side::Buy, OrderType::Limit, qty.max(1), price)]
    } else {
        let price = last.saturating_sub(offset).max(1);
        vec![req(symbol, Side::Sell, OrderType::Limit, qty.max(1), price)]
    }
}

fn place_market(rng: &mut SmallRng, symbol: &str, last: u64) -> Vec<NewOrderRequest> {
    let qty = sim_qty(rng, last) / 4;
    let side = if rng.gen_bool(0.5) {
        Side::Buy
    } else {
        Side::Sell
    };
    vec![req(symbol, side, OrderType::Market, qty.max(1), 0)]
}

fn sim_qty(rng: &mut SmallRng, last: u64) -> u64 {
    let target_inr = rng.gen_range(50_000u64..1_500_000u64);
    let q = if last == 0 {
        target_inr
    } else {
        (target_inr / last.max(1)).max(1)
    };
    if q > 100_000 {
        rng.gen_range(1u64..50)
    } else {
        q
    }
}

fn req(
    symbol: &str,
    side: Side,
    order_type: OrderType,
    quantity: u64,
    price: u64,
) -> NewOrderRequest {
    NewOrderRequest {
        user_id: BOT_USER_ID,
        symbol: symbol.to_string(),
        side,
        order_type,
        quantity,
        price,
    }
}
