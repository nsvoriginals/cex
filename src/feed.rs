use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use tokio::time::{interval, sleep};
use tracing::{debug, warn};

use crate::api::state::AppState;
use crate::engine::Ticker;
use crate::events::MarketEvent;

const BINANCE_TICKER_URL: &str = "https://api.binance.com/api/v3/ticker/24hr";
const ERAPI_USD_URL: &str = "https://open.er-api.com/v6/latest/USD";

static BINANCE_FAILED: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Deserialize)]
struct BinanceTicker24 {
    symbol: String,
    #[serde(rename = "lastPrice")]
    last_price: String,
    #[serde(rename = "priceChangePercent")]
    price_change_pct: String,
    #[serde(rename = "highPrice")]
    high_price: String,
    #[serde(rename = "lowPrice")]
    low_price: String,
    #[serde(rename = "volume")]
    volume: String,
}

#[derive(Debug, Deserialize)]
struct ErApiResponse {
    rates: HashMap<String, f64>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn parse_f64(s: &str) -> f64 {
    s.parse::<f64>().unwrap_or(0.0)
}

pub fn binance_crypto_assets() -> &'static [(&'static str, &'static str, f64, f64)] {
    &[
        ("BTC-INR", "BTCUSDT", 95000.0, 0.02),
        ("ETH-INR", "ETHUSDT", 3200.0, 0.025),
        ("SOL-INR", "SOLUSDT", 170.0, 0.04),
        ("DOGE-INR", "DOGEUSDT", 0.18, 0.05),
    ]
}

/// Reference levels used only when the FX upstream is unreachable, so the
/// forex tape never sits at "—". They walk gently while the feed is down.
fn forex_reference_rates() -> Vec<(String, f64, f64)> {
    vec![
        ("USDT-INR".to_string(), 88.60, 0.0008),
        ("EUR-USD".to_string(), 1.0820, 0.0006),
        ("GBP-USD".to_string(), 1.2740, 0.0006),
        ("USD-JPY".to_string(), 152.40, 0.0006),
    ]
}

pub fn forex_pairs() -> &'static [&'static str] {
    &["EUR-USD", "GBP-USD", "USD-JPY", "USDT-INR"]
}

pub fn spawn_price_feeds(state: AppState) {
    let s1 = state.clone();
    let s2 = state.clone();
    tokio::spawn(async move { run_forex(s1).await });
    tokio::spawn(async move { run_binance(s2).await });
}

async fn spawn_mock_forex(state: AppState) {
    warn!("forex: upstream unreachable, running on reference rates");
    let pairs = forex_reference_rates();
    let mut prices: HashMap<String, f64> = pairs
        .iter()
        .map(|(sym, base, _)| (sym.clone(), *base))
        .collect();

    let mut ticker = interval(Duration::from_secs(5));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    loop {
        ticker.tick().await;
        for (symbol, base, _) in &pairs {
            let current = prices.get(symbol).copied().unwrap_or(*base);
            let drift = rand::random::<f64>() * 2.0 - 1.0;
            let new_price = (current * (1.0 + drift * 0.0004))
                .max(*base * 0.98)
                .min(*base * 1.02);
            prices.insert(symbol.clone(), new_price);
            publish_ticker(
                &state,
                Ticker {
                    symbol: symbol.clone(),
                    last: new_price,
                    change_24h_pct: ((new_price - base) / base) * 100.0,
                    high_24h: new_price * 1.002,
                    low_24h: new_price * 0.998,
                    volume_24h: 0.0,
                    updated_at: now_ms(),
                },
            )
            .await;
        }
        debug!("mock forex: ticker round complete");
    }
}

