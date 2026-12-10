use cex::{MatchingEngine, NewOrderRequest, OrderStatus, OrderType, Side};

const SYMBOL: &str = "BTC-INR";

fn req(
    user_id: u64,
    side: Side,
    order_type: OrderType,
    quantity: u64,
    price: u64,
) -> NewOrderRequest {
    NewOrderRequest {
        user_id,
        symbol: SYMBOL.to_string(),
        side,
        order_type,
        quantity,
        price,
    }
}

fn engine() -> MatchingEngine {
    MatchingEngine::new([SYMBOL])
}

#[test]
fn limit_orders_rest_on_the_book() {
    let mut engine = engine();
    let outcome = engine
        .place_order(req(1, Side::Buy, OrderType::Limit, 10, 100))
        .unwrap();

    assert_eq!(outcome.order.status, OrderStatus::Open);
    assert!(outcome.trades.is_empty());

    let snapshot = engine.snapshot(SYMBOL, 10).unwrap();
    assert_eq!(snapshot.bids.len(), 1);
    assert_eq!(snapshot.bids[0].price, 100);
    assert_eq!(snapshot.bids[0].quantity, 10);
    assert!(snapshot.asks.is_empty());
    assert_eq!(snapshot.last_price, None);
}

#[test]
fn crossing_limit_uses_price_then_time_priority() {
    let mut engine = engine();

    let first = engine
        .place_order(req(1, Side::Sell, OrderType::Limit, 5, 100))
        .unwrap();
    let second = engine
        .place_order(req(2, Side::Sell, OrderType::Limit, 5, 100))
        .unwrap();
    let cheaper = engine
        .place_order(req(3, Side::Sell, OrderType::Limit, 5, 99))
        .unwrap();

    let taker = engine
        .place_order(req(4, Side::Buy, OrderType::Limit, 15, 100))
        .unwrap();

    assert_eq!(taker.order.status, OrderStatus::Filled);
    assert_eq!(taker.order.remaining, 0);
    assert_eq!(taker.trades.len(), 3);

    assert_eq!(taker.trades[0].maker_order_id, cheaper.order.id);
    assert_eq!(taker.trades[0].price, 99);
    assert_eq!(taker.trades[1].maker_order_id, first.order.id);
    assert_eq!(taker.trades[2].maker_order_id, second.order.id);

    let snapshot = engine.snapshot(SYMBOL, 10).unwrap();
    assert!(snapshot.asks.is_empty());
    assert_eq!(snapshot.last_price, Some(100));

    let total: u64 = taker.trades.iter().map(|t| t.quantity).sum();
    assert_eq!(total, 15);
}

#[test]
fn partial_fill_rests_and_later_fills() {
    let mut engine = engine();

    let maker = engine
        .place_order(req(1, Side::Sell, OrderType::Limit, 5, 100))
        .unwrap();
    let taker = engine
        .place_order(req(2, Side::Buy, OrderType::Limit, 8, 100))
        .unwrap();

    assert_eq!(taker.order.status, OrderStatus::PartiallyFilled);
    assert_eq!(taker.order.remaining, 3);

    let snapshot = engine.snapshot(SYMBOL, 10).unwrap();
    assert_eq!(snapshot.bids[0].quantity, 3);
    assert!(snapshot.asks.is_empty());

    let closer = engine
        .place_order(req(3, Side::Sell, OrderType::Limit, 3, 100))
        .unwrap();

    assert_eq!(closer.order.status, OrderStatus::Filled);
    assert_eq!(closer.trades.len(), 1);
    assert_eq!(closer.trades[0].maker_order_id, taker.order.id);
    assert_ne!(closer.trades[0].maker_order_id, maker.order.id);

    let snapshot = engine.snapshot(SYMBOL, 10).unwrap();
    assert!(snapshot.bids.is_empty());
    assert!(snapshot.asks.is_empty());
}

