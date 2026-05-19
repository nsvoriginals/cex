use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::Response;
use futures::{SinkExt, StreamExt};
use serde::Deserialize;
use std::collections::HashSet;
use tokio::sync::broadcast;
use tracing::warn;

use crate::api::state::AppState;
use crate::auth::decode_token;
use crate::events::MarketEvent;

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum ClientMessage {
    Subscribe { channel: String, symbol: Option<String> },
    Unsubscribe { channel: String, symbol: Option<String> },
    Auth { token: String },
    Ping,
}

pub async fn ws_handler(ws: WebSocketUpgrade, State(state): State<AppState>) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(socket: WebSocket, state: AppState) {
    let (mut sender, mut receiver) = socket.split();
    let mut rx: broadcast::Receiver<MarketEvent> = state.events.subscribe();

    let mut subs: HashSet<String> = HashSet::new();
    let mut user_id: Option<u64> = None;

    let initial_snapshots = {
        let engine = state.engine.lock().await;
        engine.symbols()
    };
    let _ = sender
        .send(Message::Text(
            serde_json::json!({"channel":"welcome","symbols":initial_snapshots}).to_string(),
        ))
        .await;

    loop {
        tokio::select! {
            maybe_evt = rx.recv() => {
                match maybe_evt {
                    Ok(evt) => {
                        if !is_subscribed(&subs, &evt, user_id) {
                            continue;
                        }
                        let json = match serde_json::to_string(&evt) {
                            Ok(s) => s,
                            Err(e) => { warn!(?e, "serialize event"); continue; }
                        };
                        if sender.send(Message::Text(json)).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        let _ = sender.send(Message::Text(
                            r#"{"channel":"lagged"}"#.to_string()
                        )).await;
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
            maybe_msg = receiver.next() => {
                let Some(Ok(msg)) = maybe_msg else { break };
                match msg {
                    Message::Text(text) => {
                        let parsed: Result<ClientMessage, _> = serde_json::from_str(&text);
                        match parsed {
                            Ok(ClientMessage::Subscribe { channel, symbol }) => {
                                let key = sub_key(&channel, symbol.as_deref());
                                subs.insert(key.clone());
                                if channel == "orderbook" {
                                    if let Some(sym) = &symbol {
                                        let snap = {
                                            let engine = state.engine.lock().await;
                                            engine.snapshot(sym, 20).ok()
                                        };
                                        if let Some(snap) = snap {
                                            let payload = MarketEvent::OrderbookUpdate {
                                                symbol: snap.symbol,
                                                bids: snap.bids,
                                                asks: snap.asks,
                                                last_price: snap.last_price,
                                            };
                                            if let Ok(s) = serde_json::to_string(&payload) {
                                                let _ = sender.send(Message::Text(s)).await;
                                            }
                                        }
                                    }
                                }
                                if channel == "ticker" {
                                    let snapshot = {
                                        let engine = state.engine.lock().await;
                                        engine.ticker_snapshot()
                                    };
                                    for ticker in snapshot {
                                        let payload = MarketEvent::TickerUpdate { ticker };
                                        if let Ok(s) = serde_json::to_string(&payload) {
                                            let _ = sender.send(Message::Text(s)).await;
                                        }
                                    }
                                }
                            }
                            Ok(ClientMessage::Unsubscribe { channel, symbol }) => {
                                subs.remove(&sub_key(&channel, symbol.as_deref()));
                            }
                            Ok(ClientMessage::Auth { token }) => {
                                match decode_token(&state.jwt, &token) {
                                    Ok(claims) => {
                                        user_id = Some(claims.sub as u64);
                                        let _ = sender.send(Message::Text(
                                            serde_json::json!({"channel":"auth_ok","user_id":claims.sub}).to_string()
                                        )).await;
                                    }
                                    Err(_) => {
                                        let _ = sender.send(Message::Text(
                                            r#"{"channel":"auth_error"}"#.to_string()
                                        )).await;
                                    }
                                }
                            }
                            Ok(ClientMessage::Ping) => {
                                let _ = sender.send(Message::Text(r#"{"channel":"pong"}"#.to_string())).await;
                            }
                            Err(_) => {
                                let _ = sender.send(Message::Text(
                                    r#"{"channel":"error","message":"bad message"}"#.to_string()
                                )).await;
                            }
                        }
                    }
                    Message::Ping(p) => {
                        let _ = sender.send(Message::Pong(p)).await;
                    }
                    Message::Close(_) => break,
                    _ => {}
                }
            }
        }
    }
}

fn sub_key(channel: &str, symbol: Option<&str>) -> String {
    match symbol {
        Some(s) => format!("{channel}:{s}"),
        None => channel.to_string(),
    }
}

fn is_subscribed(subs: &HashSet<String>, evt: &MarketEvent, user_id: Option<u64>) -> bool {
    match evt {
        MarketEvent::Trade { symbol, .. } => {
            subs.contains(&format!("trades:{symbol}")) || subs.contains("trades")
        }
        MarketEvent::OrderbookUpdate { symbol, .. } => {
            subs.contains(&format!("orderbook:{symbol}")) || subs.contains("orderbook")
        }
        MarketEvent::OrderUpdate { user_id: uid, .. } => {
            subs.contains("me") && user_id == Some(*uid)
        }
        MarketEvent::TickerUpdate { ticker } => {
            subs.contains("ticker") || subs.contains(&format!("ticker:{}", ticker.symbol))
        }
    }
}