async fn run_binance(state: AppState) {
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            warn!(?e, "binance: client build failed");
            BINANCE_FAILED.store(true, Ordering::Relaxed);
            spawn_mock_crypto(state).await;
            return;
        }
    };

    let symbols_param: String = {
        let pairs = binance_crypto_assets();
        let joined: Vec<String> = pairs
            .iter()
            .map(|(_, b, _, _)| format!("\"{}\"", b))
            .collect();
        format!("[{}]", joined.join(","))
    };

    let mut ticker = interval(Duration::from_secs(5));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    let mut consecutive_failures = 0;

    loop {
        ticker.tick().await;

        if BINANCE_FAILED.load(Ordering::Relaxed) {
            spawn_mock_crypto(state.clone()).await;
            return;
        }

        let url = format!(
            "{}?symbols={}",
            BINANCE_TICKER_URL,
            urlencoding(&symbols_param)
        );
        let resp = client.get(&url).send().await;
        let parsed: Result<Vec<BinanceTicker24>, _> = match resp {
            Ok(r) if r.status().is_success() => r.json().await,
            Ok(r) => {
                warn!(status = %r.status(), "binance: non-200");
                consecutive_failures += 1;
                if consecutive_failures >= 3 {
                    warn!("binance: too many failures, switching to mock");
                    BINANCE_FAILED.store(true, Ordering::Relaxed);
                    spawn_mock_crypto(state.clone()).await;
                    return;
                }
                continue;
            }
            Err(e) => {
                warn!(?e, "binance: request failed");
                consecutive_failures += 1;
                if consecutive_failures >= 3 {
                    warn!("binance: too many failures, switching to mock");
                    BINANCE_FAILED.store(true, Ordering::Relaxed);
                    spawn_mock_crypto(state.clone()).await;
                    return;
                }
                continue;
            }
        };
        let tickers = match parsed {
            Ok(t) => t,
            Err(e) => {
                warn!(?e, "binance: parse failed");
                consecutive_failures += 1;
                if consecutive_failures >= 3 {
                    BINANCE_FAILED.store(true, Ordering::Relaxed);
                    spawn_mock_crypto(state.clone()).await;
                    return;
                }
                continue;
            }
        };

        consecutive_failures = 0;

        let usd_inr = {
            let engine = state.engine.lock().await;
            engine.ticker("USDT-INR").map(|t| t.last).unwrap_or(83.5)
        };

        for raw in tickers {
            let pair = binance_crypto_assets()
                .iter()
                .find(|(_, b, _, _)| *b == raw.symbol);
            if let Some((symbol, _, _, _)) = pair {
                let last_usd = parse_f64(&raw.last_price);
                let last_inr = last_usd * usd_inr;
                let ticker = Ticker {
                    symbol: symbol.to_string(),
                    last: last_inr,
                    change_24h_pct: parse_f64(&raw.price_change_pct),
                    high_24h: parse_f64(&raw.high_price) * usd_inr,
                    low_24h: parse_f64(&raw.low_price) * usd_inr,
                    volume_24h: parse_f64(&raw.volume),
                    updated_at: now_ms(),
                };
                publish_ticker(&state, ticker).await;
            }
        }
        debug!("binance: ticker round complete");
    }
}

async fn spawn_mock_crypto(state: AppState) {
    let pairs = binance_crypto_assets();
    let mut prices: HashMap<&'static str, f64> = pairs
        .iter()
        .map(|(sym, _, base, _)| (*sym, *base))
        .collect();

    let mut ticker = interval(Duration::from_secs(3));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    loop {
        ticker.tick().await;

        // Refresh on every round: the forex feed may start after the crypto
        // feed, so caching the first USDT-INR value made mock crypto prices
        // drift away from the real INR rate forever.
        let usd_inr = {
            let engine = state.engine.lock().await;
            engine.ticker("USDT-INR").map(|t| t.last).unwrap_or(88.6)
        };

        for (symbol, _, base_price, volatility) in pairs {
            let current = *prices.get(symbol).unwrap_or(base_price);
            let vol = *volatility;
            let change = rand::random::<f64>() * vol * 2.0 - vol;
            let new_price = (current * (1.0 + change))
                .max(base_price * 0.5)
                .min(base_price * 2.0);
            prices.insert(symbol, new_price);

            let last_inr = new_price * usd_inr;
            let change_24h = ((new_price - base_price) / base_price) * 100.0;
            let high_24h = (new_price * 1.05) * usd_inr;
            let low_24h = (new_price * 0.95) * usd_inr;
            let volume_24h = rand::random::<f64>() * 49000.0 + 1000.0;

            let t = Ticker {
                symbol: symbol.to_string(),
                last: last_inr,
                change_24h_pct: change_24h,
                high_24h,
                low_24h,
                volume_24h,
                updated_at: now_ms(),
            };
            publish_ticker(&state, t).await;
        }
        debug!("mock crypto: ticker round complete");
    }
}