#[test]
fn cancel_removes_order_from_book() {
    let mut engine = engine();
    let placed = engine
        .place_order(req(1, Side::Buy, OrderType::Limit, 10, 100))
        .unwrap();

    let cancelled = engine.cancel_order(SYMBOL, placed.order.id).unwrap();
    assert_eq!(cancelled.status, OrderStatus::Cancelled);

    let snapshot = engine.snapshot(SYMBOL, 10).unwrap();
    assert!(snapshot.bids.is_empty());

    assert!(engine.cancel_order(SYMBOL, placed.order.id).is_err());
}

#[test]
fn post_only_rests_and_rejects_crossing_orders() {
    let mut engine = engine();

    engine
        .place_order(req(1, Side::Sell, OrderType::Limit, 5, 100))
        .unwrap();

    let crossing = engine.place_order(req(2, Side::Buy, OrderType::PostOnly, 5, 100));
    assert!(crossing.is_err());

    let resting = engine
        .place_order(req(3, Side::Buy, OrderType::PostOnly, 4, 99))
        .unwrap();
    assert_eq!(resting.order.status, OrderStatus::Open);

    let snapshot = engine.snapshot(SYMBOL, 10).unwrap();
    assert_eq!(snapshot.bids.len(), 1);
    assert_eq!(snapshot.bids[0].price, 99);
    assert_eq!(snapshot.bids[0].quantity, 4);
}

#[test]
fn fok_rejects_unless_fully_fillable() {
    let mut engine = engine();

    engine
        .place_order(req(1, Side::Sell, OrderType::Limit, 5, 100))
        .unwrap();

    let rejected = engine.place_order(req(2, Side::Buy, OrderType::Fok, 10, 100));
    assert!(rejected.is_err());

    let snapshot = engine.snapshot(SYMBOL, 10).unwrap();
    assert_eq!(snapshot.asks[0].quantity, 5);

    let filled = engine
        .place_order(req(3, Side::Buy, OrderType::Fok, 4, 100))
        .unwrap();
    assert_eq!(filled.order.status, OrderStatus::Filled);
    assert_eq!(filled.trades.len(), 1);
}

#[test]
fn ioc_cancels_the_unfilled_remainder() {
    let mut engine = engine();

    engine
        .place_order(req(1, Side::Sell, OrderType::Limit, 5, 100))
        .unwrap();

    let outcome = engine
        .place_order(req(2, Side::Buy, OrderType::Ioc, 10, 100))
        .unwrap();

    assert_eq!(outcome.order.status, OrderStatus::Cancelled);
    assert_eq!(outcome.order.remaining, 5);
    assert_eq!(outcome.trades.len(), 1);
    assert_eq!(outcome.trades[0].quantity, 5);

    let snapshot = engine.snapshot(SYMBOL, 10).unwrap();
    assert!(snapshot.bids.is_empty());
    assert!(snapshot.asks.is_empty());
    assert_eq!(snapshot.last_price, Some(100));
}

#[test]
fn market_order_sweeps_multiple_levels() {
    let mut engine = engine();

    engine
        .place_order(req(1, Side::Sell, OrderType::Limit, 3, 100))
        .unwrap();
    engine
        .place_order(req(2, Side::Sell, OrderType::Limit, 4, 101))
        .unwrap();

    let outcome = engine
        .place_order(req(3, Side::Buy, OrderType::Market, 5, 0))
        .unwrap();

    assert_eq!(outcome.order.status, OrderStatus::Filled);
    assert_eq!(outcome.trades.len(), 2);
    assert_eq!(outcome.trades[0].price, 100);
    assert_eq!(outcome.trades[0].quantity, 3);
    assert_eq!(outcome.trades[1].price, 101);
    assert_eq!(outcome.trades[1].quantity, 2);

    let snapshot = engine.snapshot(SYMBOL, 10).unwrap();
    assert_eq!(snapshot.asks.len(), 1);
    assert_eq!(snapshot.asks[0].price, 101);
    assert_eq!(snapshot.asks[0].quantity, 2);
    assert_eq!(snapshot.last_price, Some(101));
}

