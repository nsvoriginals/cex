use std::sync::Arc;
use tokio::sync::{broadcast, Mutex};

use crate::auth::JwtConfig;
use crate::db::Db;
use crate::engine::MatchingEngine;
use crate::events::MarketEvent;

#[derive(Clone)]
pub struct AppState {
    pub engine: Arc<Mutex<MatchingEngine>>,
    pub db: Db,
    pub jwt: JwtConfig,
    pub events: broadcast::Sender<MarketEvent>,
}

impl AppState {
    pub fn new(engine: MatchingEngine, db: Db, jwt: JwtConfig) -> Self {
        let (events, _) = broadcast::channel(1024);
        Self {
            engine: Arc::new(Mutex::new(engine)),
            db,
            jwt,
            events,
        }
    }
}