async fn run_forex(state: AppState) {
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            warn!(?e, "forex: client build failed");
            spawn_mock_forex(state).await;
            return;
        }
    };

    let mut ticker = interval(Duration::from_secs(60));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    let mut daily_open: HashMap<String, f64> = HashMap::new();
    let mut daily_high: HashMap<String, f64> = HashMap::new();
    let mut daily_low: HashMap<String, f64> = HashMap::new();
    let mut consecutive_failures: u32 = 0;

    loop {
        ticker.tick().await;
        let resp = client.get(ERAPI_USD_URL).send().await;
        let parsed: Result<ErApiResponse, _> = match resp {
            Ok(r) if r.status().is_success() => r.json().await,
            Ok(r) => {
                warn!(status = %r.status(), "forex: non-200");
                consecutive_failures += 1;
                if consecutive_failures >= 3 {
                    spawn_mock_forex(state.clone()).await;
                    return;
                }
                continue;
            }
            Err(e) => {
                warn!(?e, "forex: request failed");
                consecutive_failures += 1;
                if consecutive_failures >= 3 {
                    spawn_mock_forex(state.clone()).await;
                    return;
                }
                continue;
            }
        };
        let body = match parsed {
            Ok(b) => b,
            Err(e) => {
                warn!(?e, "forex: parse failed");
                consecutive_failures += 1;
                if consecutive_failures >= 3 {
                    spawn_mock_forex(state.clone()).await;
                    return;
                }
                continue;
            }
        };

        // A success must reset the counter, otherwise three failures spread
        // across hours would permanently switch a healthy feed to mock mode.
        consecutive_failures = 0;

        let usd_inr = body.rates.get("INR").copied();
        let usd_eur = body.rates.get("EUR").copied();
        let usd_gbp = body.rates.get("GBP").copied();
        let usd_jpy = body.rates.get("JPY").copied();

        let mut updates: Vec<(String, f64)> = Vec::new();
        if let Some(v) = usd_inr {
            updates.push(("USDT-INR".to_string(), v));
        }
        if let Some(v) = usd_jpy {
            updates.push(("USD-JPY".to_string(), v));
        }
        if let Some(v) = usd_eur
            && v > 0.0
        {
            updates.push(("EUR-USD".to_string(), 1.0 / v));
        }
        if let Some(v) = usd_gbp
            && v > 0.0
        {
            updates.push(("GBP-USD".to_string(), 1.0 / v));
        }

        for (symbol, last) in updates {
            let open = *daily_open.entry(symbol.clone()).or_insert(last);
            let hi = daily_high.entry(symbol.clone()).or_insert(last);
            *hi = hi.max(last);
            let lo = daily_low.entry(symbol.clone()).or_insert(last);
            *lo = lo.min(last);
            let change_pct = if open > 0.0 {
                (last - open) / open * 100.0
            } else {
                0.0
            };
            let ticker = Ticker {
                symbol: symbol.clone(),
                last,
                change_24h_pct: change_pct,
                high_24h: *hi,
                low_24h: *lo,
                volume_24h: 0.0,
                updated_at: now_ms(),
            };
            publish_ticker(&state, ticker).await;
        }
        debug!("forex: round complete");

        sleep(Duration::from_millis(50)).await;
    }
}

async fn publish_ticker(state: &AppState, ticker: Ticker) {
    {
        let mut engine = state.engine.lock().await;
        engine.upsert_ticker(ticker.clone());
    }
    let _ = state.events.send(MarketEvent::TickerUpdate { ticker });
}

fn urlencoding(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{:02X}", b),
        })
        .collect()
}