#[test]
fn market_order_without_liquidity_is_cancelled() {
    let mut engine = engine();

    let outcome = engine
        .place_order(req(1, Side::Buy, OrderType::Market, 5, 0))
        .unwrap();

    assert_eq!(outcome.order.status, OrderStatus::Cancelled);
    assert_eq!(outcome.order.remaining, 5);
    assert!(outcome.trades.is_empty());
}

#[test]
fn invalid_orders_are_rejected() {
    let mut engine = engine();

    assert!(
        engine
            .place_order(req(1, Side::Buy, OrderType::Limit, 0, 100))
            .is_err()
    );
    assert!(
        engine
            .place_order(req(1, Side::Buy, OrderType::Limit, 10, 0))
            .is_err()
    );
    assert!(
        engine
            .place_order(NewOrderRequest {
                user_id: 1,
                symbol: "NOPE".to_string(),
                side: Side::Buy,
                order_type: OrderType::Limit,
                quantity: 1,
                price: 1,
            })
            .is_err()
    );
}

#[test]
fn symbols_keep_configuration_order() {
    let engine = MatchingEngine::new(["SOL-INR", "BTC-INR", "ETH-INR"]);
    assert_eq!(
        engine.symbols(),
        vec![
            "SOL-INR".to_string(),
            "BTC-INR".to_string(),
            "ETH-INR".to_string()
        ]
    );
}

#[test]
fn cancelling_a_partially_filled_maker_clears_the_level() {
    let mut engine = engine();

    let maker = engine
        .place_order(req(1, Side::Sell, OrderType::Limit, 10, 100))
        .unwrap();
    engine
        .place_order(req(2, Side::Buy, OrderType::Limit, 4, 100))
        .unwrap();

    let snapshot = engine.snapshot(SYMBOL, 10).unwrap();
    assert_eq!(snapshot.asks[0].quantity, 6);

    let cancelled = engine.cancel_order(SYMBOL, maker.order.id).unwrap();
    assert_eq!(cancelled.status, OrderStatus::Cancelled);
    assert_eq!(cancelled.remaining, 6);

    let snapshot = engine.snapshot(SYMBOL, 10).unwrap();
    assert!(snapshot.asks.is_empty());
}

#[test]
fn market_sell_sweeps_bids_in_descending_price_order() {
    let mut engine = engine();

    engine
        .place_order(req(1, Side::Buy, OrderType::Limit, 2, 100))
        .unwrap();
    engine
        .place_order(req(2, Side::Buy, OrderType::Limit, 3, 99))
        .unwrap();

    let outcome = engine
        .place_order(req(3, Side::Sell, OrderType::Market, 4, 0))
        .unwrap();

    assert_eq!(outcome.order.status, OrderStatus::Filled);
    assert_eq!(outcome.trades.len(), 2);
    assert_eq!(outcome.trades[0].price, 100);
    assert_eq!(outcome.trades[0].quantity, 2);
    assert_eq!(outcome.trades[1].price, 99);
    assert_eq!(outcome.trades[1].quantity, 2);

    let snapshot = engine.snapshot(SYMBOL, 10).unwrap();
    assert_eq!(snapshot.bids.len(), 1);
    assert_eq!(snapshot.bids[0].price, 99);
    assert_eq!(snapshot.bids[0].quantity, 1);
    assert_eq!(snapshot.last_price, Some(99));
}

#[test]
fn fok_without_enough_liquidity_leaves_book_untouched() {
    let mut engine = engine();

    engine
        .place_order(req(1, Side::Buy, OrderType::Limit, 3, 99))
        .unwrap();

    let rejected = engine.place_order(req(2, Side::Sell, OrderType::Fok, 5, 99));
    assert!(rejected.is_err());

    let snapshot = engine.snapshot(SYMBOL, 10).unwrap();
    assert_eq!(snapshot.bids[0].quantity, 3);
    assert!(snapshot.asks.is_empty());
}
