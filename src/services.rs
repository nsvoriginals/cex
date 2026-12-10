use crate::api::state::AppState;
use crate::engine::{NewOrderRequest, PlaceOrderOutcome};
use crate::error::ExchangeResult;
use crate::events::MarketEvent;

pub async fn execute_place(
    state: &AppState,
    req: NewOrderRequest,
) -> ExchangeResult<PlaceOrderOutcome> {
    let symbol = req.symbol.clone();
    // Keep the engine lock while persisting the outcome. Otherwise two
    // concurrent takers can update the same maker, and the slower database
    // write could land last with a stale `remaining`/`status`.
    let outcome: PlaceOrderOutcome = {
        let mut engine = state.engine.lock().await;
        let outcome = engine.place_order(req)?;

        state.db.upsert_order(&outcome.order).await?;
        for maker in &outcome.touched_makers {
            state.db.upsert_order(maker).await?;
        }
        for trade in &outcome.trades {
            state.db.insert_trade(trade).await?;
        }

        outcome
    };

    publish_market_updates(state, &symbol, &outcome).await;

    Ok(outcome)
}

pub async fn publish_market_updates(state: &AppState, symbol: &str, outcome: &PlaceOrderOutcome) {
    for trade in &outcome.trades {
        let _ = state.events.send(MarketEvent::Trade {
            symbol: symbol.to_string(),
            trade: trade.clone(),
        });
    }
    let _ = state.events.send(MarketEvent::OrderUpdate {
        user_id: outcome.order.user_id,
        order: outcome.order.clone(),
    });
    for maker in &outcome.touched_makers {
        let _ = state.events.send(MarketEvent::OrderUpdate {
            user_id: maker.user_id,
            order: maker.clone(),
        });
    }
    publish_orderbook_update(state, symbol).await;
}

pub async fn publish_orderbook_update(state: &AppState, symbol: &str) {
    let snap = {
        let engine = state.engine.lock().await;
        engine.snapshot(symbol, 20).ok()
    };
    if let Some(snap) = snap {
        let _ = state.events.send(MarketEvent::OrderbookUpdate {
            symbol: snap.symbol,
            bids: snap.bids,
            asks: snap.asks,
            last_price: snap.last_price,
        });
    }
}
