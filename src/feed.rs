use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use tokio::time::{interval, sleep};
use tracing::{debug, warn};

use crate::api::state::AppState;
use crate::engine::Ticker;
use crate::events::MarketEvent;

const BINANCE_TICKER_URL: &str = "https://api.binance.com/api/v3/ticker/24hr";
const ERAPI_USD_URL: &str = "https://open.er-api.com/v6/latest/USD";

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
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn parse_f64(s: &str) -> f64 {
    s.parse::<f64>().unwrap_or(0.0)
}

pub fn binance_crypto_assets() -> &'static [(&'static str, &'static str)] {
    &[
        ("BTC-INR", "BTCUSDT"),
        ("ETH-INR", "ETHUSDT"),
        ("SOL-INR", "SOLUSDT"),
        ("DOGE-INR", "DOGEUSDT"),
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

async fn run_binance(state: AppState) {
    let client = match reqwest::Client::builder().timeout(Duration::from_secs(10)).build() {
        Ok(c) => c,
        Err(e) => { warn!(?e, "binance: client build failed"); return; }
    };

    let symbols_param: String = {
        let pairs = binance_crypto_assets();
        let joined: Vec<String> = pairs.iter().map(|(_, b)| format!("\"{}\"", b)).collect();
        format!("[{}]", joined.join(","))
    };

    let mut ticker = interval(Duration::from_secs(5));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    loop {
        ticker.tick().await;

        let url = format!("{}?symbols={}", BINANCE_TICKER_URL, urlencoding(&symbols_param));
        let resp = client.get(&url).send().await;
        let parsed: Result<Vec<BinanceTicker24>, _> = match resp {
            Ok(r) if r.status().is_success() => r.json().await,
            Ok(r) => {
                warn!(status = %r.status(), "binance: non-200");
                continue;
            }
            Err(e) => { warn!(?e, "binance: request failed"); continue; }
        };
        let tickers = match parsed {
            Ok(t) => t,
            Err(e) => { warn!(?e, "binance: parse failed"); continue; }
        };

        let usd_inr = {
            let engine = state.engine.lock().await;
            engine.ticker("USDT-INR").map(|t| t.last).unwrap_or(83.5)
        };

        for raw in tickers {
            let pair = binance_crypto_assets().iter().find(|(_, b)| *b == raw.symbol);
            if let Some((symbol, _)) = pair {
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

async fn run_forex(state: AppState) {
    let client = match reqwest::Client::builder().timeout(Duration::from_secs(10)).build() {
        Ok(c) => c,
        Err(e) => { warn!(?e, "forex: client build failed"); return; }
    };

    let mut ticker = interval(Duration::from_secs(60));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    let mut previous: HashMap<String, f64> = HashMap::new();

    loop {
        ticker.tick().await;
        let resp = client.get(ERAPI_USD_URL).send().await;
        let parsed: Result<ErApiResponse, _> = match resp {
            Ok(r) if r.status().is_success() => r.json().await,
            Ok(r) => { warn!(status = %r.status(), "forex: non-200"); continue; }
            Err(e) => { warn!(?e, "forex: request failed"); continue; }
        };
        let body = match parsed {
            Ok(b) => b,
            Err(e) => { warn!(?e, "forex: parse failed"); continue; }
        };

        let usd_inr = body.rates.get("INR").copied();
        let usd_eur = body.rates.get("EUR").copied();
        let usd_gbp = body.rates.get("GBP").copied();
        let usd_jpy = body.rates.get("JPY").copied();

        let mut updates: Vec<(String, f64)> = Vec::new();
        if let Some(v) = usd_inr {
            updates.push(("USDT-INR".to_string(), v));
        }
        if let Some(v) = usd_jpy { updates.push(("USD-JPY".to_string(), v)); }
        if let Some(v) = usd_eur { if v > 0.0 { updates.push(("EUR-USD".to_string(), 1.0 / v)); } }
        if let Some(v) = usd_gbp { if v > 0.0 { updates.push(("GBP-USD".to_string(), 1.0 / v)); } }

        for (symbol, last) in updates {
            let prev = previous.get(&symbol).copied().unwrap_or(last);
            let change_pct = if prev > 0.0 { (last - prev) / prev * 100.0 } else { 0.0 };
            previous.insert(symbol.clone(), last);
            let ticker = Ticker {
                symbol: symbol.clone(),
                last,
                change_24h_pct: change_pct,
                high_24h: last,
                low_24h: last,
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
